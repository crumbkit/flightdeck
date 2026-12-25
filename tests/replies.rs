//! The page's server keeps the shape of each reply that a released
//! flightdeck sent on a route with no published JSON Schema (the Rust
//! standards' SVC-3). `tests/released/http/` holds one recording for each
//! such route: the request, and the status, content type and body of the
//! reply that the released server sent to it, from the fake tools that the
//! route tests use. The test sends each recorded request to the built
//! server and fails when a recorded field is missing or has another JSON
//! type. A new field passes.
//!
//! A recording holds placeholders in place of the values of one run: TOKEN
//! and LAUNCH-CODE for the session's secrets, CONFIRMATION for a preview's
//! confirmation id and RUN for a run's id. Before it sends a request, the
//! test puts the live value in place of each placeholder; for a
//! confirmation id it previews the recording's `start` body, or the
//! request's own body, and for a run id it starts that body as a run.
//!
//! `RELEASED_REPLIES=record` writes the replies of the built server into the
//! recordings, with the placeholders in place of the live values, and writes
//! nothing while a recorded reply would break. A new recording starts as a
//! file that holds the route, the tool and the request, with a `reply` of
//! `null`.
//!
//! The fake board and the fake tool `unruly` are shell scripts, which
//! Windows does not run as programs, so the test runs on Unix alone.

#![cfg(all(test, unix))]
#![expect(
    clippy::disallowed_methods,
    reason = "the test reads and writes the recordings and reads RELEASED_REPLIES, as the golden tests read SNAPSHOTS"
)]

#[path = "support/http.rs"]
#[expect(dead_code, reason = "these tests use only part of the shared client")]
mod http;
#[path = "support/serving.rs"]
#[expect(dead_code, reason = "these tests use only part of the shared harness")]
mod serving;
#[path = "support/shape.rs"]
mod shape;
#[path = "support/signals.rs"]
mod signals;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use http::{Call, Reply};
use serde_json::{Map, Value, json};
use serving::{Running, Setup, Then, serving, unruly};
use shape::{Break, Nullable, breaks, holds_a_secret};

/// The folder of the recordings, under the repository root.
const FOLDER: &str = "tests/released/http";

/// The placeholder of the session's token.
const TOKEN: &str = "TOKEN";
/// The placeholder of the session's launch code.
const LAUNCH_CODE: &str = "LAUNCH-CODE";
/// The placeholder of a preview's confirmation id.
const CONFIRMATION: &str = "CONFIRMATION";
/// The placeholder of a run's id.
const RUN: &str = "RUN";
/// The placeholder of the repository's folder, which a journey run's
/// folder starts with.
const REPOSITORY: &str = "REPOSITORY";

/// The fields whose values change on each exchange, with the fixed value,
/// as JSON, that a recording holds in their place. A value of another JSON
/// type, such as the `null` confirmation of a run's started line, is kept.
const VOLATILE: [(&str, &str); 3] = [
    ("started_at", r#""TIME""#),
    ("duration_ms", "0"),
    ("confirmation", r#""CONFIRMATION""#),
];

/// The number of items that a recording keeps of each array in a reply,
/// the first ones. The lines of a stream are all kept. The comparison
/// checks the items that the recording holds, so a recording stays small
/// and still checks each kind of item that the first items show.
const ITEMS: usize = 3;

/// The routes whose replies are documents that flightdeck publishes a JSON
/// Schema for. crumbkit-test's released shape check in tests/conventions.rs
/// holds those to their frozen copies in `tests/released/`.
const PUBLISHED: [&str; 6] = [
    "GET /api/projects",
    "GET /api/projects/<name>",
    "GET /api/workflows",
    "GET /api/workflows/<slug>",
    "GET /api/workspaces",
    "GET /api/workspaces/<name>",
];

/// Returns the folder of the recordings.
fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(FOLDER)
}

/// Returns each recording with its file's path, in the order of the names.
fn recordings() -> Vec<(PathBuf, Value)> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(folder())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let text = std::fs::read_to_string(&path).unwrap();
            let document = serde_json::from_str(&text)
                .unwrap_or_else(|error| panic!("{} is JSON: {error}", path.display()));
            (path, document)
        })
        .collect()
}

/// The live values of one exchange, which the placeholders stand for.
#[derive(Default)]
struct Live {
    code: String,
    token: Option<String>,
    confirmation: Option<String>,
    run: Option<String>,
}

