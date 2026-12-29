//! `flightdeck workflows list` and `flightdeck workflows show` against the
//! fake board in `tests/fixtures/board/fake`. The text and JSON each prints
//! are held in golden files under `tests/golden/workflows/`, which
//! `SNAPSHOTS=overwrite cargo test` rewrites, and the page's routes send the
//! same JSON.

#![cfg(test)]
#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

/// Returns the path of the fake board.
fn fake_board() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/board/fake/board")
}

/// Runs flightdeck with `args`, `FLIGHTDECK_BOARD_PROGRAM` naming `board`
/// and the variables `vars`, and returns what it printed.
fn flightdeck_with(board: &Path, args: &[&str], vars: &[(&str, &str)]) -> Output {
    let state = tempfile::tempdir().unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_flightdeck"));
    command
        .args(args)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("XDG_STATE_HOME", state.path())
        .env("FLIGHTDECK_BOARD_PROGRAM", board)
        .stdin(Stdio::null());
    for (name, value) in vars {
        command.env(name, value);
    }
    command.output().unwrap()
}

/// Runs flightdeck with `args` against the fake board.
fn flightdeck(args: &[&str]) -> Output {
    flightdeck_with(&fake_board(), args, &[])
}

/// Compares `actual` with the golden file `name`, or rewrites the file when
/// `SNAPSHOTS=overwrite` is set.
fn golden(name: &str, actual: &[u8]) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden/workflows")
        .join(name);
    if std::env::var_os("SNAPSHOTS").is_some_and(|value| value == "overwrite") {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let expected = std::fs::read(&path).unwrap_or_default();
    assert_eq!(
        String::from_utf8_lossy(actual),
        String::from_utf8_lossy(&expected),
        "{} differs; run SNAPSHOTS=overwrite cargo test to rewrite it",
        path.display()
    );
}

