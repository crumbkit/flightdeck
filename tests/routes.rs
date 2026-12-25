//! The routes that run commands, through the page's server on a real
//! socket: `POST /api/runs`, `POST /api/previews`,
//! `POST /api/confirmations/<id>`, `POST /api/runs/<id>/cancel` and
//! `POST /api/choices`. The
//! tests run shelf and reading, which `scripts/install-test-tools.sh`
//! installs, and `unruly`, the runner tests' fake tool.
//!
//! A test that runs a fake tool written as a shell script, or that signals
//! a process through rustix, runs on Unix alone, because Windows runs no
//! shell script as a program and has no signals.

#![cfg(test)]

#[path = "support/http.rs"]
#[expect(dead_code, reason = "these tests use only part of the shared client")]
mod http;
#[path = "support/serving.rs"]
#[expect(dead_code, reason = "these tests use only part of the shared harness")]
mod serving;
#[path = "support/signals.rs"]
mod signals;

#[cfg(unix)]
use std::time::Duration;

#[cfg(unix)]
use crumbkit_flightdeck::runner;
#[cfg(unix)]
use crumbkit_flightdeck::server::Settings;
use http::{Call, Lines, Reply};
use serde_json::{Value, json};
#[cfg(unix)]
use serving::unruly;
use serving::{Running, Setup, Then, serving, test_tool};

/// A page that has exchanged its launch code.
struct Page<'a> {
    running: &'a Running<'a>,
    token: String,
}

impl<'a> Page<'a> {
    fn of(running: &'a Running<'a>) -> Self {
        Self {
            running,
            token: running.token(),
        }
    }

    /// Returns the `POST` of `body` to `path` with the token.
    fn post(&self, path: &str, body: &Value) -> Call {
        Call::post(self.running.port, path, &body.to_string()).bearer(&self.token)
    }

    /// Sends `body` to `path` and returns the whole reply.
    fn send(&self, path: &str, body: &Value) -> Reply {
        self.post(path, body).send(self.running.port)
    }

    /// Sends `body` to `path` and returns the stream, after checking that
    /// it is a stream.
    fn stream(&self, path: &str, body: &Value) -> Lines {
        let lines = self.post(path, body).stream(self.running.port);
        assert_eq!(lines.reply.status, 200);
        assert_eq!(
            lines.reply.header("Content-Type"),
            Some("application/x-ndjson")
        );
        lines
    }

    /// Runs `body` and returns every line of its stream.
    fn run(&self, body: &Value) -> Vec<Value> {
        self.stream("/api/runs", body).rest()
    }

    /// Previews `body` and returns the confirmation id that its stream
    /// carries.
    fn confirmation(&self, body: &Value) -> String {
        let lines = self.stream("/api/previews", body).rest();
        let ended = lines.last().unwrap();
        assert_eq!(ended["outcome"]["kind"], "result", "{lines:?}");
        ended["confirmation"].as_str().unwrap().to_owned()
    }

    /// Returns the ids of the books that `books list --all` prints.
    fn book_ids(&self) -> Vec<u64> {
        let lines = self.run(&json!({"path": ["books", "list"], "values": {"--all": true}}));
        let document: Value = serde_json::from_str(lines[1]["text"].as_str().unwrap()).unwrap();
        document["data"]
            .as_array()
            .unwrap()
            .iter()
            .map(|book| book["id"].as_u64().unwrap())
            .collect()
    }
}

/// Returns the request to remove the book `id`.
fn remove(id: &str) -> Value {
    json!({"path": ["books", "remove"], "values": {"<ID>": [id]}})
}

/// Returns the request for the choices of `argument` of `target` from the
/// rows of `source`.
fn choices(source: &[&str], target: &[&str], argument: &str) -> Value {
    json!({"source": source, "target": target, "argument": argument})
}

/// Asserts that `reply` is a runner's refusal with `status` and `code`, and
/// returns its failure document.
fn refused(reply: &Reply, status: u16, code: &str) -> Value {
    let document = reply.json();
    assert_eq!(
        (reply.status, document["code"].as_str()),
        (status, Some(code)),
        "{document}"
    );
    assert_eq!(
        reply.header("Content-Type"),
        Some("application/problem+json")
    );
    assert_eq!(document["schema"], "flightdeck/failure/v1");
    document
}

/// Returns the process id that `unruly child linger` or `unruly child spew`
/// prints on its first line.
#[cfg(unix)]
fn linger_pid(lines: &mut Lines) -> rustix::process::Pid {
    let started = lines.next_event().unwrap();
    assert_eq!(started["event"], "started");
    let line = lines.next_event().unwrap();
    let document: Value = serde_json::from_str(line["text"].as_str().unwrap()).unwrap();
    let pid = document["data"]["pid"].as_i64().unwrap();
    rustix::process::Pid::from_raw(i32::try_from(pid).unwrap()).unwrap()
}

/// Waits up to `limit` for the process `pid` to be gone, and returns
/// whether it is.
#[cfg(unix)]
fn gone_within(pid: rustix::process::Pid, limit: Duration) -> bool {
    let deadline = crumbkit_flightdeck::clock::instant() + limit;
    while crumbkit_flightdeck::clock::instant() < deadline {
        if rustix::process::test_kill_process(pid).is_err() {
            return true;
        }
        #[expect(
            clippy::disallowed_methods,
            reason = "nothing else tells the test when another process has exited"
        )]
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

/// Waits up to ten seconds for the process `pid` to be gone, and returns
/// whether it is.
#[cfg(unix)]
fn gone(pid: rustix::process::Pid) -> bool {
    gone_within(pid, Duration::from_secs(10))
}

#[test]
fn every_run_route_refuses_a_request_without_the_token_or_with_a_wrong_one_and_runs_nothing() {
    serving(Setup::shelf(), |running| {
        let page = Page::of(running);
        let id = page.confirmation(&remove("2"));
        let routes = [
            ("/api/runs".to_owned(), remove("2")),
            ("/api/previews".to_owned(), remove("2")),
            (format!("/api/confirmations/{id}"), remove("2")),
            ("/api/runs/1/cancel".to_owned(), json!({})),
            (
                "/api/choices".to_owned(),
                choices(&["books", "list"], &["books", "show"], "<ID>"),
            ),
        ];
        let wrong = "0".repeat(64);

        for (path, body) in &routes {
            let call = || Call::post(running.port, path, &body.to_string());
            let without = call().send(running.port);
            let with_wrong = call().bearer(&wrong).send(running.port);

            for reply in [without, with_wrong] {
                assert_eq!(reply.status, 401, "{path}");
                assert_eq!(reply.code(), "flightdeck::session::unauthorized", "{path}");
            }
        }

        assert_eq!(page.book_ids(), [1, 2, 3, 4, 5, 6]);
        let confirmed = page.stream(&format!("/api/confirmations/{id}"), &remove("2"));
        assert_eq!(
            confirmed.rest().last().unwrap()["outcome"]["kind"],
            "result"
        );
        Then::Stop
    });
}

#[test]
fn a_hidden_command_is_refused_with_422_and_the_path_as_words() {
    serving(Setup::shelf(), |running| {
        let page = Page::of(running);

        let reply = page.send("/api/runs", &json!({"path": ["aliases", "list"]}));

        let document = refused(&reply, 422, "flightdeck::run::refused");
        assert_eq!(document["fields"]["reason"], "unknown_command");
        assert_eq!(document["fields"]["path"], json!(["aliases", "list"]));
        Then::Stop
    });
}

#[test]
fn an_unknown_argument_is_refused_with_its_name_for_the_page_to_mark() {
    serving(Setup::shelf(), |running| {
        let page = Page::of(running);

        let reply = page.send(
            "/api/runs",
            &json!({"path": ["books", "list"], "values": {"--from": "ids.txt"}}),
        );

        let document = refused(&reply, 422, "flightdeck::run::refused");
        assert_eq!(document["fields"]["argument"], "--from");
        assert_eq!(document["fields"]["reason"], "unknown_argument");
        Then::Stop
    });
}

#[test]
fn a_body_that_is_not_a_run_request_is_refused_with_400() {
    serving(Setup::shelf(), |running| {
        let page = Page::of(running);

        let reply = page.send("/api/runs", &json!({"path": "books list"}));

        assert_eq!(reply.status, 400);
        assert_eq!(reply.code(), "flightdeck::request::body");
        Then::Stop
    });
}

#[test]
fn a_value_that_starts_with_a_dash_reaches_the_tool_as_the_options_value() {
    serving(Setup::shelf(), |running| {
        let page = Page::of(running);

        let lines = page.run(&json!({"path": ["books", "list"], "values": {"--limit": "-1"}}));

        // shelf refuses -1 as a value of --limit, which it reads only when
        // -1 arrives as that value.
        let ended = lines.last().unwrap();
        assert_eq!(ended["outcome"]["kind"], "tool_failure", "{lines:?}");
        assert_eq!(ended["outcome"]["failure"]["code"], "shelf::cli::usage");
        assert_eq!(ended["outcome"]["failure"]["fields"]["value"], "-1");
        assert_eq!(ended["exit"], 2);
        Then::Stop
    });
}