impl Live {
    /// Returns each placeholder with its live value.
    fn pairs(&self) -> Vec<(&'static str, &str)> {
        [
            (LAUNCH_CODE, Some(self.code.as_str())),
            (TOKEN, self.token.as_deref()),
            (CONFIRMATION, self.confirmation.as_deref()),
            (RUN, self.run.as_deref()),
        ]
        .into_iter()
        .filter_map(|(placeholder, value)| value.map(|value| (placeholder, value)))
        .collect()
    }

    /// Returns `text` with each placeholder replaced by its live value.
    fn fill(&self, text: &str) -> String {
        self.pairs()
            .into_iter()
            .fold(text.to_owned(), |text, (placeholder, value)| {
                text.replace(placeholder, value)
            })
    }

    /// Returns `value` with each live value in its strings replaced by its
    /// placeholder, the repository's folder replaced by REPOSITORY, each
    /// volatile field's value replaced by its fixed value, and each array
    /// cut to its first [`ITEMS`] items.
    fn hide(&self, value: &Value) -> Value {
        match value {
            // An id such as a run's `1` is hidden only as a whole value,
            // and a secret wherever it appears.
            Value::String(text) => Value::String(self.pairs().into_iter().fold(
                text.replace(env!("CARGO_MANIFEST_DIR"), REPOSITORY),
                |text, (placeholder, live)| {
                    if text == live {
                        placeholder.to_owned()
                    } else if live.len() >= shape::SECRET_DIGITS {
                        text.replace(live, placeholder)
                    } else {
                        text
                    }
                },
            )),
            Value::Array(items) => Value::Array(
                items
                    .iter()
                    .take(ITEMS)
                    .map(|item| self.hide(item))
                    .collect(),
            ),
            Value::Object(fields) => Value::Object(
                fields
                    .iter()
                    .map(|(name, item)| {
                        let fixed = VOLATILE
                            .iter()
                            .find(|(volatile, _)| volatile == name)
                            .map(|(_, fixed)| serde_json::from_str::<Value>(fixed).unwrap())
                            .filter(|fixed| breaks(fixed, item, &Nullable::default()).is_empty());
                        (name.clone(), fixed.unwrap_or_else(|| self.hide(item)))
                    })
                    .collect(),
            ),
            other => other.clone(),
        }
    }
}

/// Returns the setup of the tool that `recording` names.
fn setup_of(recording: &Value) -> Setup {
    match recording["tool"].as_str() {
        Some("shelf") => Setup::shelf(),
        Some("unruly") => Setup::of(unruly()),
        other => panic!("a recording's tool is shelf or unruly, not {other:?}"),
    }
}

/// Sends `method` to `path` with `body` and the token, if any.
fn send(running: &Running<'_>, method: &str, path: &str, body: &str, token: Option<&str>) -> Reply {
    let call = match method {
        "GET" => Call::get(running.port, path),
        "POST" => Call::post(running.port, path, body),
        other => panic!("a recorded request is GET or POST, not {other}"),
    };
    match token {
        Some(token) => call.bearer(token),
        None => call,
    }
    .send(running.port)
}

/// Returns the recorded form of `reply`: its status, its content type, and
/// its JSON body, or the lines of its stream with no `alive` line. A body of
/// another type, such as a picture, is left out.
fn recorded_form(reply: &Reply) -> Value {
    let content_type = reply.header("Content-Type").unwrap_or_default().to_owned();
    let mut form = Map::new();
    form.insert("status".to_owned(), json!(reply.status));
    form.insert("content_type".to_owned(), json!(content_type));
    if content_type == "application/x-ndjson" {
        let lines: Vec<Value> = String::from_utf8_lossy(&reply.body)
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .filter(|line| line["event"] != "alive")
            .collect();
        form.insert("lines".to_owned(), Value::Array(lines));
    } else if content_type.ends_with("json") {
        // A body that does not parse is not printed, because the session
        // route's body holds the token.
        let body = serde_json::from_slice(&reply.body)
            .unwrap_or_else(|_| panic!("the {content_type} reply is not JSON"));
        form.insert("body".to_owned(), body);
    }
    Value::Object(form)
}

