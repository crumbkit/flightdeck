//! Each document that flightdeck has released keeps its shape under its id,
//! and so does the Board plugin's type. `tests/released/` holds a frozen copy
//! of the JSON Schema of each released id, named after the id with `/`
//! written as `-`. This test reads those copies and never writes them, so
//! `SNAPSHOTS=overwrite`, which rewrites the golden copies in `tests/golden/`
//! and the type in `plugin/`, cannot change them.
//!
//! A released document may gain an optional field under the same id. Any
//! other change to its shape takes a new id, such as
//! `flightdeck/projects-list/v2`, with a frozen copy of its own, or a dated
//! entry in `tests/released-breaks.json` that gives the reason and names each
//! edit to the frozen copy. The entry admits those edits and no other. A board
//! refuses a type whose schema differs from the one it holds, so
//! `flightdeck/workflow-graph/v1` may not change at all.
//!
//! RUST-10: this check is flightdeck's own. It handles the JSON Schema
//! keywords that flightdeck's documents use. It misses that two schemas with
//! different text can mean the same, so it also fails on a reordered
//! `required` list or a renamed `$defs` entry. crumbkit-test's check of
//! released shapes replaces it once crumbkit-test has one.

#![cfg(test)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

use jiff::civil::Date;
use serde::Deserialize;
use serde_json::{Value, json};

/// The published ids that no release holds yet. A new id stays here until
/// it is released, when its frozen copy replaces the entry.
const UNFROZEN: &[&str] = &[];

/// The documents that crumbkit, crumbkit-skills, crumbkit-starmap and
/// crumbkit-usage write for every tool under the tool's name. Those crates
/// own their shapes.
const CRUMBKIT_DOCUMENTS: &[&str] = &[
    "flightdeck/failure/v1",
    "flightdeck/commands-list/v1",
    "flightdeck/schemas-list/v1",
    "flightdeck/schemas-show/v1",
    "flightdeck/skills-install/v1",
    "flightdeck/skills-check/v1",
    "flightdeck/skills-print/v1",
    "flightdeck/completion-install/v1",
    "flightdeck/completion-check/v1",
    "flightdeck/completion-print/v1",
    "flightdeck/self-environment-list/v1",
    "flightdeck/self-usage/v1",
    "flightdeck/self-figures-list/v1",
    "flightdeck/self-runs-list/v1",
    "flightdeck/self-runs-export/v1",
];

/// The Board plugin's type, which a board installs and compares whole.
const STRICT_TYPE: &str = "flightdeck/workflow-graph/v1";

/// The breaks of released shapes that the owner agreed to, as
/// `tests/released-breaks.json` holds them.
#[derive(Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Breaks {
    breaks: Vec<Break>,
}

/// One agreed break.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Break {
    /// The day the break was agreed, such as `2026-12-23`.
    date: String,
    /// The ids whose shape the break changes.
    documents: Vec<String>,
    /// Why the shape may change under its id.
    reason: String,
    /// The edits that turn the frozen copy into the published shape.
    changes: Vec<Change>,
}

/// One edit to a frozen copy, as an operation of a JSON Patch.
#[derive(Clone, Deserialize)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
enum Change {
    /// Removes the member at `path`.
    Remove { path: String },
    /// Puts `value` in place of the value at `path`.
    Replace { path: String, value: Value },
}

impl Change {
    /// Makes the edit in `schema`, or returns the path that `schema` does
    /// not hold.
    fn apply<'change>(&'change self, schema: &mut Value) -> Result<(), &'change str> {
        match self {
            Self::Remove { path } => {
                let (parent, name) = path.rsplit_once('/').ok_or(path.as_str())?;
                let name = name.replace("~1", "/").replace("~0", "~");
                schema
                    .pointer_mut(parent)
                    .and_then(Value::as_object_mut)
                    .and_then(|parent| parent.remove(&name))
                    .map(drop)
                    .ok_or(path)
            }
            Self::Replace { path, value } => schema
                .pointer_mut(path)
                .map(|at| *at = value.clone())
                .ok_or(path),
        }
    }
}