#[test]
fn a_positional_value_that_starts_with_a_dash_reaches_the_tool_after_the_separator() {
    serving(Setup::shelf(), |running| {
        let page = Page::of(running);

        let lines = page.stream("/api/previews", &remove("-1")).rest();

        // shelf reads -1 as the value of <ID> only after `--`. Before it,
        // shelf refuses -1 as an unknown flag and names no value.
        let ended = lines.last().unwrap();
        assert_eq!(ended["outcome"]["kind"], "tool_failure", "{lines:?}");
        let failure = &ended["outcome"]["failure"];
        assert_eq!(failure["code"], "shelf::cli::usage");
        assert_eq!(failure["fields"]["argument"], "<ID>...");
        assert_eq!(failure["fields"]["value"], "-1");
        assert_eq!(page.book_ids(), [1, 2, 3, 4, 5, 6]);
        Then::Stop
    });
}

#[test]
fn books_remove_without_a_confirmation_id_is_refused() {
    serving(Setup::shelf(), |running| {
        let page = Page::of(running);

        let reply = page.send("/api/runs", &remove("2"));

        refused(&reply, 422, "flightdeck::run::needs_confirmation");
        assert_eq!(page.book_ids(), [1, 2, 3, 4, 5, 6]);
        Then::Stop
    });
}

#[test]
fn a_preview_streams_its_dry_run_and_ends_with_the_confirmation_id() {
    serving(Setup::shelf(), |running| {
        let page = Page::of(running);

        let lines = page.stream("/api/previews", &remove("2")).rest();

        let started = &lines[0];
        assert_eq!(started["event"], "started");
        assert_eq!(started["preview"], true);
        assert_eq!(started["confirmation"], Value::Null);
        assert_eq!(started["line"], "shelf books remove 2");
        let ended = lines.last().unwrap();
        assert_eq!(ended["event"], "ended");
        assert_eq!(ended["outcome"]["kind"], "result");
        assert_eq!(ended["confirmation"].as_str().unwrap().len(), 32);
        assert_eq!(page.book_ids(), [1, 2, 3, 4, 5, 6]);
        Then::Stop
    });
}

#[test]
fn a_confirmation_id_for_books_remove_2_does_not_run_books_remove_3() {
    serving(Setup::shelf(), |running| {
        let page = Page::of(running);
        let id = page.confirmation(&remove("2"));

        let reply = page.send(&format!("/api/confirmations/{id}"), &remove("3"));

        let document = refused(&reply, 422, "flightdeck::run::confirmation");
        assert_eq!(document["fields"]["reason"], "mismatch");
        assert_eq!(page.book_ids(), [1, 2, 3, 4, 5, 6]);
        Then::Stop
    });
}

#[test]
fn a_confirmation_id_runs_its_command_once() {
    serving(Setup::shelf(), |running| {
        let page = Page::of(running);
        let id = page.confirmation(&remove("2"));
        let path = format!("/api/confirmations/{id}");

        let first = page.stream(&path, &remove("2")).rest();
        let second = page.send(&path, &remove("2"));

        assert_eq!(first.last().unwrap()["outcome"]["kind"], "result");
        let document = refused(&second, 422, "flightdeck::run::confirmation");
        assert_eq!(document["fields"]["reason"], "unknown");
        assert_eq!(page.book_ids(), [1, 3, 4, 5, 6]);
        Then::Stop
    });
}