/// Sends the request of `recording` to a new server of its tool, and
/// returns the recorded form of the reply with the placeholders in place of
/// the live values, and the session's token and launch code.
fn exchange(recording: &Value) -> (Value, [String; 2]) {
    let request = &recording["request"];
    let method = request["method"].as_str().unwrap();
    let path = request["path"].as_str().unwrap();
    let body = request
        .get("body")
        .map(Value::to_string)
        .unwrap_or_default();
    // The body of the preview or the run that a placeholder needs, which is
    // the request's own body unless the recording names another.
    let start = recording
        .get("start")
        .map_or_else(|| body.clone(), Value::to_string);
    let mut result = None;
    serving(setup_of(recording), |running| {
        let mut live = Live {
            code: running.code.clone(),
            ..Live::default()
        };
        let presents_code = request.to_string().contains(LAUNCH_CODE);
        // The page exchanges its launch code once, so a request that
        // presents the code gets no token first.
        let token = (!presents_code).then(|| running.token());
        live.token.clone_from(&token);
        if path.contains(CONFIRMATION) {
            let preview = send(running, "POST", "/api/previews", &start, token.as_deref());
            let form = recorded_form(&preview);
            let ended = form["lines"].as_array().unwrap().last().unwrap();
            live.confirmation = Some(ended["confirmation"].as_str().unwrap().to_owned());
        }
        let mut held = None;
        if path.contains(RUN) {
            let mut lines = Call::post(running.port, "/api/runs", &start)
                .bearer(token.as_deref().unwrap())
                .stream(running.port);
            let started = lines.next_event().unwrap();
            live.run = Some(started["run"].as_str().unwrap().to_owned());
            held = Some(lines);
        }
        let reply = send(
            running,
            method,
            &live.fill(path),
            &live.fill(&body),
            token.as_deref(),
        );
        if let Some(lines) = held {
            lines.rest();
        }
        let form = recorded_form(&reply);
        // The session route answers with the token that it issues.
        if presents_code && let Some(issued) = form["body"]["token"].as_str() {
            live.token = Some(issued.to_owned());
        }
        let secrets = [live.code.clone(), live.token.clone().unwrap_or_default()];
        result = Some((hidden(&live, &form), secrets));
        Then::Stop
    });
    result.unwrap()
}

/// Returns the recorded form `form` with the placeholders in place of the
/// live values. The lines of a stream are all kept, and each line is
/// hidden as a reply's body is.
fn hidden(live: &Live, form: &Value) -> Value {
    let mut hidden = Map::new();
    for (name, value) in form.as_object().unwrap() {
        let value = match (name.as_str(), value) {
            ("lines", Value::Array(lines)) => {
                Value::Array(lines.iter().map(|line| live.hide(line)).collect())
            }
            _ => live.hide(value),
        };
        hidden.insert(name.clone(), value);
    }
    Value::Object(hidden)
}

/// Returns why `now` breaks the recorded reply `recorded`: a status or
/// content type that differs, and each field that is missing or has
/// another type than the recording or its `nullable` gives.
fn reply_breaks(recorded: &Value, now: &Value, nullable: &Nullable) -> Vec<Break> {
    let mut found = Vec::new();
    for fixed in ["status", "content_type"] {
        if recorded[fixed] != now[fixed] {
            found.push(Break::at(
                &format!("/{fixed}"),
                format!("is {} and was {}", now[fixed], recorded[fixed]),
            ));
        }
    }
    found.extend(breaks(recorded, now, nullable));
    found
}

/// Returns the problems of the `breaks` entries of `recording` and each of
/// `found` that no entry admits. An entry admits the breaks of the field at
/// its `pointer` and of the fields inside it, and needs a `date` of the
/// form YYYY-MM-DD and a `reason`. An entry that admits nothing is a
/// problem too, because it would admit a later break unseen.
fn unadmitted(recording: &Value, found: Vec<Break>) -> Vec<String> {
    let entries = recording["breaks"].as_array().cloned().unwrap_or_default();
    let mut problems = Vec::new();
    let mut used = vec![false; entries.len()];
    for entry in &entries {
        let date = entry["date"].as_str().unwrap_or_default();
        let dated = date.len() == 10
            && date.char_indices().all(|(index, character)| match index {
                4 | 7 => character == '-',
                _ => character.is_ascii_digit(),
            });
        let reasoned = entry["reason"]
            .as_str()
            .is_some_and(|reason| !reason.trim().is_empty());
        if !dated || !reasoned || !entry["pointer"].is_string() {
            problems.push(format!(
                "the break entry {entry} needs a date as YYYY-MM-DD, a reason and a pointer"
            ));
        }
    }
    for found in found {
        let admitted = entries.iter().position(|entry| {
            entry["pointer"].as_str().is_some_and(|pointer| {
                found.pointer == pointer || found.pointer.starts_with(&format!("{pointer}/"))
            })
        });
        match admitted {
            Some(index) => used[index] = true,
            None => problems.push(found.to_string()),
        }
    }
    for (entry, used) in entries.iter().zip(used) {
        if !used {
            problems.push(format!(
                "the break entry {entry} admits no break; remove it"
            ));
        }
    }
    problems
}