/// The shapes that flightdeck publishes now, and what the test holds them
/// against.
#[derive(Clone)]
struct Shapes {
    /// The schema of each id that `flightdeck schemas list` prints.
    printed: BTreeMap<String, Value>,
    /// The schema of [`STRICT_TYPE`] in `plugin/`.
    strict: Value,
    /// Each frozen copy, by its file name.
    frozen: BTreeMap<String, Value>,
    /// The ids on [`CRUMBKIT_DOCUMENTS`].
    crumbkit: Vec<String>,
    /// The ids on [`UNFROZEN`].
    unfrozen: Vec<String>,
    /// The agreed breaks of the frozen copies.
    agreed: Breaks,
}

impl Shapes {
    /// Returns the frozen copies with the agreed breaks made in them, and
    /// adds to `problems` each entry that is not a dated break of a released
    /// document.
    fn after_agreed_breaks(&self, problems: &mut Vec<String>) -> BTreeMap<String, Value> {
        let mut frozen = self.frozen.clone();
        for agreed in &self.agreed.breaks {
            let entry = format!("the entry of {} in tests/released-breaks.json", agreed.date);
            if agreed.date.parse::<Date>().is_err() {
                problems.push(format!("{entry} has no date such as 2026-12-23"));
            }
            if agreed.reason.trim().is_empty() {
                problems.push(format!("{entry} has no reason"));
            }
            for id in &agreed.documents {
                let copy = frozen.get_mut(&file_name(id)).filter(|_| id != STRICT_TYPE);
                let Some(copy) = copy else {
                    problems.push(format!(
                        "{entry} names {id}, which is not a released document"
                    ));
                    continue;
                };
                let absent = agreed
                    .changes
                    .iter()
                    .filter_map(|change| change.apply(copy).err());
                problems.extend(absent.map(|path| {
                    format!("{entry} changes {path}, which the frozen copy of {id} does not hold")
                }));
            }
        }
        frozen
    }

    /// Returns every way in which the published shapes break the frozen
    /// copies, the agreed breaks and the two lists.
    fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let agreed = self.after_agreed_breaks(&mut problems);
        let mut published: BTreeMap<&str, &Value> = self
            .printed
            .iter()
            .map(|(id, schema)| (id.as_str(), schema))
            .collect();
        published.insert(STRICT_TYPE, &self.strict);
        for (&id, &schema) in &published {
            let name = file_name(id);
            match agreed.get(&name) {
                Some(frozen) if id == STRICT_TYPE => {
                    if frozen != schema {
                        problems.push(format!(
                            "{id} differs from tests/released/{name}, and a board compares the whole type; a changed shape needs a new version id"
                        ));
                    }
                }
                Some(frozen) => {
                    let mut pointers = Vec::new();
                    compare(frozen, schema, "", &mut pointers);
                    problems.extend(pointers.iter().map(|pointer| {
                        format!(
                            "{id} differs from tests/released/{name} at {pointer}; a changed shape needs a new version id"
                        )
                    }));
                }
                None if self.crumbkit.iter().chain(&self.unfrozen).any(|each| each == id) => {}
                None => problems.push(format!(
                    "{id} has no frozen copy at tests/released/{name}; add the copy when the id is released, and list the id in UNFROZEN until then"
                )),
            }
        }
        for (list, ids) in [
            ("CRUMBKIT_DOCUMENTS", &self.crumbkit),
            ("UNFROZEN", &self.unfrozen),
        ] {
            let gone = ids.iter().filter(|id| !published.contains_key(id.as_str()));
            problems.extend(
                gone.map(|id| format!("{list} lists {id}, which flightdeck does not publish")),
            );
        }
        let names: BTreeSet<String> = published.keys().map(|id| file_name(id)).collect();
        let gone = self.frozen.keys().filter(|name| !names.contains(*name));
        problems.extend(gone.map(|name| {
            format!(
                "tests/released/{name} is the frozen copy of an id that flightdeck does not publish"
            )
        }));
        problems
    }
}

/// The keywords that describe a value to a person and do not change which
/// values a schema admits.
const ANNOTATIONS: [&str; 3] = ["description", "title", "examples"];

/// Adds to `changed` the JSON pointer of each place where the schema
/// `current` differs from the schema `frozen`, both of which are at
/// `pointer`. `current` may add a `$defs` entry, and a property where
/// `frozen` lists properties. A new property that is also required differs
/// at `required`.
fn compare(frozen: &Value, current: &Value, pointer: &str, changed: &mut Vec<String>) {
    let (Value::Object(frozen), Value::Object(current)) = (frozen, current) else {
        if frozen != current {
            changed.push(pointer.to_owned());
        }
        return;
    };
    let keywords: BTreeSet<&String> = frozen.keys().chain(current.keys()).collect();
    for keyword in keywords {
        if ANNOTATIONS.contains(&keyword.as_str()) {
            continue;
        }
        let at = format!("{pointer}/{keyword}");
        match (frozen.get(keyword), current.get(keyword)) {
            (Some(frozen), Some(current)) => {
                compare_keyword(keyword, frozen, current, &at, changed);
            }
            (None, Some(_)) if keyword == "$defs" => {}
            _ => changed.push(at),
        }
    }
}

