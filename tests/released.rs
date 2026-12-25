//! The Board plugin's type keeps its exact schema. crumbkit-test's released
//! shape check, which `conventions!` runs in tests/conventions.rs, holds each
//! document that flightdeck prints to its frozen copy in `tests/released/`.
//! It lets a description change and a new optional field pass, and it reads
//! only the documents that `flightdeck schemas list` prints.
//!
//! `flightdeck/workflow-graph/v1` is the type that the plugin in `plugin/`
//! gives a board, and no command prints it. A board refuses a type whose
//! schema differs from the one it holds, so this test holds the type's
//! generated schema to its frozen copy as a whole, descriptions included.
//! A changed type needs a new version id.

#![cfg(test)]

use std::path::Path;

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