#[test]
fn each_recorded_request_gets_a_reply_with_every_recorded_field_and_type() {
    let record = std::env::var_os("RELEASED_REPLIES").is_some_and(|value| value == "record");
    let mut failures = Vec::new();
    let mut written = Vec::new();
    for (path, mut recording) in recordings() {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let (now, secrets) = exchange(&recording);
        let recorded = &recording["reply"];
        let nullable = Nullable::of(&recording["nullable"]);
        if recorded.is_null() {
            if !record {
                failures.push(format!(
                    "{name} holds no reply; record it with RELEASED_REPLIES=record"
                ));
            }
        } else {
            failures.extend(
                unadmitted(&recording, reply_breaks(recorded, &now, &nullable))
                    .into_iter()
                    .map(|problem| format!("{name}: {problem}")),
            );
        }
        // A reply to be written gives each of its own nulls a type too.
        if record {
            failures.extend(
                breaks(&now, &now, &nullable)
                    .into_iter()
                    .map(|found| format!("{name}: {found}")),
            );
        }
        let text = format!("{}\n", serde_json::to_string_pretty(&now).unwrap());
        for secret in secrets.iter().filter(|secret| !secret.is_empty()) {
            assert!(
                !text.contains(secret.as_str()),
                "{name}: the reply holds a secret of the run"
            );
        }
        assert!(
            !holds_a_secret(&text),
            "{name}: the reply holds a value of a secret's form"
        );
        recording["reply"] = now;
        // Recording empties the break entries, because the new reply is
        // the shape that later replies keep.
        if let Some(fields) = recording.as_object_mut() {
            fields.remove("breaks");
        }
        written.push((path, recording));
    }
    assert!(
        failures.is_empty(),
        "a reply breaks the shape that a released flightdeck sent, which the page reads; \
         keep the field and its type, or add a new field. For a break that the owner agrees \
         to, add to the recording's `breaks` an entry with the date, the reason and the \
         field's pointer. Give a field that the recording holds as null its type in the \
         recording's `nullable`:\n{}",
        failures.join("\n")
    );
    if record {
        for (path, recording) in written {
            let text = format!("{}\n", serde_json::to_string_pretty(&recording).unwrap());
            std::fs::write(path, text).unwrap();
        }
    }
}

#[test]
fn no_recording_holds_a_token_or_a_launch_code() {
    for (path, recording) in recordings() {
        // The parsed and rewritten text undoes any JSON escape that would
        // split a secret's digits in the file.
        let text = format!("{}{recording}", std::fs::read_to_string(&path).unwrap());
        assert!(
            !holds_a_secret(&text),
            "{} holds a run of {} hex digits, the form of the token and the launch code",
            path.display(),
            shape::SECRET_DIGITS
        );
    }
}

#[test]
fn the_secret_search_finds_a_live_token_and_launch_code_in_a_recording() {
    let mut secrets = Vec::new();
    serving(Setup::shelf(), |running| {
        secrets.push(running.code.clone());
        secrets.push(running.token());
        Then::Stop
    });

    for secret in secrets {
        let planted = json!({"status": 200, "body": {"token": &secret}}).to_string();
        // The message names no secret, because a failure is printed to the
        // CI log.
        assert!(
            holds_a_secret(&planted),
            "the search misses a secret of {} characters",
            secret.len()
        );
    }
    assert!(!holds_a_secret(
        &json!({"token": TOKEN, "code": LAUNCH_CODE}).to_string()
    ));
}

/// Returns each of `found` as the test failure prints it.
fn said(found: Vec<Break>) -> Vec<String> {
    found.iter().map(ToString::to_string).collect()
}

#[test]
fn a_removed_field_or_item_breaks_a_recorded_reply() {
    let recorded = json!({"tool": {"name": "shelf", "links": [{"column": "id"}]}});

    let removed = json!({"tool": {"links": [{"column": "id"}]}});
    let emptied = json!({"tool": {"name": "shelf", "links": []}});

    assert_eq!(
        said(breaks(&recorded, &removed, &Nullable::default())),
        ["/tool/name is missing"]
    );
    assert_eq!(
        said(breaks(&recorded, &emptied, &Nullable::default())),
        ["/tool/links is empty, and the recording holds items"]
    );
}

#[test]
fn a_field_of_another_type_breaks_a_recorded_reply() {
    let recorded = json!({"run": "1", "exit": 0, "ended": {"ok": true}});

    let retyped = json!({"run": 1, "exit": null, "ended": [true]});

    assert_eq!(
        said(breaks(&recorded, &retyped, &Nullable::default())),
        [
            "/ended is an array and was an object",
            "/exit is null and was a number",
            "/run is a number and was a string",
        ]
    );
}

