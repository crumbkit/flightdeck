//! `flightdeck workspaces list` and `flightdeck workspaces show` against the
//! fake mxv in `tests/fixtures/mxv`. The text and JSON each prints are held
//! in golden files under `tests/golden/workspaces/`, which
//! `SNAPSHOTS=overwrite cargo test` rewrites.

#![cfg(test)]
#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::Value;

/// Returns the path of the fake mxv.
fn fake_mxv() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mxv/mxv")
}

/// Runs flightdeck with `args`, `FLIGHTDECK_MXV` naming `mxv` and the
/// variables `vars`, and returns what it printed.
fn flightdeck_with(mxv: &Path, args: &[&str], vars: &[(&str, &str)]) -> Output {
    let state = tempfile::tempdir().unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_flightdeck"));
    command
        .args(args)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("XDG_STATE_HOME", state.path())
        .env("FLIGHTDECK_MXV", mxv)
        .stdin(Stdio::null());
    for (name, value) in vars {
        command.env(name, value);
    }
    command.output().unwrap()
}

/// Runs flightdeck with `args` against the fake mxv.
fn flightdeck(args: &[&str]) -> Output {
    flightdeck_with(&fake_mxv(), args, &[])
}

/// Compares `actual` with the golden file `name`, or rewrites the file when
/// `SNAPSHOTS=overwrite` is set.
fn golden(name: &str, actual: &[u8]) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden/workspaces")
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

/// Returns the exit code and fails the test with standard error when it
/// is not `expected`.
fn assert_exit(output: &Output, expected: i32) {
    assert_eq!(
        output.status.code(),
        Some(expected),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn workspaces_list_prints_a_table_of_every_workspace() {
    let output = flightdeck(&["workspaces", "list"]);

    assert_exit(&output, 0);
    golden("list.txt", &output.stdout);
}

#[test]
fn workspaces_list_json_full_prints_the_workspaces_pages_document() {
    let output = flightdeck(&["workspaces", "list", "--json", "--full"]);

    assert_exit(&output, 0);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(document["schema"], "flightdeck/workspaces-list/v1");
    assert_eq!(document["summary"]["running"], 1);
    golden("list.json", &output.stdout);
}

#[test]
fn workspaces_show_json_prints_the_one_workspace_pages_document() {
    let output = flightdeck(&["workspaces", "show", "reading-list", "--json"]);

    assert_exit(&output, 0);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(document["schema"], "flightdeck/workspaces-show/v1");
    assert_eq!(document["data"]["name"], "reading-list");
    golden("show.json", &output.stdout);
}

#[test]
fn workspaces_show_prints_the_checkouts_and_units_as_text() {
    let output = flightdeck(&["workspaces", "show", "reading-list"]);

    assert_exit(&output, 0);
    golden("show.txt", &output.stdout);
}

#[test]
fn workspaces_show_of_an_unknown_name_fails_with_not_found_and_names_the_list() {
    let output = flightdeck(&["workspaces", "show", "no-such-workspace", "--json"]);

    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(failure["code"], "flightdeck::workspaces::not_found");
    assert_eq!(failure["recovery"]["call"], "flightdeck workspaces list");
}

#[test]
fn workspaces_show_refuses_a_name_that_starts_with_a_dash_before_mxv_runs() {
    let directory = tempfile::tempdir().unwrap();
    let log = directory.path().join("runs");

    let output = flightdeck_with(
        &fake_mxv(),
        &["workspaces", "show", "--", "-rf"],
        &[("FAKE_MXV_LOG", log.to_str().unwrap())],
    );

    assert_exit(&output, 2);
    assert!(!log.exists());
}

#[test]
fn a_missing_mxv_fails_with_a_hint_that_names_the_variable() {
    let output = flightdeck_with(
        Path::new("/no/such/mxv"),
        &["workspaces", "list", "--json"],
        &[],
    );

    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(failure["code"], "flightdeck::workspaces::mxv_missing");
    assert!(
        failure["recovery"]["text"]
            .as_str()
            .unwrap()
            .contains("FLIGHTDECK_MXV"),
        "{failure}"
    );
}

#[test]
fn a_failed_mxv_list_fails_with_mxvs_own_code() {
    let output = flightdeck_with(
        &fake_mxv(),
        &["workspaces", "list", "--json"],
        &[("FAKE_MXV_LIST", "fail")],
    );

    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(failure["code"], "flightdeck::workspaces::mxv_failed");
    assert_eq!(failure["fields"]["mxv_code"], "mxv::store::unreadable");
}

#[test]
fn an_mxv_without_proxy_status_still_lists_and_says_why_routes_are_missing() {
    let output = flightdeck_with(
        &fake_mxv(),
        &["workspaces", "list", "--json", "--full"],
        &[("FAKE_MXV_PROXY", "refuse")],
    );

    assert_exit(&output, 0);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(document["summary"]["routes"]["state"], "unavailable");
}

/// Returns the copy of mxv's schema that the fixture `file` of the fake mxv
/// must match, or None for a file that is not one of mxv's documents.
fn mxv_schema_of(file: &str) -> Option<&'static str> {
    match file {
        "list.json" => Some("mxv-list-v1.json"),
        "proxy-status.json" => Some("mxv-proxy-status-v1.json"),
        _ if file.starts_with("status-") && file.ends_with(".json") => Some("mxv-status-v1.json"),
        _ => None,
    }
}

#[test]
fn every_document_of_the_fake_mxv_matches_its_copy_of_mxvs_schema() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mxv");
    let schemas = fixtures.join("schemas");
    let commit = std::fs::read_to_string(schemas.join("multiverse-commit")).unwrap();
    let refresh = format!(
        "the schemas in tests/fixtures/mxv/schemas are copies from crumbkit/multiverse {}; \
         to compare with a newer mxv, run scripts/copy-mxv-schemas.sh <multiverse checkout> <commit>",
        commit.trim()
    );
    let mut checked = Vec::new();
    for entry in std::fs::read_dir(&fixtures).unwrap() {
        let path = entry.unwrap().path();
        let file = path.file_name().unwrap().to_str().unwrap().to_owned();
        if path.extension().is_none_or(|extension| extension != "json") {
            continue;
        }
        let schema_file =
            mxv_schema_of(&file).unwrap_or_else(|| panic!("{file} has no mxv schema to match"));
        let schema: Value =
            serde_json::from_slice(&std::fs::read(schemas.join(schema_file)).unwrap()).unwrap();
        let document: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let validator = jsonschema::validator_for(&schema).unwrap();
        let problems: Vec<String> = validator
            .iter_errors(&document)
            .map(|error| format!("{error} at {}", error.instance_path()))
            .collect();
        assert!(problems.is_empty(), "{file}: {problems:#?}\n{refresh}");
        checked.push(file);
    }
    checked.sort();
    assert_eq!(
        checked,
        [
            "list.json",
            "proxy-status.json",
            "status-broken-status.json",
            "status-notes-scratch.json",
            "status-reading-list.json",
            "status-shelf-import.json",
        ]
    );
}