/// Compares the values of `keyword` at `pointer` as [`compare`] does. A
/// keyword that is not named here must have an equal value.
fn compare_keyword(
    keyword: &str,
    frozen: &Value,
    current: &Value,
    pointer: &str,
    changed: &mut Vec<String>,
) {
    match (keyword, frozen, current) {
        ("properties" | "$defs", Value::Object(frozen), Value::Object(current)) => {
            for (name, frozen) in frozen {
                let name_in_pointer = name.replace('~', "~0").replace('/', "~1");
                let at = format!("{pointer}/{name_in_pointer}");
                match current.get(name) {
                    Some(current) => compare(frozen, current, &at, changed),
                    None => changed.push(at),
                }
            }
        }
        ("oneOf" | "anyOf", Value::Array(frozen), Value::Array(current))
            if frozen.len() == current.len() =>
        {
            for (index, (frozen, current)) in frozen.iter().zip(current).enumerate() {
                compare(frozen, current, &format!("{pointer}/{index}"), changed);
            }
        }
        ("items" | "additionalProperties" | "propertyNames", _, _) => {
            compare(frozen, current, pointer, changed);
        }
        _ if frozen == current => {}
        _ => changed.push(pointer.to_owned()),
    }
}

/// Returns the file name of `id`'s frozen copy.
fn file_name(id: &str) -> String {
    format!("{}.json", id.replace('/', "-"))
}

/// Reads the JSON file at `path`.
fn read(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// Runs the built `flightdeck schemas` with `args` and returns the document
/// it prints.
fn schemas(args: &[&str]) -> Value {
    let state = tempfile::tempdir().unwrap();
    #[expect(
        clippy::disallowed_methods,
        reason = "the test starts the flightdeck binary to read the schemas it publishes"
    )]
    let output = Command::new(env!("CARGO_BIN_EXE_flightdeck"))
        .arg("schemas")
        .args(args)
        .env_clear()
        .env("XDG_STATE_HOME", state.path())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

/// Returns the shapes that the built binary and the repository hold.
fn at_head() -> Shapes {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let list = schemas(&["list", "--all", "--json", "--no-input"]);
    assert_eq!(list["truncated"], false, "{list}");
    let printed = list["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            let id = row["id"].as_str().unwrap();
            let shown = schemas(&["show", "--json", "--no-input", "--", id]);
            (id.to_owned(), shown["data"][0]["schema"].clone())
        })
        .collect();
    let frozen = std::fs::read_dir(root.join("tests/released"))
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            let name = entry.file_name().into_string().unwrap();
            (name, read(&entry.path()))
        })
        .collect();
    Shapes {
        printed,
        strict: read(&root.join(format!("plugin/types/{STRICT_TYPE}.schema.json"))),
        frozen,
        crumbkit: CRUMBKIT_DOCUMENTS.iter().map(|&id| id.into()).collect(),
        unfrozen: UNFROZEN.iter().map(|&id| id.into()).collect(),
        agreed: serde_json::from_value(read(&root.join("tests/released-breaks.json"))).unwrap(),
    }
}

/// The id of the document in [`example`].
const EXAMPLE: &str = "flightdeck/example/v1";

/// Returns shapes with one released document, [`EXAMPLE`], and the strict
/// type, both equal to their frozen copies.
fn example() -> Shapes {
    let document = json!({
        "title": EXAMPLE,
        "type": "object",
        "properties": {
            "data": { "type": "array", "items": { "$ref": "#/$defs/Row" } },
        },
        "required": ["data"],
        "$defs": {
            "Row": {
                "type": "object",
                "properties": {
                    "title": { "description": "The row's title.", "type": "string" },
                    "open/all": { "type": "integer" },
                    "state": { "enum": ["active", "done"] },
                    "link": { "anyOf": [{ "type": "string" }, { "type": "null" }] },
                },
                "required": ["title", "open/all", "state"],
            },
        },
    });
    let strict = json!({ "description": "A graph.", "type": "object" });
    Shapes {
        printed: BTreeMap::from([(EXAMPLE.to_owned(), document.clone())]),
        strict: strict.clone(),
        frozen: BTreeMap::from([
            (file_name(EXAMPLE), document),
            (file_name(STRICT_TYPE), strict),
        ]),
        crumbkit: Vec::new(),
        unfrozen: Vec::new(),
        agreed: Breaks::default(),
    }
}