#[test]
fn an_added_field_or_a_value_of_a_recorded_nulls_declared_type_keeps_a_recorded_reply() {
    let recorded = json!({"problem": null, "pages": [{"path": [], "exit": null}]});
    let nullable = Nullable::of(&json!({"/problem": "string", "/pages/*/exit": "number"}));

    let grown = json!({"problem": "slow", "left_out": 0, "pages": [{"path": [], "exit": 3, "kind": "help"}]});

    assert!(breaks(&recorded, &grown, &nullable).is_empty());
}

#[test]
fn a_recorded_null_breaks_with_a_value_of_another_type_or_with_no_declared_type() {
    let recorded = json!({"problem": null, "pages": [{"exit": null, "failure": null}]});
    let nullable = Nullable::of(&json!({"/problem": "string", "/pages/*/exit": "number"}));

    let now = json!({"problem": 4, "pages": [{"exit": null, "failure": "signal"}]});

    assert_eq!(
        said(breaks(&recorded, &now, &nullable)),
        [
            "/pages/0/failure is null in the recording, and its `nullable` names no type for it",
            "/problem is a number and the recording declares a string",
        ]
    );
}

#[test]
fn a_status_or_content_type_that_differs_breaks_a_recorded_reply() {
    let recorded = json!({"status": 204, "content_type": ""});

    let now = json!({"status": 200, "content_type": "application/json", "body": {}});

    assert_eq!(
        said(reply_breaks(&recorded, &now, &Nullable::default())),
        [
            "/status is 200 and was 204",
            r#"/content_type is "application/json" and was """#,
        ]
    );
}

#[test]
fn a_dated_break_entry_admits_the_breaks_of_its_field_and_no_other() {
    let recorded = json!({"status": 200, "body": {"tool": {"name": "shelf"}, "board": true}});
    let now = json!({"status": 200, "body": {"tool": 1}});
    let recording = json!({"breaks": [
        {"date": "2027-01-04", "reason": "The owner agreed to retype the tool.", "pointer": "/body/tool"}
    ]});

    let problems = unadmitted(
        &recording,
        reply_breaks(&recorded, &now, &Nullable::default()),
    );

    assert_eq!(problems, ["/body/board is missing"]);
}

#[test]
fn a_break_entry_without_a_date_or_a_reason_or_that_admits_nothing_fails() {
    let recorded = json!({"status": 200, "body": {"board": true}});
    let now = json!({"status": 200, "body": {}});
    let recording = json!({"breaks": [
        {"date": "4 January", "reason": "", "pointer": "/body/board"},
        {"date": "2027-01-04", "reason": "Stale.", "pointer": "/body/tool"},
        {"date": "2027-01-04", "reason": "No field."}
    ]});

    let problems = unadmitted(
        &recording,
        reply_breaks(&recorded, &now, &Nullable::default()),
    );

    assert_eq!(
        problems,
        [
            r#"the break entry {"date":"4 January","pointer":"/body/board","reason":""} needs a date as YYYY-MM-DD, a reason and a pointer"#,
            r#"the break entry {"date":"2027-01-04","reason":"No field."} needs a date as YYYY-MM-DD, a reason and a pointer"#,
            r#"the break entry {"date":"2027-01-04","pointer":"/body/tool","reason":"Stale."} admits no break; remove it"#,
            r#"the break entry {"date":"2027-01-04","reason":"No field."} admits no break; remove it"#,
        ]
    );
}

/// Returns each route that src/server/route.rs documents on a variant of
/// `Route`, such as `POST /api/runs/<id>/cancel`, without its query.
fn documented_routes() -> BTreeSet<String> {
    let source =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/server/route.rs"))
            .unwrap();
    source
        .lines()
        .filter_map(|line| line.trim().strip_prefix("/// `"))
        .filter_map(|rest| rest.split_once('`').map(|(route, _)| route))
        .filter(|route| route.starts_with("GET /api/") || route.starts_with("POST /api/"))
        .map(|route| route.split('?').next().unwrap().to_owned())
        .collect()
}

#[test]
fn every_route_without_a_published_schema_has_one_recording() {
    let documented = documented_routes();
    assert!(documented.contains("POST /api/session"), "{documented:?}");
    let mut recorded: Vec<String> = recordings()
        .iter()
        .map(|(_, recording)| recording["route"].as_str().unwrap().to_owned())
        .collect();
    recorded.sort();

    let unpublished: Vec<String> = documented
        .into_iter()
        .filter(|route| !PUBLISHED.contains(&route.as_str()))
        .collect();

    assert_eq!(
        recorded, unpublished,
        "tests/released/http/ holds one recording for each route of src/server/route.rs \
         whose reply has no published JSON Schema"
    );
}