#[test]
fn workspaces_list_text_prints_one_screen_with_the_problem_row_first_and_json_keeps_every_row() {
    // 25 copies of notes-scratch, the last one with a record mxv cannot read.
    let listed: Value = serde_json::from_slice(
        &std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mxv/list.json"))
            .unwrap(),
    )
    .unwrap();
    let mut rows = Vec::new();
    for number in 1..=25 {
        let mut row = listed["data"][1].clone();
        row["name"] = Value::from(format!("scratch-{number:02}"));
        if number == 25 {
            row["problem"] = Value::from("the record does not parse");
        }
        rows.push(row);
    }
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("list.json");
    let document =
        serde_json::json!({"schema": "mxv/list/v1", "data": rows, "total": 25, "truncated": false});
    std::fs::write(&file, document.to_string()).unwrap();
    let vars = [("FAKE_MXV_LIST_FILE", file.to_str().unwrap())];
    let run = |args: &[&str]| flightdeck_with(&fake_mxv(), args, &vars);

    let text = run(&["workspaces", "list"]);
    let json = run(&["workspaces", "list", "--json"]);
    let all = run(&["workspaces", "list", "--all"]);
    let limited = run(&["workspaces", "list", "--limit", "2"]);

    assert_exit(&text, 0);
    let stdout = String::from_utf8_lossy(&text.stdout);
    let names: Vec<&str> = stdout
        .lines()
        .skip(2)
        .map(|line| line.split(' ').next().unwrap())
        .collect();
    assert_eq!(names.len(), 18, "{stdout}");
    assert_eq!(names[..2], ["scratch-25", "scratch-01"], "{stdout}");
    assert_eq!(names[17], "scratch-17", "{stdout}");
    assert!(
        String::from_utf8_lossy(&text.stderr).starts_with(
            "18 of 25 workspaces; `flightdeck workspaces list --all` prints every one"
        ),
        "{}",
        String::from_utf8_lossy(&text.stderr)
    );
    assert_exit(&json, 0);
    let document: Value = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(document["data"].as_array().unwrap().len(), 25);
    assert_eq!(document["data"][24]["name"], "scratch-25");
    assert_eq!(document["total"], 25);
    assert_eq!(document["truncated"], false);
    assert_exit(&all, 0);
    assert_eq!(String::from_utf8_lossy(&all.stdout).lines().count(), 27);
    assert_exit(&limited, 0);
    let limited = String::from_utf8_lossy(&limited.stdout);
    assert_eq!(
        limited.lines().nth(2).unwrap().split(' ').next(),
        Some("scratch-01"),
        "{limited}"
    );
}