#[test]
fn read_only_refuses_books_remove_at_preview_and_with_an_id() {
    serving(Setup::shelf().read_only(), |running| {
        let page = Page::of(running);
        let id = "0".repeat(32);

        let preview = page.send("/api/previews", &remove("2"));
        let confirm = page.send(&format!("/api/confirmations/{id}"), &remove("2"));

        refused(&preview, 422, "flightdeck::run::read_only");
        refused(&confirm, 422, "flightdeck::run::read_only");
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn a_preview_of_a_command_without_dry_run_is_one_started_line_with_the_id() {
    serving(Setup::of(unruly()), |running| {
        let page = Page::of(running);
        let both = json!({"path": ["child", "both"]});

        let lines = page.stream("/api/previews", &both).rest();
        let id = lines[0]["confirmation"].as_str().unwrap();
        let confirmed = page
            .stream(&format!("/api/confirmations/{id}"), &both)
            .rest();

        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0]["event"], "started");
        assert_eq!(lines[0]["preview"], false);
        assert_eq!(lines[0]["run"], Value::Null);
        assert_eq!(confirmed.last().unwrap()["outcome"]["kind"], "result");
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn a_command_that_runs_a_program_runs_only_with_a_confirmation_id_for_the_same_vector() {
    serving(Setup::of(unruly()), |running| {
        let page = Page::of(running);
        let launch = json!({"path": ["child", "launch"], "values": {"<PROGRAM>": ["echo", "hi"]}});
        let dry = json!({"path": ["child", "launch"], "values": {"<PROGRAM>": ["echo", "ho"]}});

        let bare = page.send("/api/runs", &launch);
        let preview = page.stream("/api/previews", &launch).rest();
        let id = preview[0]["confirmation"].as_str().unwrap();
        let other = page.send(&format!("/api/confirmations/{id}"), &dry);
        let id = page.stream("/api/previews", &launch).rest()[0]["confirmation"]
            .as_str()
            .unwrap()
            .to_owned();
        let confirmed = page
            .stream(&format!("/api/confirmations/{id}"), &launch)
            .rest();

        refused(&bare, 422, "flightdeck::run::needs_confirmation");
        assert_eq!(preview.len(), 1, "a preview runs nothing: {preview:?}");
        assert_eq!(preview[0]["preview"], false);
        assert_eq!(preview[0]["run"], Value::Null);
        assert_eq!(preview[0]["line"], "unruly child launch -- echo hi");
        refused(&other, 422, "flightdeck::run::confirmation");
        assert_eq!(confirmed.last().unwrap()["outcome"]["kind"], "result");
        let words = confirmed
            .iter()
            .find(|line| line["event"] == "line")
            .and_then(|line| line["text"].as_str())
            .unwrap();
        assert!(words.contains(" --yes -- echo hi"), "{words}");
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn the_preview_of_a_value_with_a_backtick_gives_no_line() {
    serving(Setup::of(unruly()), |running| {
        let page = Page::of(running);
        let launch = json!({
            "path": ["child", "launch"],
            "values": {"<PROGRAM>": ["echo", "a`b"]}
        });

        let preview = page.stream("/api/previews", &launch).rest();

        assert_eq!(preview[0]["event"], "started");
        assert_eq!(preview[0]["line"], Value::Null);
        assert_eq!(preview[0]["confirmed_line"], Value::Null);
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn the_preview_of_a_program_with_an_assignment_gives_the_confirmed_line_with_yes_before_the_separator()
 {
    serving(Setup::of(unruly()), |running| {
        let page = Page::of(running);
        let launch = json!({
            "path": ["child", "launch"],
            "values": {"<PROGRAM>": ["env", "RUST_LOG=debug", "cargo", "run"]}
        });

        let preview = page.stream("/api/previews", &launch).rest();

        assert_eq!(
            preview[0]["confirmed_line"],
            "unruly child launch --yes -- env RUST_LOG=debug cargo run"
        );
        assert_eq!(
            preview[0]["line"],
            "unruly child launch -- env RUST_LOG=debug cargo run"
        );
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn read_only_refuses_a_command_that_runs_a_program_at_preview_and_with_an_id() {
    serving(Setup::of(unruly()).read_only(), |running| {
        let page = Page::of(running);
        let launch = json!({"path": ["child", "launch"], "values": {"<PROGRAM>": ["echo"]}});
        let id = "0".repeat(32);

        let preview = page.send("/api/previews", &launch);
        let confirm = page.send(&format!("/api/confirmations/{id}"), &launch);

        refused(&preview, 422, "flightdeck::run::read_only");
        refused(&confirm, 422, "flightdeck::run::read_only");
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn a_read_only_command_that_reaches_outside_the_tool_runs_without_a_confirmation() {
    serving(Setup::of(unruly()), |running| {
        let page = Page::of(running);
        let fetch = json!({"path": ["child", "fetch"]});

        let lines = page.stream("/api/runs", &fetch).rest();

        assert_eq!(lines.last().unwrap()["outcome"]["kind"], "result");
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn a_destructive_command_that_runs_a_program_still_previews_with_its_dry_run() {
    serving(Setup::of(unruly()), |running| {
        let page = Page::of(running);
        let sweep = json!({"path": ["child", "sweep"]});

        let bare = page.send("/api/runs", &sweep);
        let lines = page.stream("/api/previews", &sweep).rest();

        refused(&bare, 422, "flightdeck::run::needs_confirmation");
        assert_eq!(lines[0]["preview"], true);
        assert_eq!(
            lines.last().unwrap()["confirmation"]
                .as_str()
                .unwrap()
                .len(),
            32
        );
        Then::Stop
    });
}

#[test]
fn a_stream_from_reading_sends_started_then_each_entry_as_its_own_line_then_ended() {
    let lists = tempfile::tempdir().unwrap();
    std::fs::write(lists.path().join("to-read.txt"), "Book 1\nBook 2\nBook 3\n").unwrap();
    let setup = Setup::of(test_tool("reading")).env("READING_DIR", lists.path());
    serving(setup, |running| {
        let page = Page::of(running);
        let request = json!({"path": ["entries", "stream"], "values": {"--list": "to-read"}});

        let lines = page.run(&request);

        let events: Vec<&str> = lines
            .iter()
            .map(|line| line["event"].as_str().unwrap())
            .collect();
        assert_eq!(events.first(), Some(&"started"));
        assert_eq!(events.last(), Some(&"ended"));
        let titles: Vec<String> = lines
            .iter()
            .filter(|line| line["event"] == "line")
            .map(|line| serde_json::from_str::<Value>(line["text"].as_str().unwrap()).unwrap())
            .filter_map(|document| document["data"]["title"].as_str().map(str::to_owned))
            .collect();
        assert_eq!(titles, ["Book 1", "Book 2", "Book 3"]);
        let started = &lines[0];
        assert_eq!(started["run"], "1");
        assert_eq!(started["line"], "reading entries stream --list=to-read");
        assert!(
            started["started_at"].as_str().unwrap().ends_with('Z'),
            "{started}"
        );
        assert_eq!(lines.last().unwrap()["exit"], 0);
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn with_every_run_streaming_a_cancel_ends_one_with_exit_130_and_keeps_the_rows_that_arrived() {
    serving(Setup::of(unruly()), |running| {
        let page = Page::of(running);
        let wait = json!({"path": ["child", "wait"]});
        // Every run that the runner allows streams, each on a connection
        // of its own, so the cancel needs a connection the runs leave free.
        let mut streams: Vec<Lines> = (0..runner::MOST_RUNS)
            .map(|_| page.stream("/api/runs", &wait))
            .collect();
        let mut first = streams.remove(0);
        let started = first.next_event().unwrap();
        let arrived: Vec<Value> = (0..3).map(|_| first.next_event().unwrap()).collect();
        let run = started["run"].as_str().unwrap();
        let cancel = format!("/api/runs/{run}/cancel");

        let cancelled = page.send(&cancel, &json!({}));
        let rest = first.rest();
        let again = page.send(&cancel, &json!({}));

        assert_eq!(cancelled.status, 204);
        assert!(cancelled.body.is_empty());
        let numbers: Vec<Value> = arrived
            .iter()
            .map(|line| {
                assert_eq!(line["event"], "line", "{line}");
                let document: Value = serde_json::from_str(line["text"].as_str().unwrap()).unwrap();
                document["data"]["n"].clone()
            })
            .collect();
        assert_eq!(numbers, [1, 2, 3]);
        let ended = rest.last().unwrap();
        assert_eq!(ended["outcome"]["kind"], "cancelled", "{ended}");
        assert_eq!(ended["exit"], 130);
        refused(&again, 404, "flightdeck::run::not_running");
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn a_run_over_the_runners_cap_is_refused_with_503_and_busy() {
    let setup = Setup::of(unruly()).runner(runner::Settings::new().most_runs(1));
    serving(setup, |running| {
        let page = Page::of(running);
        let wait = json!({"path": ["child", "wait"]});
        let mut holding = page.stream("/api/runs", &wait);
        holding.next_event().unwrap();

        let reply = page.send("/api/runs", &wait);

        refused(&reply, 503, "flightdeck::run::busy");
        Then::Stop
    });
}

#[test]
fn a_missing_binary_is_refused_with_500_and_spawn() {
    let missing = tempfile::tempdir().unwrap();
    let setup = Setup::shelf().program(missing.path().join("no-such-tool"));
    serving(setup, |running| {
        let page = Page::of(running);

        let reply = page.send("/api/runs", &json!({"path": ["books", "list"]}));

        let document = refused(&reply, 500, "flightdeck::run::spawn");
        assert_eq!(document["fields"]["tool"], "shelf");
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn a_silent_run_streams_alive_lines_until_its_output() {
    let setup = Setup::of(unruly()).server(
        Settings::new()
            .poll(Duration::from_millis(5))
            .keepalive(Duration::from_millis(20)),
    );
    serving(setup, |running| {
        let page = Page::of(running);
        let linger = json!({"path": ["child", "linger"], "values": {"<SECONDS>": "0.3"}});

        let lines = page.run(&linger);

        let alive = lines
            .iter()
            .position(|line| line["event"] == "alive")
            .unwrap();
        let last_line = lines
            .iter()
            .rposition(|line| line["event"] == "line")
            .unwrap();
        assert!(alive < last_line, "{lines:?}");
        assert_eq!(lines.last().unwrap()["outcome"]["kind"], "result");
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn a_client_that_disconnects_stops_its_run() {
    let setup = Setup::of(unruly()).server(
        Settings::new()
            .poll(Duration::from_millis(5))
            .keepalive(Duration::from_millis(20)),
    );
    serving(setup, |running| {
        let page = Page::of(running);
        let linger = json!({"path": ["child", "linger"], "values": {"<SECONDS>": "30"}});
        let mut lines = page.stream("/api/runs", &linger);
        let pid = linger_pid(&mut lines);

        drop(lines);

        // The child ignores SIGINT and SIGTERM for thirty seconds, so only
        // the cancel of a dropped run ends it this soon.
        assert!(gone(pid), "the child of a dropped stream still runs");
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn a_client_that_stays_connected_but_stops_reading_has_its_run_stopped_after_the_write_time() {
    let write_time = Duration::from_millis(200);
    let setup = Setup::of(unruly())
        .server(
            Settings::new()
                .poll(Duration::from_millis(5))
                .write_time(write_time),
        )
        // The run's output has no total limit, so only the write deadline
        // can end it.
        .runner(runner::Settings::new().limits(runner::Limits::new(4096, usize::MAX)));
    serving(setup, |running| {
        let page = Page::of(running);
        let spew = json!({"path": ["child", "spew"]});
        let mut held = page.stream("/api/runs", &spew);
        let pid = linger_pid(&mut held);

        // The client keeps the connection open and reads nothing more, so
        // the socket's buffers fill and a write waits for the client. The
        // default write time is ten seconds, so a child gone in five shows
        // that the setting ended the stream.
        assert!(
            gone_within(pid, Duration::from_secs(5)),
            "the child of a stream that nobody reads still runs"
        );
        drop(held);
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn stopping_the_server_cancels_a_run_that_outlasts_the_shutdown_grace_and_ends_its_stream() {
    let setup = Setup::of(unruly()).runner(
        runner::Settings::new()
            .shutdown_grace(Duration::from_millis(100))
            .escalation(runner::Escalation::new(
                Duration::from_millis(200),
                Duration::from_millis(200),
            )),
    );
    serving(setup, |running| {
        let page = Page::of(running);
        let linger = json!({"path": ["child", "linger"], "values": {"<SECONDS>": "30"}});
        let mut lines = page.stream("/api/runs", &linger);
        let pid = linger_pid(&mut lines);

        running.stop();
        let rest = lines.rest();

        let ended = rest.last().unwrap();
        assert_eq!(ended["event"], "ended", "{rest:?}");
        assert_eq!(ended["outcome"]["kind"], "cancelled");
        assert!(gone(pid), "the child outlived the server");
        Then::Wait
    });
}

#[test]
fn the_choices_of_books_show_are_the_ids_of_the_six_books_of_books_list() {
    serving(Setup::shelf(), |running| {
        let page = Page::of(running);

        let reply = page.send(
            "/api/choices",
            &choices(&["books", "list"], &["books", "show"], "<ID>"),
        );

        assert_eq!(reply.status, 200);
        assert_eq!(reply.header("Content-Type"), Some("application/json"));
        let document = reply.json();
        assert_eq!(document["source"], json!(["books", "list"]));
        assert_eq!(document["column"], "id");
        assert_eq!(document["truncated"], false);
        let values: Vec<&str> = document["choices"]
            .as_array()
            .unwrap()
            .iter()
            .map(|choice| choice["value"].as_str().unwrap())
            .collect();
        assert_eq!(values, ["1", "2", "3", "4", "5", "6"]);
        Then::Stop
    });
}

#[test]
fn the_choices_route_refuses_a_source_that_is_not_read_only_and_runs_nothing() {
    serving(Setup::shelf(), |running| {
        let page = Page::of(running);

        let reply = page.send(
            "/api/choices",
            &choices(&["books", "remove"], &["books", "show"], "<ID>"),
        );

        let document = refused(&reply, 422, "flightdeck::run::refused");
        assert_eq!(document["fields"]["reason"], "not_read_only");
        assert_eq!(document["fields"]["path"], json!(["books", "remove"]));
        assert_eq!(page.book_ids(), [1, 2, 3, 4, 5, 6]);
        Then::Stop
    });
}

#[test]
fn the_choices_route_refuses_a_source_that_the_model_did_not_infer() {
    serving(Setup::shelf(), |running| {
        let page = Page::of(running);
        let uninferred = [
            // books summarize prints no id column.
            choices(&["books", "summarize"], &["books", "show"], "<ID>"),
            // --from is no positional whose value name is ID.
            choices(&["books", "list"], &["books", "show"], "--from"),
            // A link never goes from a command to itself.
            choices(&["books", "show"], &["books", "show"], "<ID>"),
            // A hidden command is no source.
            choices(&["aliases", "list"], &["books", "show"], "<ID>"),
        ];

        for body in &uninferred {
            let reply = page.send("/api/choices", body);

            let document = refused(&reply, 422, "flightdeck::run::refused");
            assert_eq!(document["fields"]["reason"], "not_inferred", "{body}");
        }
        Then::Stop
    });
}

#[test]
fn a_body_that_is_not_a_choices_request_is_refused_with_400() {
    serving(Setup::shelf(), |running| {
        let page = Page::of(running);
        let mut extra = choices(&["books", "list"], &["books", "show"], "<ID>");
        extra["values"] = json!({"--limit": "1"});

        let reply = page.send("/api/choices", &extra);

        assert_eq!(reply.status, 400);
        assert_eq!(reply.code(), "flightdeck::request::body");
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn a_choices_request_over_the_runners_cap_is_refused_with_503_and_busy() {
    let setup = Setup::of(unruly()).runner(runner::Settings::new().most_runs(1));
    serving(setup, |running| {
        let page = Page::of(running);
        let mut holding = page.stream("/api/runs", &json!({"path": ["child", "wait"]}));
        holding.next_event().unwrap();

        let reply = page.send(
            "/api/choices",
            &choices(&["child", "roster"], &["child", "visit"], "<ID>"),
        );

        refused(&reply, 503, "flightdeck::run::busy");
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn a_source_that_outlasts_the_choices_time_is_stopped_and_answered_with_504() {
    let setup = Setup::of(unruly()).runner(
        runner::Settings::new()
            .choices_time(Duration::from_millis(200))
            .escalation(runner::Escalation::new(
                Duration::from_millis(200),
                Duration::from_millis(200),
            )),
    );
    serving(setup, |running| {
        let page = Page::of(running);
        let started = crumbkit_flightdeck::clock::instant();

        // The runner reads the shared fake clock, which stands still, so a
        // second thread keeps moving it past the choices time until the
        // sender drops, which happens when the request returns or panics.
        let reply = std::thread::scope(|scope| {
            let (stop, receiver) = std::sync::mpsc::channel::<()>();
            let clock = running.clock;
            scope.spawn(move || {
                while receiver.recv_timeout(Duration::from_millis(50))
                    == Err(std::sync::mpsc::RecvTimeoutError::Timeout)
                {
                    clock.advance(Duration::from_secs(1));
                }
            });
            let _stop = stop;
            page.send(
                "/api/choices",
                &choices(&["child", "roster"], &["child", "visit"], "<ID>"),
            )
        });

        assert!(crumbkit_flightdeck::clock::elapsed(started) < Duration::from_secs(5));
        let document = refused(&reply, 504, "flightdeck::choices::time_limit");
        assert_eq!(document["fields"]["path"], "child roster");
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn a_source_that_ends_without_a_listing_is_answered_with_502_and_how_it_ended() {
    serving(Setup::of(unruly()), |running| {
        let page = Page::of(running);

        let reply = page.send(
            "/api/choices",
            &choices(&["child", "ledger"], &["child", "visit"], "<ID>"),
        );

        let document = refused(&reply, 502, "flightdeck::choices::no_listing");
        assert_eq!(document["fields"]["path"], "child ledger");
        assert_eq!(document["fields"]["outcome"], "failed");
        Then::Stop
    });
}

#[test]
fn a_run_with_a_directory_reads_a_relative_path_from_that_directory() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("ids.txt"), "2\n5\n").unwrap();
    serving(Setup::shelf(), |running| {
        let page = Page::of(running);

        let lines = page.run(&json!({
            "path": ["books", "show"],
            "values": {"--from": "ids.txt"},
            "directory": directory.path(),
        }));

        assert_eq!(
            lines.last().unwrap()["outcome"]["kind"],
            "result",
            "{lines:?}"
        );
        let document: Value = serde_json::from_str(lines[1]["text"].as_str().unwrap()).unwrap();
        assert_eq!(document["data"][0]["id"], 2);
        assert_eq!(document["data"][1]["id"], 5);
        Then::Stop
    });
}

/// Returns each directory that a run must refuse, by the reason that its
/// refusal gives. Each one stands inside `base`, so the list holds on every
/// system.
fn bad_directories(base: &std::path::Path) -> Vec<(String, &'static str)> {
    let file = base.join("a-file");
    std::fs::write(&file, "").unwrap();
    let text = |path: std::path::PathBuf| path.to_str().unwrap().to_owned();
    vec![
        ("notes".to_owned(), "not_absolute"),
        (String::new(), "not_absolute"),
        (text(base.join("a\nb")), "control"),
        (text(base.join("missing")), "not_a_directory"),
        (text(file), "not_a_directory"),
    ]
}

#[test]
fn a_run_or_a_preview_in_a_directory_that_cannot_be_used_is_refused_with_422_and_runs_nothing() {
    let base = tempfile::tempdir().unwrap();
    serving(Setup::shelf(), |running| {
        let page = Page::of(running);
        for (directory, reason) in bad_directories(base.path()) {
            let run = json!({"path": ["books", "list"], "directory": directory});
            let removal = json!({
                "path": ["books", "remove"],
                "values": {"<ID>": ["2"]},
                "directory": directory,
            });
            for (route, body) in [("/api/runs", &run), ("/api/previews", &removal)] {
                let document = refused(&page.send(route, body), 422, "flightdeck::run::directory");
                assert_eq!(document["fields"]["reason"], reason, "{directory:?}");
                let message = document["message"].as_str().unwrap();
                assert!(
                    directory.is_empty() || !message.contains(&directory),
                    "{document}"
                );
            }
        }
        assert_eq!(page.book_ids(), [1, 2, 3, 4, 5, 6]);
        Then::Stop
    });
}

#[test]
fn a_confirmation_id_runs_only_in_the_directory_of_its_preview() {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    let in_directory = |directory: &std::path::Path| {
        json!({
            "path": ["books", "remove"],
            "values": {"<ID>": ["2"]},
            "directory": directory,
        })
    };
    serving(Setup::shelf(), |running| {
        let page = Page::of(running);

        let id = page.confirmation(&in_directory(first.path()));
        let elsewhere = page.send(
            &format!("/api/confirmations/{id}"),
            &in_directory(second.path()),
        );
        let document = refused(&elsewhere, 422, "flightdeck::run::confirmation");
        assert_eq!(document["fields"]["reason"], "mismatch");
        assert_eq!(page.book_ids(), [1, 2, 3, 4, 5, 6]);

        let id = page.confirmation(&in_directory(first.path()));
        let lines = page
            .stream(
                &format!("/api/confirmations/{id}"),
                &in_directory(first.path()),
            )
            .rest();
        assert_eq!(lines.last().unwrap()["outcome"]["kind"], "result");
        assert_eq!(page.book_ids(), [1, 3, 4, 5, 6]);
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn the_choices_route_lists_a_source_from_the_directory_it_is_sent() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("a-book"), "").unwrap();
    serving(Setup::of(unruly()), |running| {
        let page = Page::of(running);
        let mut request = choices(&["child", "drawer"], &["child", "visit"], "<ID>");
        request["directory"] = json!(directory.path());

        let reply = page.send("/api/choices", &request);

        assert_eq!(reply.status, 200, "{:?}", reply.json());
        assert_eq!(reply.json()["choices"][0]["value"], "a-book");
        Then::Stop
    });
}

#[test]
fn the_choices_route_refuses_a_directory_that_cannot_be_used_and_runs_nothing() {
    let base = tempfile::tempdir().unwrap();
    serving(Setup::shelf(), |running| {
        let page = Page::of(running);
        for (directory, reason) in bad_directories(base.path()) {
            let mut request = choices(&["books", "list"], &["books", "show"], "<ID>");
            request["directory"] = json!(directory);

            let reply = page.send("/api/choices", &request);

            let document = refused(&reply, 422, "flightdeck::run::directory");
            assert_eq!(document["fields"]["reason"], reason, "{directory:?}");
        }
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn a_directory_that_exists_but_cannot_be_entered_is_refused_with_422_and_runs_nothing() {
    use std::os::unix::fs::PermissionsExt as _;

    let base = tempfile::tempdir().unwrap();
    let closed = base.path().join("closed");
    std::fs::create_dir(&closed).unwrap();
    std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o000)).unwrap();
    serving(Setup::shelf(), |running| {
        let page = Page::of(running);

        let reply = page.send(
            "/api/runs",
            &json!({"path": ["books", "list"], "directory": closed}),
        );

        let document = refused(&reply, 422, "flightdeck::run::directory");
        assert_eq!(document["fields"]["reason"], "not_a_directory");
        Then::Stop
    });
    std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o700)).unwrap();
}

#[cfg(unix)]
#[test]
fn a_run_in_a_directory_named_through_a_symlink_gets_that_path_as_pwd() {
    let base = tempfile::tempdir().unwrap();
    let real = base.path().join("real");
    let link = base.path().join("link");
    std::fs::create_dir(&real).unwrap();
    std::os::unix::fs::symlink(&real, &link).unwrap();
    serving(Setup::of(unruly()), |running| {
        let page = Page::of(running);

        let lines = page.run(&json!({"path": ["child", "where"], "directory": link}));

        let document: Value = serde_json::from_str(lines[1]["text"].as_str().unwrap()).unwrap();
        assert_eq!(document["data"]["pwd"], json!(link));
        Then::Stop
    });
}

/// Returns the request to remove book 2 in `directory`.
fn remove_in(directory: &Value) -> Value {
    json!({"path": ["books", "remove"], "values": {"<ID>": ["2"]}, "directory": directory})
}

#[test]
fn a_bad_or_removed_directory_sent_to_a_confirmation_is_refused_with_422_and_keeps_the_id() {
    let base = tempfile::tempdir().unwrap();
    let directory = base.path().join("work");
    std::fs::create_dir(&directory).unwrap();
    let work = json!(directory);
    serving(Setup::shelf(), |running| {
        let page = Page::of(running);
        let id = page.confirmation(&remove_in(&work));
        let path = format!("/api/confirmations/{id}");

        let bad = page.send(&path, &remove_in(&json!("notes")));
        let document = refused(&bad, 422, "flightdeck::run::directory");
        assert_eq!(document["fields"]["reason"], "not_absolute");

        std::fs::remove_dir(&directory).unwrap();
        let removed = page.send(&path, &remove_in(&work));
        let document = refused(&removed, 422, "flightdeck::run::directory");
        assert_eq!(document["fields"]["reason"], "not_a_directory");
        assert_eq!(page.book_ids(), [1, 2, 3, 4, 5, 6]);

        std::fs::create_dir(&directory).unwrap();
        let lines = page.stream(&path, &remove_in(&work)).rest();
        assert_eq!(
            lines.last().unwrap()["outcome"]["kind"],
            "result",
            "{lines:?}"
        );
        assert_eq!(page.book_ids(), [1, 3, 4, 5, 6]);
        Then::Stop
    });
}

#[test]
fn a_preview_without_a_directory_cannot_be_confirmed_with_one_and_the_reverse() {
    let directory = tempfile::tempdir().unwrap();
    let inside = remove_in(&json!(directory.path()));
    serving(Setup::shelf(), |running| {
        let page = Page::of(running);

        let without = page.confirmation(&remove("2"));
        let reply = page.send(&format!("/api/confirmations/{without}"), &inside);
        let document = refused(&reply, 422, "flightdeck::run::confirmation");
        assert_eq!(document["fields"]["reason"], "mismatch");

        let with = page.confirmation(&inside);
        let reply = page.send(&format!("/api/confirmations/{with}"), &remove("2"));
        let document = refused(&reply, 422, "flightdeck::run::confirmation");
        assert_eq!(document["fields"]["reason"], "mismatch");

        assert_eq!(page.book_ids(), [1, 2, 3, 4, 5, 6]);
        Then::Stop
    });
}

// The workspaces routes, `GET /api/deck`, `GET /api/workspaces` and
// `GET /api/workspaces/<name>`, against the fake mxv in tests/fixtures/mxv.

/// Sends `GET path` with `token`.
fn get(running: &Running<'_>, path: &str, token: &str) -> Reply {
    Call::get(running.port, path)
        .bearer(token)
        .send(running.port)
}

#[cfg(unix)]
#[test]
fn the_workspaces_routes_refuse_a_request_without_the_token() {
    serving(Setup::without_tool(), |running| {
        for path in [
            "/api/deck",
            "/api/workspaces",
            "/api/workspaces/reading-list",
            "/api/workflows",
            "/api/workflows/development-flow",
        ] {
            let reply = Call::get(running.port, path).send(running.port);

            assert_eq!(reply.status, 401, "{path}");
            assert_eq!(reply.code(), "flightdeck::session::unauthorized", "{path}");
        }
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn the_workspaces_route_sends_the_document_that_workspaces_list_prints() {
    serving(Setup::without_tool(), |running| {
        let token = running.token();

        let reply = get(running, "/api/workspaces", &token);

        assert_eq!(reply.status, 200);
        let golden = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/golden/workspaces/list.json"),
        )
        .unwrap();
        let expected: Value = serde_json::from_slice(&golden).unwrap();
        assert_eq!(reply.json(), expected);
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn the_workspace_route_sends_the_document_that_workspaces_show_prints() {
    serving(Setup::without_tool(), |running| {
        let token = running.token();

        let reply = get(running, "/api/workspaces/reading-list", &token);

        assert_eq!(reply.status, 200);
        let golden = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/golden/workspaces/show.json"),
        )
        .unwrap();
        let expected: Value = serde_json::from_slice(&golden).unwrap();
        assert_eq!(reply.json(), expected);
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn a_workspace_name_that_flightdeck_refuses_gets_422_and_runs_no_mxv() {
    let directory = tempfile::tempdir().unwrap();
    let log = directory.path().join("runs");
    let setup = Setup::without_tool().mxv_env("FAKE_MXV_LOG", log.as_os_str());
    serving(setup, |running| {
        let token = running.token();

        let reply = get(running, "/api/workspaces/-rf", &token);

        assert_eq!(reply.status, 422);
        assert_eq!(reply.code(), "flightdeck::workspaces::name");
        Then::Stop
    });
    assert!(!log.exists());
}

#[cfg(unix)]
#[test]
fn a_workspace_that_mxv_does_not_know_gets_404_with_the_workspaces_code() {
    serving(Setup::without_tool(), |running| {
        let token = running.token();

        let reply = get(running, "/api/workspaces/no-such-workspace", &token);

        assert_eq!(reply.status, 404);
        assert_eq!(reply.code(), "flightdeck::workspaces::not_found");
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn a_failed_mxv_list_gets_502_with_mxvs_code() {
    serving(
        Setup::without_tool().mxv_env("FAKE_MXV_LIST", "fail"),
        |running| {
            let token = running.token();

            let reply = get(running, "/api/workspaces", &token);

            assert_eq!(reply.status, 502);
            assert_eq!(reply.code(), "flightdeck::workspaces::mxv_failed");
            assert_eq!(reply.json()["fields"]["mxv_code"], "mxv::store::unreadable");
            Then::Stop
        },
    );
}

#[cfg(unix)]
#[test]
fn an_mxv_that_will_not_start_gets_500_naming_flightdeck_mxv_and_no_directory() {
    serving(
        Setup::without_tool().mxv_program(std::path::PathBuf::from("/no/such/dir/mxv")),
        |running| {
            let token = running.token();

            let reply = get(running, "/api/workspaces", &token);

            assert_eq!(reply.status, 500);
            assert_eq!(reply.code(), "flightdeck::workspaces::mxv_missing");
            assert_eq!(
                reply.json()["message"],
                "cannot start mxv: install mxv, or set FLIGHTDECK_MXV to its path"
            );
            assert!(
                !reply.json().to_string().contains("/no/such"),
                "{}",
                reply.json()
            );
            Then::Stop
        },
    );
}

#[cfg(unix)]
#[test]
fn without_a_tool_the_deck_says_so_and_every_tool_route_answers_404() {
    serving(Setup::without_tool(), |running| {
        let token = running.token();

        assert_eq!(
            get(running, "/api/deck", &token).json(),
            json!({"tool": false, "board": true})
        );
        for path in ["/api/model", "/api/weight"] {
            assert_eq!(get(running, path, &token).status, 404, "{path}");
        }
        for path in [
            "/api/runs",
            "/api/previews",
            "/api/confirmations/1",
            "/api/runs/1/cancel",
            "/api/choices",
        ] {
            let reply = Call::post(running.port, path, "{}")
                .bearer(&token)
                .send(running.port);
            assert_eq!(reply.status, 404, "{path}");
        }
        Then::Stop
    });
}

#[test]
fn with_a_tool_the_deck_says_so() {
    serving(Setup::shelf(), |running| {
        let token = running.token();

        // The deck asks Board nothing, so it says true on Windows too,
        // where the fake board's shell script does not start.
        assert_eq!(
            get(running, "/api/deck", &token).json(),
            json!({"tool": true, "board": true})
        );
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn stopping_the_server_during_a_workspaces_query_ends_the_query_at_once() {
    let directory = tempfile::tempdir().unwrap();
    let log = directory.path().join("runs");
    let setup = Setup::without_tool()
        .mxv_env("FAKE_MXV_SLEEP", "30")
        .mxv_env("FAKE_MXV_LOG", &log);
    let started = crumbkit_flightdeck::clock::instant();
    serving(setup, |running| {
        let token = running.token();
        std::thread::scope(|scope| {
            let request = scope.spawn(|| get(running, "/api/workspaces", &token));
            // mxv has started and sleeps, so the query is still running
            // when the server stops.
            while !log.exists() {
                #[expect(
                    clippy::disallowed_methods,
                    reason = "the test waits for a child that it cannot observe otherwise"
                )]
                std::thread::sleep(Duration::from_millis(5));
            }
            running.stop();
            let reply = request.join().unwrap();
            assert_eq!(reply.status, 502, "{}", reply.json());
            // The stop came while mxv slept: no run slept to its end.
            let runs = std::fs::read_to_string(&log).unwrap_or_default();
            assert!(!runs.contains("woke"), "{runs}");
        });
        Then::Wait
    });
    assert!(crumbkit_flightdeck::clock::elapsed(started) < Duration::from_secs(5));
}

// The workflows routes, `GET /api/workflows` and `GET /api/workflows/<slug>`,
// against the fake board in tests/fixtures/board/fake.

/// Returns the golden document `name` of tests/golden/workflows/, which
/// tests/workflows.rs keeps equal to what the commands print.
#[cfg(unix)]
fn workflows_golden(name: &str) -> Value {
    let golden = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/golden/workflows")
            .join(name),
    )
    .unwrap();
    serde_json::from_slice(&golden).unwrap()
}

#[cfg(unix)]
#[test]
fn the_workflows_routes_send_the_documents_that_workflows_list_and_show_print() {
    serving(Setup::without_tool(), |running| {
        let token = running.token();

        let list = get(running, "/api/workflows", &token);
        let show = get(running, "/api/workflows/development-flow", &token);

        assert_eq!((list.status, show.status), (200, 200));
        assert_eq!(list.json(), workflows_golden("list.json"));
        assert_eq!(show.json(), workflows_golden("show-development-flow.json"));
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn the_api_refuses_a_slug_that_is_not_lowercase_words_joined_by_hyphens() {
    let directory = tempfile::tempdir().unwrap();
    let log = directory.path().join("runs");
    let setup = Setup::without_tool().board_env("FAKE_BOARD_LOG", log.as_os_str());
    serving(setup, |running| {
        let token = running.token();

        for slug in ["Development-Flow", "-rf", "a--b", "a%2Fb", "a_b"] {
            let reply = get(running, &format!("/api/workflows/{slug}"), &token);

            assert_eq!(reply.status, 422, "{slug}");
            assert_eq!(reply.code(), "flightdeck::workflows::slug", "{slug}");
        }
        Then::Stop
    });
    assert!(!log.exists());
}

#[cfg(unix)]
#[test]
fn a_slug_with_no_graph_gets_404_and_a_refusing_board_gets_502_with_boards_code() {
    serving(
        Setup::without_tool().board_env("FAKE_BOARD_OPEN", "refuse"),
        |running| {
            let token = running.token();

            let reply = get(running, "/api/workflows", &token);

            assert_eq!(reply.status, 502);
            assert_eq!(reply.code(), "flightdeck::board::failed");
            assert_eq!(reply.json()["fields"]["board_code"], "board::cli::usage");
            // A Board that answers with a failure still answers, so the
            // page shows its Workflows entry and the failure.
            assert_eq!(get(running, "/api/deck", &token).json()["board"], true);
            Then::Stop
        },
    );
    serving(Setup::without_tool(), |running| {
        let token = running.token();

        let reply = get(running, "/api/workflows/no-such-flow", &token);

        assert_eq!(reply.status, 404);
        assert_eq!(reply.code(), "flightdeck::workflows::not_found");
        Then::Stop
    });
}

#[test]
fn the_deck_says_board_without_starting_it_and_the_list_says_when_board_cannot_start() {
    serving(
        Setup::without_tool().board_program(std::path::PathBuf::from("/no/such/dir/board")),
        |running| {
            let token = running.token();

            // The deck starts no Board, so it says only that the server
            // reads a board; the page's list query finds that Board will
            // not start.
            assert_eq!(
                get(running, "/api/deck", &token).json(),
                json!({"tool": false, "board": true})
            );
            let reply = get(running, "/api/workflows", &token);
            assert_eq!(reply.status, 500);
            assert_eq!(reply.code(), "flightdeck::board::not_found");
            assert!(!reply.json().to_string().contains("/no/such"));
            Then::Stop
        },
    );
}

#[cfg(unix)]
#[test]
fn the_deck_answers_at_once_while_a_slow_workflows_query_holds_the_turn() {
    let directory = tempfile::tempdir().unwrap();
    let log = directory.path().join("runs");
    let setup = Setup::without_tool()
        .board_env("FAKE_BOARD_SLEEP", "5")
        .board_env("FAKE_BOARD_LOG", log.as_os_str());
    serving(setup, |running| {
        let token = running.token();
        std::thread::scope(|scope| {
            scope.spawn(|| get(running, "/api/workflows", &token));
            // Board has started and sleeps, so the list holds the turn.
            while !log.exists() {
                #[expect(
                    clippy::disallowed_methods,
                    reason = "the test waits for a child that it cannot observe otherwise"
                )]
                std::thread::sleep(Duration::from_millis(5));
            }
            let started = crumbkit_flightdeck::clock::instant();

            let deck = get(running, "/api/deck", &token);

            assert!(crumbkit_flightdeck::clock::elapsed(started) < Duration::from_secs(2));
            assert_eq!(deck.json(), json!({"tool": false, "board": true}));
            let runs = std::fs::read_to_string(&log).unwrap_or_default();
            assert_eq!(runs.lines().count(), 1, "{runs}");
            running.stop();
        });
        Then::Wait
    });
}

// The projects routes, `GET /api/projects`, `GET /api/projects/<name>` and
// `POST /api/projects/actions`, against the fake board in
// tests/fixtures/board/fake.

/// Returns the golden document `name` of tests/golden/projects/, which
/// tests/projects.rs keeps equal to what the commands print.
#[cfg(unix)]
fn projects_golden(name: &str) -> Value {
    let golden = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/golden/projects")
            .join(name),
    )
    .unwrap();
    serde_json::from_slice(&golden).unwrap()
}

#[cfg(unix)]
#[test]
fn the_projects_routes_send_the_documents_that_projects_list_and_show_print() {
    serving(Setup::without_tool(), |running| {
        let token = running.token();

        let list = get(running, "/api/projects", &token);
        let show = get(running, "/api/projects/board", &token);
        let nested = get(running, "/api/projects/weekly-list?board=%2Fteam", &token);

        assert_eq!((list.status, show.status, nested.status), (200, 200, 200));
        assert_eq!(list.json(), projects_golden("list.json"));
        assert_eq!(show.json(), projects_golden("show-board.json"));
        assert_eq!(
            nested.json()["data"]["project"]["path"],
            "/team/projects/weekly-list.md"
        );
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn the_api_refuses_a_project_name_that_is_not_a_slug_before_board_runs() {
    let directory = tempfile::tempdir().unwrap();
    let log = directory.path().join("runs");
    let setup = Setup::without_tool().board_env("FAKE_BOARD_LOG", log.as_os_str());
    serving(setup, |running| {
        let token = running.token();

        for path in [
            "/api/projects/Board",
            "/api/projects/-rf",
            "/api/projects/a%2Fb",
            "/api/projects/..",
            "/api/projects/board?board=team",
            "/api/projects/board?board=%2F..%2Fx",
            "/api/projects/board?board=%2Fte%41m",
        ] {
            let reply = get(running, path, &token);

            assert_eq!(reply.status, 422, "{path}");
            assert_eq!(reply.code(), "flightdeck::projects::name", "{path}");
        }
        Then::Stop
    });
    assert!(!log.exists());
}

#[cfg(unix)]
#[test]
fn a_project_with_no_record_gets_404_and_a_board_without_the_plugin_gets_502() {
    serving(
        Setup::without_tool().board_env("FAKE_BOARD_PROJECTS", "missing"),
        |running| {
            let token = running.token();

            let reply = get(running, "/api/projects", &token);

            assert_eq!(reply.status, 502);
            assert_eq!(reply.code(), "flightdeck::projects::no_plugin");
            Then::Stop
        },
    );
    serving(Setup::without_tool(), |running| {
        let token = running.token();

        let reply = get(running, "/api/projects/no-such-project", &token);

        assert_eq!(reply.status, 404);
        assert_eq!(reply.code(), "flightdeck::projects::not_found");
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn an_answer_button_runs_plans_answer_alone_even_when_its_option_approves_a_plan() {
    let directory = tempfile::tempdir().unwrap();
    let log = directory.path().join("runs");
    let setup = Setup::without_tool().board_env("FAKE_BOARD_LOG", log.as_os_str());
    serving(setup, |running| {
        let token = running.token();

        let reply = act(
            running,
            &token,
            &json!({"action": "answer", "question": "/projects/board/questions/typed-refs-plan", "option": "a"}),
        );

        assert_eq!(reply.status, 200, "{}", reply.json());
        let document = reply.json();
        assert_eq!(document["steps"].as_array().unwrap().len(), 1);
        assert_eq!(document["steps"][0]["ok"], true);
        Then::Stop
    });
    assert_eq!(
        std::fs::read_to_string(&log).unwrap(),
        "--personal plans answer --path /projects/board/questions/typed-refs-plan --option a --json --no-input\n"
    );
}

/// Each button body of an earlier flightdeck's page whose command Board no
/// longer has, or whose button the pages no longer draw.
#[cfg(unix)]
fn removed_actions() -> Vec<Value> {
    vec![
        json!({"action": "merge", "change": "/changes/changes-open-within-budget"}),
        json!({"action": "start_change", "mount": "/repos/board", "task": "/tasks/board-010-plan.md", "title": "Plan the release"}),
        json!({"action": "next", "change": "/changes/changes-open-within-budget"}),
        json!({"action": "mount", "repository": "/repositories/crumbkit/homebrew-tap"}),
        json!({"action": "open_checkout", "checkout": "/srv/checkouts/board"}),
        json!({"action": "answer", "question": "/projects/board/questions/typed-refs-plan", "option": "a", "approves": "/changes/a-task-names-its-records-in-a-typed-refs-list"}),
    ]
}

#[cfg(unix)]
#[test]
fn a_button_that_an_earlier_page_drew_is_refused_with_422_and_starts_no_board() {
    let directory = tempfile::tempdir().unwrap();
    let log = directory.path().join("runs");
    let setup = Setup::without_tool().board_env("FAKE_BOARD_LOG", log.as_os_str());
    serving(setup, |running| {
        let token = running.token();

        for body in removed_actions() {
            for reply in [act(running, &token, &body), preview(running, &token, &body)] {
                assert_eq!(reply.status, 422, "{body}: {}", reply.json());
                assert_eq!(reply.code(), "flightdeck::projects::action", "{body}");
            }
        }
        assert!(!log.exists(), "a removed action started Board");
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn a_button_body_that_is_no_action_gets_422_and_starts_no_board() {
    let directory = tempfile::tempdir().unwrap();
    let log = directory.path().join("runs");
    let setup = Setup::without_tool().board_env("FAKE_BOARD_LOG", log.as_os_str());
    serving(setup, |running| {
        let token = running.token();

        for body in [
            r#"{"action":"put","path":"/x"}"#,
            r#"{"action":"claim","task":"/tasks/x.md","extra":1}"#,
            r#"{"action":"claim","task":"tasks/x.md"}"#,
            "not json",
        ] {
            let reply = Call::post(running.port, "/api/projects/actions", body)
                .bearer(&token)
                .send(running.port);

            assert_eq!(reply.status, 422, "{body}");
            assert_eq!(reply.code(), "flightdeck::projects::action", "{body}");
        }
        Then::Stop
    });
    assert!(!log.exists());
}

/// Sends `body` to `POST /api/projects/actions` with `token`.
#[cfg(unix)]
fn act(running: &Running<'_>, token: &str, body: &Value) -> Reply {
    Call::post(running.port, "/api/projects/actions", &body.to_string())
        .bearer(token)
        .send(running.port)
}

/// Each button body that writes to the board, by the action it names.
#[cfg(unix)]
fn write_actions() -> Vec<(&'static str, Value)> {
    vec![
        (
            "remove_task",
            json!({"action": "remove_task", "project": "/projects/board.md", "task": "/repos/notes-shared/tasks/tidy-the-plugin-index.md"}),
        ),
        (
            "answer",
            json!({"action": "answer", "question": "/projects/board/questions/ios-in-010", "option": "a"}),
        ),
        (
            "claim",
            json!({"action": "claim", "task": "/tasks/board-010-plan.md"}),
        ),
    ]
}

/// The Remove from project button, which runs only with a confirmation id,
/// for the task `task`.
#[cfg(unix)]
fn remove_task(task: &str) -> Value {
    json!({"action": "remove_task", "project": "/projects/board.md", "task": task})
}

/// The task that the board project lists and no mount reaches.
#[cfg(unix)]
const GONE: &str = "/repos/notes-shared/tasks/tidy-the-plugin-index.md";

/// Sends `body` to `POST /api/projects/previews` with `token`.
#[cfg(unix)]
fn preview(running: &Running<'_>, token: &str, body: &Value) -> Reply {
    Call::post(running.port, "/api/projects/previews", &body.to_string())
        .bearer(token)
        .send(running.port)
}

/// Previews `body` and returns the confirmation id that the preview issued.
#[cfg(unix)]
fn issued(running: &Running<'_>, token: &str, body: &Value) -> String {
    let reply = preview(running, token, body);
    assert_eq!(reply.status, 200, "{}", reply.json());
    reply.json()["confirmation"].as_str().unwrap().to_owned()
}

/// Returns `body` with `confirmation` set to `id`.
#[cfg(unix)]
fn confirmed(body: &Value, id: &str) -> Value {
    let mut body = body.clone();
    body["confirmation"] = json!(id);
    body
}

#[cfg(unix)]
#[test]
fn a_remove_without_a_confirmation_id_is_refused_and_starts_no_board() {
    let directory = tempfile::tempdir().unwrap();
    let log = directory.path().join("runs");
    let setup = Setup::without_tool().board_env("FAKE_BOARD_LOG", log.as_os_str());
    serving(setup, |running| {
        let token = running.token();

        let reply = act(running, &token, &remove_task(GONE));

        assert_eq!(reply.status, 422, "{}", reply.json());
        assert_eq!(reply.code(), "flightdeck::projects::needs_confirmation");
        assert_eq!(reply.json()["fields"]["action"], "remove_task");
        Then::Stop
    });
    assert!(!log.exists());
}

#[cfg(unix)]
#[test]
fn a_remove_runs_once_with_the_id_that_its_preview_issued() {
    let directory = tempfile::tempdir().unwrap();
    let log = directory.path().join("runs");
    let setup = Setup::without_tool().board_env("FAKE_BOARD_LOG", log.as_os_str());
    let body = remove_task(GONE);
    serving(setup, |running| {
        let token = running.token();

        let previewed = preview(running, &token, &body);
        assert_eq!(previewed.status, 200, "{}", previewed.json());
        let document = previewed.json();
        let argv: Vec<&str> = document["argv"]
            .as_array()
            .unwrap()
            .iter()
            .map(|word| word.as_str().unwrap())
            .collect();
        assert_eq!(
            argv.join(" "),
            format!(
                "board projects edit --path /projects/board.md --tasks <every root task but {GONE}>"
            )
        );
        assert!(!log.exists(), "the preview started Board");
        let id = document["confirmation"].as_str().unwrap();
        assert_eq!(id.len(), 32, "{id}");

        let ran = act(running, &token, &confirmed(&body, id));
        assert_eq!(ran.status, 200, "{}", ran.json());
        assert!(ran.json()["steps"][0]["ok"].as_bool().unwrap());

        let again = act(running, &token, &confirmed(&body, id));
        assert_eq!(again.status, 422, "{}", again.json());
        assert_eq!(again.code(), "flightdeck::projects::confirmation");
        assert_eq!(again.json()["fields"]["reason"], "unknown");
        Then::Stop
    });
    let runs = std::fs::read_to_string(&log).unwrap();
    assert_eq!(runs.lines().count(), 2, "{runs}");
}

#[cfg(unix)]
#[test]
fn a_confirmation_id_issued_for_another_argv_is_refused_and_starts_no_board() {
    let directory = tempfile::tempdir().unwrap();
    let log = directory.path().join("runs");
    let setup = Setup::without_tool().board_env("FAKE_BOARD_LOG", log.as_os_str());
    let other = remove_task("/tasks/autosync.md");
    serving(setup, |running| {
        let token = running.token();

        let id = issued(running, &token, &remove_task(GONE));
        let reply = act(running, &token, &confirmed(&other, &id));
        assert_eq!(reply.status, 422, "{}", reply.json());
        assert_eq!(reply.code(), "flightdeck::projects::confirmation");
        assert_eq!(reply.json()["fields"]["reason"], "mismatch");
        // The same task in another project: the id binds the project too.
        let mut elsewhere = remove_task(GONE);
        elsewhere["project"] = json!("/projects/other.md");
        let id = issued(running, &token, &remove_task(GONE));
        let reply = act(running, &token, &confirmed(&elsewhere, &id));
        assert_eq!(reply.status, 422, "{}", reply.json());
        assert_eq!(reply.json()["fields"]["reason"], "mismatch");
        let not_an_id = act(running, &token, &confirmed(&other, "not-an-id"));
        assert_eq!(not_an_id.status, 422, "{}", not_an_id.json());
        assert_eq!(not_an_id.json()["fields"]["reason"], "unknown");
        assert!(!log.exists(), "a mismatched id started Board");

        // The admitted twin: the id that the same argv's preview issued.
        let id = issued(running, &token, &other);
        let reply = act(running, &token, &confirmed(&other, &id));
        assert_eq!(reply.status, 200, "{}", reply.json());
        Then::Stop
    });
    let runs = std::fs::read_to_string(&log).unwrap();
    assert!(
        runs.lines()
            .any(|run| run.contains("projects edit") && !run.contains("/tasks/autosync.md")),
        "{runs}"
    );
}

#[cfg(unix)]
#[test]
fn a_projects_preview_takes_only_remove_and_issues_no_id_on_a_read_only_page() {
    let directory = tempfile::tempdir().unwrap();
    let log = directory.path().join("runs");
    let setup = Setup::without_tool().board_env("FAKE_BOARD_LOG", log.as_os_str());
    serving(setup, |running| {
        let token = running.token();

        for body in [
            json!({"action": "claim", "task": "/tasks/board-010-plan.md"}),
            remove_task("tasks/x.md"),
        ] {
            let reply = preview(running, &token, &body);

            assert_eq!(reply.status, 422, "{body}: {}", reply.json());
            assert_eq!(reply.code(), "flightdeck::projects::action", "{body}");
        }
        Then::Stop
    });
    assert!(!log.exists());

    let setup = Setup::without_tool()
        .read_only()
        .board_env("FAKE_BOARD_LOG", log.as_os_str());
    serving(setup, |running| {
        let token = running.token();

        let reply = preview(running, &token, &remove_task(GONE));

        assert_eq!(reply.status, 403, "{}", reply.json());
        assert_eq!(reply.code(), "flightdeck::projects::read_only");
        Then::Stop
    });
    assert!(!log.exists());
}

#[cfg(unix)]
#[test]
fn a_read_only_server_refuses_each_board_write_with_403_and_starts_no_board() {
    for (name, body) in write_actions() {
        let directory = tempfile::tempdir().unwrap();
        let log = directory.path().join("runs");
        let setup = Setup::without_tool()
            .read_only()
            .board_env("FAKE_BOARD_LOG", log.as_os_str());
        serving(setup, |running| {
            let token = running.token();

            let reply = act(running, &token, &body);

            assert_eq!(reply.status, 403, "{name}: {}", reply.json());
            assert_eq!(reply.code(), "flightdeck::projects::read_only", "{name}");
            Then::Stop
        });
        assert!(!log.exists(), "{name} started Board");
    }
}

#[cfg(unix)]
#[test]
fn a_full_server_runs_each_board_write_that_a_read_only_one_refuses() {
    for (name, body) in write_actions() {
        let directory = tempfile::tempdir().unwrap();
        let log = directory.path().join("runs");
        let setup = Setup::without_tool().board_env("FAKE_BOARD_LOG", log.as_os_str());
        serving(setup, |running| {
            let token = running.token();
            let body = if name == "remove_task" {
                confirmed(&body, &issued(running, &token, &body))
            } else {
                body.clone()
            };

            let reply = act(running, &token, &body);

            assert_eq!(reply.status, 200, "{name}: {}", reply.json());
            assert!(reply.json()["steps"][0]["ok"].as_bool().unwrap(), "{name}");
            Then::Stop
        });
        let runs = std::fs::read_to_string(&log).unwrap();
        let reads = usize::from(name == "remove_task");
        assert_eq!(runs.lines().count(), 1 + reads, "{name}: {runs}");
    }
}

#[cfg(unix)]
#[test]
fn the_fake_board_moves_its_times_to_now_when_asked() {
    let setup = Setup::without_tool().board_env("FAKE_BOARD_NOW", "1");
    serving(setup, |running| {
        let token = running.token();

        let show = get(running, "/api/projects/board", &token);

        let last = show.json()["data"]["last_activity"]
            .as_str()
            .unwrap()
            .to_owned();
        let at: jiff::Timestamp = last.parse().unwrap();
        let age = jiff::Timestamp::try_from(crumbkit_flightdeck::clock::wall())
            .unwrap()
            .as_second()
            - at.as_second();
        // The board project's last activity is 12 minutes before the
        // artboards' moment.
        assert!((11 * 60..=13 * 60).contains(&age), "{last} is {age} s old");
        Then::Stop
    });
}

// The fake board keeps its marker under a path a Windows shell may not
// write, as the other tests that hand it a scratch path do.
#[cfg(unix)]
#[test]
fn the_fake_board_answers_the_first_poll_of_a_project_and_then_fails_its_questions_when_asked() {
    let state = tempfile::tempdir().unwrap();
    let setup = Setup::without_tool().board_env("FAKE_BOARD_STATE", state.path().as_os_str());
    serving(setup, |running| {
        let token = running.token();

        let first = get(running, "/api/projects/flightdeck", &token);
        let second = get(running, "/api/projects/flightdeck", &token);

        assert_eq!(
            first.json()["data"]["questions"].as_array().map(Vec::len),
            Some(2)
        );
        assert_eq!(
            second.json()["data"]["questions"]["unavailable"],
            "plans::open::timeout"
        );
        Then::Stop
    });
}

// The journeys routes, `GET /api/journeys`, `/api/journeys/record`,
// `/api/journeys/run` and `/api/journeys/shot`, against the fake board in
// tests/fixtures/board/fake and the run folders in tests/fixtures/data.

#[cfg(unix)]
#[test]
fn the_journeys_route_sends_the_plugins_tree_of_each_app_and_names_the_tools_gaps() {
    serving(Setup::shelf(), |running| {
        let token = running.token();

        let reply = get(running, "/api/journeys", &token);

        assert_eq!(reply.status, 200);
        // ui/tests/fixtures/journeys.json is the reply the page's tests
        // read, which tests/fixtures/board/fake/journeys.py writes.
        let fixture: Value = serde_json::from_slice(
            &std::fs::read(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("ui/tests/fixtures/journeys.json"),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(reply.json(), fixture);
        assert_eq!(fixture["apps"][1]["gaps"], json!(["shelf books summarize"]));
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn the_journey_record_route_reads_only_a_journey_or_steps_record() {
    let directory = tempfile::tempdir().unwrap();
    let log = directory.path().join("runs");
    let setup = Setup::without_tool().board_env("FAKE_BOARD_LOG", log.as_os_str());
    serving(setup, |running| {
        let token = running.token();

        let found = get(
            running,
            "/api/journeys/record?path=%2Fjourneys%2Fshelf%2Fsteps%2Ffind-a-book.md",
            &token,
        );
        let gone = get(
            running,
            "/api/journeys/record?path=%2Fjourneys%2Fshelf%2Fgone.md",
            &token,
        );

        assert_eq!(found.status, 200);
        assert_eq!(found.json()["path"], "/journeys/shelf/steps/find-a-book.md");
        assert_eq!(gone.status, 404);
        assert_eq!(gone.code(), "flightdeck::journeys::not_found");
        let runs = std::fs::read_to_string(&log).unwrap();
        for path in [
            "/api/journeys/record?path=%2Ftasks%2Fx.md",
            "/api/journeys/record?path=-rf",
            "/api/journeys/record",
        ] {
            let reply = get(running, path, &token);

            assert_eq!(reply.status, 422, "{path}");
            assert_eq!(reply.code(), "flightdeck::journeys::path", "{path}");
        }
        assert_eq!(std::fs::read_to_string(&log).unwrap(), runs);
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn a_board_without_the_journeys_plugin_gets_502_with_flightdecks_code() {
    serving(
        Setup::without_tool().board_env("FAKE_BOARD_JOURNEYS", "missing"),
        |running| {
            let token = running.token();

            let reply = get(running, "/api/journeys", &token);

            assert_eq!(reply.status, 502);
            assert_eq!(reply.code(), "flightdeck::journeys::no_plugin");
            Then::Stop
        },
    );
}

#[cfg(unix)]
#[test]
fn the_journey_run_route_sends_each_step_with_its_output_and_where_its_pictures_come_from() {
    serving(Setup::without_tool(), |running| {
        let token = running.token();

        let reply = get(
            running,
            "/api/journeys/run?evidence=%2Fsuites%2Fjourneys-reading%2Fevidence%2F20261221T2200Z-0b9c%2Fopen-todays-reading%2Fsteps",
            &token,
        );

        assert_eq!(reply.status, 200);
        let run = reply.json();
        assert_eq!(run["schema"], "flightdeck/journey-run/v1");
        assert_eq!(
            run["steps"][0]["shots"][0],
            json!({"file": "today.png", "from": "this-mac", "why": null})
        );
        assert!(run["folder"].as_str().unwrap().ends_with(
            "tests/fixtures/data/journeys/home/reading/open-todays-reading/20261221T220112Z"
        ));
        Then::Stop
    });
}

#[cfg(unix)]
#[test]
fn the_journey_shot_route_sends_a_png_with_nosniff_refuses_a_bad_name_before_board_runs_and_says_when_no_picture_exists()
 {
    let directory = tempfile::tempdir().unwrap();
    let log = directory.path().join("runs");
    let setup = Setup::without_tool().board_env("FAKE_BOARD_LOG", log.as_os_str());
    serving(setup, |running| {
        let token = running.token();
        let evidence = "evidence=%2Fsuites%2Fjourneys-reading%2Fevidence%2F20261221T2200Z-0b9c%2Fopen-todays-reading%2Fsteps";

        for file in ["..%2Fsteps.json", "%2Fetc%2Fpasswd.png", "steps.json"] {
            let reply = get(
                running,
                &format!("/api/journeys/shot?{evidence}&file={file}"),
                &token,
            );

            assert_eq!(reply.status, 422, "{file}");
            assert_eq!(reply.code(), "flightdeck::journeys::shot_name", "{file}");
        }
        let outside = "evidence=%2Fsuites%2Fjourneys-x%2Fevidence%2F..%2F..%2Fa.png";
        let reply = get(
            running,
            &format!("/api/journeys/shot?{outside}&file=entry.png"),
            &token,
        );

        assert_eq!(reply.status, 422);
        assert_eq!(reply.code(), "flightdeck::journeys::evidence_path");
        assert!(!log.exists(), "Board ran for a refused name");
        let reply = get(
            running,
            &format!("/api/journeys/shot?{evidence}&file=nowhere.png"),
            &token,
        );

        assert_eq!(reply.status, 404);
        assert_eq!(reply.code(), "flightdeck::journeys::shot_not_found");
        let reply = get(
            running,
            &format!("/api/journeys/shot?{evidence}&file=entry.png"),
            &token,
        );

        assert_eq!(reply.status, 200);
        let header = |name: &str| {
            reply
                .headers
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case(name))
                .map(|(_, value)| value.as_str())
        };
        assert_eq!(header("Content-Type"), Some("image/png"));
        assert_eq!(header("X-Content-Type-Options"), Some("nosniff"));
        assert_eq!(&reply.body[..8], b"\x89PNG\r\n\x1a\n");
        Then::Stop
    });
}
