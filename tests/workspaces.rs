//! `flightdeck workspaces list` and `flightdeck workspaces show` against the
//! fake mxv in `tests/fixtures/mxv`. The text and JSON each prints are held
//! in golden files under `tests/golden/workspaces/`, which
//! `SNAPSHOTS=overwrite cargo test` rewrites.

#![cfg(test)]
#![cfg(unix)]
#![expect(
    clippy::disallowed_methods,
    reason = "the test starts the flightdeck binary"
)]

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