#[test]
fn workspaces_list_long_says_none_when_no_workspace_has_a_checkout_and_json_keeps_the_empty_array()
{
    let mut listed: Value = serde_json::from_slice(
        &std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mxv/list.json"))
            .unwrap(),
    )
    .unwrap();
    for row in listed["data"].as_array_mut().unwrap() {
        row["checkouts"] = serde_json::json!([]);
    }
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("list.json");
    std::fs::write(&file, listed.to_string()).unwrap();
    let vars = [("FAKE_MXV_LIST_FILE", file.to_str().unwrap())];
    let run = |args: &[&str]| flightdeck_with(&fake_mxv(), args, &vars);

    let text = run(&["workspaces", "list", "--long"]);
    let json = run(&["workspaces", "list", "--long", "--json"]);

    assert_exit(&text, 0);
    let stdout = String::from_utf8_lossy(&text.stdout);
    let mut lines = stdout.lines().skip(1);
    let header: Vec<&str> = lines.next().unwrap().split_whitespace().collect();
    assert_eq!(header.last(), Some(&"CHECKOUTS"), "{stdout}");
    let cells: Vec<&str> = lines
        .map(|line| line.split_whitespace().last().unwrap())
        .collect();
    assert_eq!(cells, ["none"; 4], "{stdout}");
    assert_exit(&json, 0);
    let document: Value = serde_json::from_slice(&json.stdout).unwrap();
    for row in document["data"].as_array().unwrap() {
        assert_eq!(row["checkouts"], serde_json::json!([]), "{document}");
    }
}

#[test]
fn an_empty_checkouts_cell_says_unknown_when_mxv_cannot_read_the_record_and_none_when_it_can() {
    // broken-status becomes the row that mxv prints for a record it cannot
    // read: only its name and its problem are filled. notes-scratch has a
    // readable record without a checkout.
    let mut listed: Value = serde_json::from_slice(
        &std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mxv/list.json"))
            .unwrap(),
    )
    .unwrap();
    listed["data"][0]["branch"] = Value::from("");
    listed["data"][0]["checkouts"] = serde_json::json!([]);
    listed["data"][0]["problem"] = Value::from("the record is not JSON");
    listed["data"][1]["checkouts"] = serde_json::json!([]);
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("list.json");
    std::fs::write(&file, listed.to_string()).unwrap();
    let vars = [("FAKE_MXV_LIST_FILE", file.to_str().unwrap())];
    let run = |args: &[&str]| flightdeck_with(&fake_mxv(), args, &vars);

    let text = run(&["workspaces", "list", "--fields", "name,checkouts"]);
    let json = run(&["workspaces", "list", "--json", "--fields", "checkouts"]);

    assert_exit(&text, 0);
    let stdout = String::from_utf8_lossy(&text.stdout);
    let rows: Vec<Vec<&str>> = stdout
        .lines()
        .skip(2)
        .map(|line| line.split_whitespace().collect())
        .collect();
    assert_eq!(
        rows,
        [
            ["broken-status", "unknown"],
            ["notes-scratch", "none"],
            ["reading-list", r#"["reading","shelf"]"#],
            ["shelf-import", r#"["shelf"]"#],
        ],
        "{stdout}"
    );
    assert_exit(&json, 0);
    let document: Value = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(document["data"][0]["checkouts"], serde_json::json!([]));
    assert_eq!(document["data"][1]["checkouts"], serde_json::json!([]));
}