/// Returns the problems of [`example`] after `edit` changed the row of the
/// document that flightdeck prints.
fn problems_after(edit: impl FnOnce(&mut Value)) -> Vec<String> {
    let mut shapes = example();
    edit(&mut shapes.printed.get_mut(EXAMPLE).unwrap()["$defs"]["Row"]);
    shapes.problems()
}

/// Returns the problem of a document whose shape changed at `pointer`.
fn changed_at(pointer: &str) -> String {
    format!(
        "{EXAMPLE} differs from tests/released/flightdeck-example-v1.json at {pointer}; a changed shape needs a new version id"
    )
}

#[test]
fn every_released_shape_matches_its_frozen_copy() {
    let problems = at_head().problems();

    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn an_equal_document_passes_and_one_with_a_property_removed_fails_at_the_property() {
    assert_eq!(problems_after(|_| {}), [""; 0]);

    // A property may have the name of a keyword that the check ignores, or
    // a name that a JSON pointer escapes.
    for (name, pointer) in [
        ("title", "/$defs/Row/properties/title"),
        ("open/all", "/$defs/Row/properties/open~1all"),
    ] {
        let problems = problems_after(|row| {
            row["properties"].as_object_mut().unwrap().remove(name);
        });
        assert_eq!(problems, [changed_at(pointer)]);
    }
}

#[test]
fn a_new_optional_property_passes_and_a_new_required_one_fails() {
    let add = |row: &mut Value| row["properties"]["due"] = json!({ "$ref": "#/$defs/Due" });

    let mut shapes = example();
    let document = shapes.printed.get_mut(EXAMPLE).unwrap();
    add(&mut document["$defs"]["Row"]);
    document["$defs"]["Due"] = json!({ "type": "string" });
    assert_eq!(shapes.problems(), [""; 0]);

    let problems = problems_after(|row| {
        add(row);
        row["required"].as_array_mut().unwrap().push("due".into());
    });
    assert_eq!(problems, [changed_at("/$defs/Row/required")]);
}

#[test]
fn a_property_fails_where_the_frozen_copy_lists_no_properties() {
    let problems = problems_after(|row| {
        row["properties"]["link"]["anyOf"][0]["properties"] = json!({ "url": true });
    });

    assert_eq!(
        problems,
        [changed_at("/$defs/Row/properties/link/anyOf/0/properties")]
    );
}

#[test]
fn a_changed_description_passes_and_a_type_widened_to_null_fails() {
    let problems = problems_after(|row| {
        row["properties"]["title"]["description"] = "Another sentence.".into();
        row["properties"]["state"]["description"] = "A new sentence.".into();
    });
    assert_eq!(problems, [""; 0]);

    let problems = problems_after(|row| {
        row["properties"]["open/all"]["type"] = json!(["integer", "null"]);
    });
    assert_eq!(
        problems,
        [changed_at("/$defs/Row/properties/open~1all/type")]
    );
}

#[test]
fn an_enum_with_a_value_removed_or_added_fails() {
    for values in [json!(["active"]), json!(["active", "done", "paused"])] {
        let problems = problems_after(|row| row["properties"]["state"]["enum"] = values);
        assert_eq!(problems, [changed_at("/$defs/Row/properties/state/enum")]);
    }
}

#[test]
fn a_choice_added_to_or_removed_from_a_list_of_schemas_fails() {
    for choices in [
        json!([{ "type": "string" }]),
        json!([{ "type": "string" }, { "type": "null" }, { "type": "integer" }]),
    ] {
        let problems = problems_after(|row| row["properties"]["link"]["anyOf"] = choices);
        assert_eq!(problems, [changed_at("/$defs/Row/properties/link/anyOf")]);
    }
}

#[test]
fn the_strict_type_fails_when_one_description_changes() {
    let mut shapes = example();
    shapes.strict["description"] = "Another sentence.".into();

    assert_eq!(
        shapes.problems(),
        [
            "flightdeck/workflow-graph/v1 differs from tests/released/flightdeck-workflow-graph-v1.json, and a board compares the whole type; a changed shape needs a new version id"
        ]
    );
}

#[test]
fn a_published_id_needs_a_frozen_copy_or_a_place_on_a_list() {
    for id in [EXAMPLE, STRICT_TYPE] {
        let mut shapes = example();
        shapes.frozen.remove(&file_name(id));
        assert_eq!(
            shapes.problems(),
            [format!(
                "{id} has no frozen copy at tests/released/{}; add the copy when the id is released, and list the id in UNFROZEN until then",
                file_name(id)
            )]
        );

        let mut crumbkit = shapes.clone();
        crumbkit.crumbkit.push(id.to_owned());
        assert_eq!(crumbkit.problems(), [""; 0]);
        shapes.unfrozen.push(id.to_owned());
        assert_eq!(shapes.problems(), [""; 0]);
    }
}

#[test]
fn a_list_entry_or_a_frozen_copy_of_an_id_that_flightdeck_does_not_publish_fails() {
    let gone = "flightdeck/gone/v1";
    let mut shapes = example();
    shapes.crumbkit.push(gone.to_owned());
    shapes.unfrozen.push(gone.to_owned());
    shapes.frozen.insert(file_name(gone), json!({}));

    assert_eq!(
        shapes.problems(),
        [
            "CRUMBKIT_DOCUMENTS lists flightdeck/gone/v1, which flightdeck does not publish",
            "UNFROZEN lists flightdeck/gone/v1, which flightdeck does not publish",
            "tests/released/flightdeck-gone-v1.json is the frozen copy of an id that flightdeck does not publish",
        ]
    );
}

/// Returns the agreed break of `document` that removes the `required` list
/// of its row and lets its state be anything.
fn agreed(date: &str, document: &str, reason: &str) -> Breaks {
    serde_json::from_value(json!({
        "breaks": [{
            "date": date,
            "documents": [document],
            "reason": reason,
            "changes": [
                { "op": "remove", "path": "/$defs/Row/required" },
                { "op": "replace", "path": "/$defs/Row/properties/state", "value": {} },
            ],
        }],
    }))
    .unwrap()
}

#[test]
fn an_agreed_break_admits_the_edits_it_names_and_no_other() {
    let mut shapes = example();
    shapes.agreed = agreed("2026-12-23", EXAMPLE, "The row promised too much.");
    assert_eq!(
        shapes.problems(),
        [
            changed_at("/$defs/Row/properties/state/enum"),
            changed_at("/$defs/Row/required"),
        ],
        "an edit that the published shape does not have"
    );

    let row = &mut shapes.printed.get_mut(EXAMPLE).unwrap()["$defs"]["Row"];
    row.as_object_mut().unwrap().remove("required");
    row["properties"]["state"] = json!({});
    assert_eq!(shapes.problems(), [""; 0]);

    let row = &mut shapes.printed.get_mut(EXAMPLE).unwrap()["$defs"]["Row"];
    row["properties"]["title"]["type"] = "integer".into();
    assert_eq!(
        shapes.problems(),
        [changed_at("/$defs/Row/properties/title/type")]
    );
}

#[test]
fn an_agreed_break_needs_a_date_a_reason_a_released_document_and_paths_it_holds() {
    let mut shapes = example();
    let strict = agreed("soon", STRICT_TYPE, " ").breaks;
    let mut absent = agreed("2026-12-23", EXAMPLE, "A reason.").breaks;
    absent[0].changes = vec![
        Change::Remove {
            path: "/$defs/Row/items".to_owned(),
        },
        Change::Replace {
            path: "/$defs/Gone".to_owned(),
            value: json!({}),
        },
    ];
    shapes.agreed.breaks = [strict, absent].concat();

    assert_eq!(
        shapes.problems(),
        [
            "the entry of soon in tests/released-breaks.json has no date such as 2026-12-23",
            "the entry of soon in tests/released-breaks.json has no reason",
            "the entry of soon in tests/released-breaks.json names flightdeck/workflow-graph/v1, which is not a released document",
            "the entry of 2026-12-23 in tests/released-breaks.json changes /$defs/Row/items, which the frozen copy of flightdeck/example/v1 does not hold",
            "the entry of 2026-12-23 in tests/released-breaks.json changes /$defs/Gone, which the frozen copy of flightdeck/example/v1 does not hold",
        ]
    );
}