/// Fails the test with standard error when the exit code is not `expected`.
fn assert_exit(output: &Output, expected: i32) {
    assert_eq!(
        output.status.code(),
        Some(expected),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn workflows_list_prints_each_graph_with_its_node_count_and_status() {
    let output = flightdeck(&["workflows", "list"]);

    assert_exit(&output, 0);
    golden("list.txt", &output.stdout);
}

#[test]
fn workflows_list_json_full_prints_the_document_the_rail_reads() {
    let output = flightdeck(&["workflows", "list", "--json", "--full"]);

    assert_exit(&output, 0);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(document["schema"], "flightdeck/workflows-list/v1");
    assert_eq!(document["summary"]["graphs"], 5);
    golden("list.json", &output.stdout);
}

#[test]
fn workflows_show_json_prints_the_document_the_page_draws() {
    let output = flightdeck(&["workflows", "show", "development-flow", "--json"]);
    let tangled = flightdeck(&["workflows", "show", "tangled", "--json"]);

    assert_exit(&output, 0);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(document["schema"], "flightdeck/workflows-show/v1");
    assert_eq!(document["data"]["graph"]["title"], "Development flow");
    golden("show-development-flow.json", &output.stdout);
    assert_exit(&tangled, 0);
    golden("show-tangled.json", &tangled.stdout);
}

#[test]
fn workflows_show_prints_the_graph_and_its_live_records_as_text() {
    let output = flightdeck(&["workflows", "show", "development-flow"]);
    let tangled = flightdeck(&["workflows", "show", "tangled"]);

    assert_exit(&output, 0);
    golden("show-development-flow.txt", &output.stdout);
    golden("show-tangled.txt", &tangled.stdout);
}

#[test]
fn workflows_show_of_an_unknown_slug_fails_with_not_found_and_names_the_list() {
    let output = flightdeck(&["workflows", "show", "no-such-flow", "--json"]);

    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(failure["code"], "flightdeck::workflows::not_found");
    assert_eq!(failure["recovery"]["call"], "flightdeck workflows list");
}

#[test]
fn workflows_show_refuses_a_slug_that_is_not_lowercase_words_before_board_runs() {
    let directory = tempfile::tempdir().unwrap();
    let log = directory.path().join("runs");

    let output = flightdeck_with(
        &fake_board(),
        &["workflows", "show", "Development"],
        &[("FAKE_BOARD_LOG", log.to_str().unwrap())],
    );

    assert_exit(&output, 2);
    assert!(!log.exists());
}

#[test]
fn a_missing_board_fails_with_not_found_and_a_hint_that_names_the_variable() {
    let output = flightdeck_with(
        Path::new("/no/such/board"),
        &["workflows", "list", "--json"],
        &[],
    );

    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(failure["code"], "flightdeck::board::not_found");
    assert!(
        failure["recovery"]["text"]
            .as_str()
            .unwrap()
            .contains("FLIGHTDECK_BOARD_PROGRAM"),
        "{failure}"
    );
}

#[test]
fn flightdeck_board_names_the_board_that_board_reads() {
    let directory = tempfile::tempdir().unwrap();
    let log = directory.path().join("runs");

    let output = flightdeck_with(
        &fake_board(),
        &["workflows", "list"],
        &[
            ("FAKE_BOARD_LOG", log.to_str().unwrap()),
            ("FLIGHTDECK_BOARD", "/boards/home"),
        ],
    );

    assert_exit(&output, 0);
    let runs = std::fs::read_to_string(&log).unwrap();
    assert!(runs.starts_with("-C /boards/home query "), "{runs}");
}

/// Returns the schema of a graph record that the plugin installs in a board.
fn record_schema() -> Value {
    checked_in("plugin/types/flightdeck/workflow-graph/v1.schema.json")
}

/// Returns the JSON file at `path` under the repository's root.
fn checked_in(path: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

/// Returns every place where `document` breaks `schema`, formats included.
fn breaks(schema: &Value, document: &Value) -> Vec<String> {
    jsonschema::options()
        .should_validate_formats(true)
        .with_format("board-ref", |text: &str| text.starts_with('/'))
        .build(schema)
        .unwrap()
        .iter_errors(document)
        .map(|error| format!("{} at {}", error.masked(), error.instance_path()))
        .collect()
}

/// Returns `most` + 1 copies of `item`, one more than a list may hold.
fn past(most: usize, item: &Value) -> Value {
    Value::Array(vec![item.clone(); most + 1])
}

#[test]
fn a_graph_that_breaks_one_of_the_records_rules_still_matches_the_published_schema() {
    let graph = checked_in("tests/fixtures/board/graphs/small-flow.json");
    let edge = json!({ "from": "a", "to": "b", "kind": "next" });
    let binding = json!({ "target": "a", "type": "a/b/v1", "under": "/a", "match": [] });
    let condition = json!({ "field": "/phase", "op": "equals", "value": "plan" });
    let mut crowded = binding.clone();
    crowded["match"] = past(8, &condition);
    let cases = [
        ("lanes", past(8, &graph["lanes"][0])),
        ("lanes", json!([])),
        (
            "groups",
            past(40, &json!({ "id": "a", "label": "A", "kind": "phase" })),
        ),
        ("nodes", past(200, &graph["nodes"][0])),
        ("edges", past(400, &edge)),
        ("bindings", past(40, &binding)),
        ("bindings", json!([crowded])),
        ("sources", past(20, &graph["subject"])),
        ("title", json!("Two\nlines")),
        ("title", json!("a".repeat(121))),
        ("made", json!("yesterday")),
        ("by", json!({})),
        ("subject", json!({ "ref": "flows/a", "commit": "main" })),
        (
            "nodes",
            json!([{
                "id": "Not A Slug", "lane": "", "label": "", "kind": "step",
                "cite": { "at": "lines", "source": 0, "lines": { "from": 0, "to": 0 } },
            }]),
        ),
    ];
    let published = checked_in("tests/golden/schemas/flightdeck-workflows-show-v1.json");
    let directory = tempfile::tempdir().unwrap();
    let report = directory.path().join("graphs.json");

    assert_eq!(breaks(&record_schema(), &graph), [""; 0]);
    for (field, value) in cases {
        let mut broken = graph.clone();
        broken[field] = value;
        assert_ne!(
            breaks(&record_schema(), &broken),
            [""; 0],
            "the record's schema admits this {field}: {}",
            broken[field]
        );
        let row = json!([
            "/workflow-graphs/broken",
            "flightdeck/workflow-graph/v1",
            "ok",
            null,
            broken.to_string(),
        ]);
        let answer = json!({
            "schema": "board/query-report/v2",
            "data": [row],
            "truncated": false,
            "summary": { "columns": ["logical", "type", "status", "code", "body"] },
        });
        std::fs::write(&report, answer.to_string()).unwrap();

        let output = flightdeck_with(
            &fake_board(),
            &["workflows", "show", "broken", "--json"],
            &[("FAKE_BOARD_GRAPHS", report.to_str().unwrap())],
        );

        assert_exit(&output, 0);
        let document: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(document["data"]["graph"][field], broken[field]);
        assert_eq!(breaks(&published, &document), [""; 0], "{field}");
    }
}

#[test]
fn workflows_list_text_prints_one_screen_with_the_problem_row_first_and_json_keeps_every_row() {
    // 24 copies of small-flow and, last by path, a degraded record.
    let graphs: Value = serde_json::from_slice(
        &std::fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/board/fake/graphs.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let mut rows: Vec<Value> = (1..=24)
        .map(|number| {
            let mut row = graphs["data"][2].clone();
            row[0] = Value::from(format!("/workflow-graphs/flow-{number:02}"));
            row
        })
        .collect();
    let mut broken = graphs["data"][0].clone();
    broken[0] = Value::from("/workflow-graphs/zz-broken");
    rows.push(broken);
    let directory = tempfile::tempdir().unwrap();
    let report = directory.path().join("graphs.json");
    let mut answer = graphs.clone();
    answer["data"] = Value::from(rows);
    std::fs::write(&report, answer.to_string()).unwrap();
    let vars = [("FAKE_BOARD_GRAPHS", report.to_str().unwrap())];
    let run = |args: &[&str]| flightdeck_with(&fake_board(), args, &vars);

    let text = run(&["workflows", "list"]);
    let json = run(&["workflows", "list", "--json"]);
    let all = run(&["workflows", "list", "--all"]);
    let limited = run(&["workflows", "list", "--limit", "2"]);

    assert_exit(&text, 0);
    let stdout = String::from_utf8_lossy(&text.stdout);
    let slugs: Vec<&str> = stdout
        .lines()
        .skip(2)
        .map(|line| line.split(' ').next().unwrap())
        .collect();
    assert_eq!(slugs.len(), 18, "{stdout}");
    assert_eq!(slugs[..2], ["zz-broken", "flow-01"], "{stdout}");
    assert_eq!(slugs[17], "flow-17", "{stdout}");
    assert!(
        String::from_utf8_lossy(&text.stderr)
            .starts_with("18 of 25 graphs; `flightdeck workflows list --all` prints every one"),
        "{}",
        String::from_utf8_lossy(&text.stderr)
    );
    assert_exit(&json, 0);
    let document: Value = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(document["data"].as_array().unwrap().len(), 25);
    assert_eq!(document["data"][24]["slug"], "zz-broken");
    assert_eq!(document["total"], 25);
    assert_eq!(document["truncated"], false);
    assert_exit(&all, 0);
    assert_eq!(String::from_utf8_lossy(&all.stdout).lines().count(), 27);
    assert_exit(&limited, 0);
    let limited = String::from_utf8_lossy(&limited.stdout);
    assert_eq!(
        limited.lines().nth(2).unwrap().split(' ').next(),
        Some("flow-01"),
        "{limited}"
    );
}
