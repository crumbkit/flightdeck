//! The schema of a graph as `flightdeck workflows show` prints it.

use std::collections::BTreeSet;

use schemars::transform::{RecursiveTransform, Transform};
use schemars::{Schema, SchemaGenerator};
use serde_json::Value;

use crate::workflow_graph::WorkflowGraph;

/// The keywords that hold a record to flightdeck's rules, which
/// [`graph`] leaves out.
const RULES: [&str; 6] = [
    "minItems",
    "maxItems",
    "minLength",
    "maxLength",
    "minProperties",
    "pattern",
];

/// The formats that a record's text must have, which [`graph`]
/// leaves out. The formats of numbers stay, because the Rust type of a
/// number holds it to them.
const TEXT_FORMATS: [&str; 2] = ["date-time", "board-ref"];

/// Returns the schema of a graph as `workflows show` prints it. The command
/// prints a record that breaks the rules of [`WorkflowGraph`]'s own schema,
/// with the problems beside it, so this schema states only what every
/// printed graph holds.
pub(super) fn graph(generator: &mut SchemaGenerator) -> Schema {
    let graph = generator.subschema_for::<Option<WorkflowGraph>>();
    let definitions = generator.definitions_mut();
    let mut names = references(graph.as_value());
    let mut seen = BTreeSet::new();
    while let Some(name) = names.pop() {
        if !seen.insert(name.clone()) {
            continue;
        }
        let Some(definition) = definitions.get_mut(&name) else {
            continue;
        };
        names.extend(references(definition));
        if let Ok(schema) = <&mut Schema>::try_from(definition) {
            RecursiveTransform(without_rules).transform(schema);
        }
    }
    graph
}

/// Returns the name of each definition that `schema` refers to.
fn references(schema: &Value) -> Vec<String> {
    match schema {
        Value::Object(members) => {
            let own = members.get("$ref").and_then(Value::as_str);
            let own = own.and_then(|to| to.strip_prefix("#/$defs/"));
            let inner = members.values().flat_map(references);
            own.map(str::to_owned).into_iter().chain(inner).collect()
        }
        Value::Array(items) => items.iter().flat_map(references).collect(),
        _ => Vec::new(),
    }
}

/// Removes from `schema` each keyword that holds a record to a rule. A
/// number keeps the least value of its Rust type, which is 0 for each
/// number in a graph.
fn without_rules(schema: &mut Schema) {
    for rule in RULES {
        schema.remove(rule);
    }
    let format = schema.get("format").and_then(Value::as_str);
    if format.is_some_and(|format| TEXT_FORMATS.contains(&format)) {
        schema.remove("format");
    }
    if let Some(minimum) = schema.get_mut("minimum") {
        *minimum = 0.into();
    }
}
