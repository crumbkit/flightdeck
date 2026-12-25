//! The Board plugin's type keeps its exact schema. crumbkit-test's released
//! shape check, which `conventions!` runs in tests/conventions.rs, holds each
//! document that flightdeck prints to its frozen copy in `tests/released/`.
//! It lets a description change and a new optional field pass, and it reads
//! only the documents that `flightdeck schemas list` prints, so this test
//! also fails on a frozen copy of an id that flightdeck no longer prints.
//!
//! `flightdeck/workflow-graph/v1` is the type that the plugin in `plugin/`
//! gives a board, and no command prints it. A board refuses a type whose
//! schema differs from the one it holds, so this test holds the type's
//! generated schema to its frozen copy as a whole, descriptions included.
//! A changed type needs a new version id.

#![cfg(test)]

use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::Value;

/// The Board plugin's type, which a board installs and compares whole.
const STRICT_TYPE: &str = "flightdeck/workflow-graph/v1";

/// Reads the JSON file at `name` under the repository root.
fn read(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(name);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{name} is in the repository: {error}"));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{name} is JSON: {error}"))
}

#[test]
fn the_plugins_workflow_graph_type_equals_its_frozen_copy() {
    let frozen = read(&format!(
        "tests/released/{}.json",
        STRICT_TYPE.replace('/', "-")
    ));
    let published = read(&format!("plugin/types/{STRICT_TYPE}.schema.json"));

    assert!(
        frozen == published,
        "{STRICT_TYPE} in plugin/ differs from its frozen copy in tests/released/, and a board \
         compares the whole type; a changed shape needs a new version id"
    );
}

/// Returns the ids that the built `flightdeck schemas list --all` prints.
fn printed_ids() -> Vec<String> {
    let state = tempfile::tempdir().unwrap();
    #[expect(
        clippy::disallowed_methods,
        reason = "the test starts the flightdeck binary to read the ids it prints"
    )]
    let output = Command::new(env!("CARGO_BIN_EXE_flightdeck"))
        .args(["schemas", "list", "--all", "--json", "--no-input"])
        .env_clear()
        .env("XDG_STATE_HOME", state.path())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let list: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(list["truncated"], false, "{list}");
    list["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["id"].as_str().unwrap().to_owned())
        .collect()
}

/// Returns the names in `folder` that are not in the sorted `names`, each
/// with `prefix` in front.
fn names_not_in(folder: &Path, names: &[String], prefix: &str) -> Vec<String> {
    std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| names.binary_search(name).is_err())
        .map(|name| format!("{prefix}{name}"))
        .collect()
}

#[test]
fn a_frozen_copy_of_an_id_that_flightdeck_does_not_print_fails() {
    let file = |id: &str| format!("{}.json", id.replace('/', "-"));
    let mut printed: Vec<String> = printed_ids().iter().map(|id| file(id)).collect();
    printed.sort();
    // The folder `full`, which a freeze writes, holds the frozen copies of the
    // full forms, each named as the copy of its document is. The folder
    // `http` holds the recorded replies that tests/replies.rs checks.
    let mut names = printed.clone();
    names.extend([file(STRICT_TYPE), "full".to_owned(), "http".to_owned()]);
    names.sort();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/released");
    let mut stale = names_not_in(&folder, &names, "");
    if folder.join("full").exists() {
        stale.extend(names_not_in(&folder.join("full"), &printed, "full/"));
    }
    stale.sort();

    assert!(
        stale.is_empty(),
        "tests/released/ holds the frozen copy of an id that flightdeck does not print: {stale:?}; \
         remove the copy when its document is removed"
    );
}
