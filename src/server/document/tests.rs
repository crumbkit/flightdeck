use serde_json::Value;

use super::to_json;
use crate::runner::{ConfirmationProblem, EndFailure, Reason, RunFailure, Takes};
use crate::spawn::SpawnError;

/// crumbkit's schema of its failure document, with the id that a tool
/// named flightdeck prints in place of `crumbkit/failure/v1`.
fn schema() -> jsonschema::Validator {
    let text = include_str!("../../../tests/fixtures/crumbkit/failure-v1.json");
    let mut schema: Value = serde_json::from_str(text).unwrap();
    schema["properties"]["schema"]["const"] = "flightdeck/failure/v1".into();
    jsonschema::validator_for(&schema).unwrap()
}

/// Returns the document of `failure`, after checking it against the schema.
fn document(failure: &dyn crumbkit::Failure) -> Value {
    let document: Value = serde_json::from_slice(&to_json(failure)).unwrap();
    let errors: Vec<String> = schema()
        .iter_errors(&document)
        .map(|error| error.to_string())
        .collect();
    assert!(errors.is_empty(), "{errors:?} in {document}");
    document
}

#[test]
fn a_refusal_is_a_failure_document_with_its_code_message_fields_and_hint() {
    let refusal = RunFailure::Refused {
        path: vec!["books".to_owned(), "list".to_owned()],
        argument: Some("--all".to_owned()),
        reason: Reason::Arity { takes: Takes::Flag },
    };

    let document = document(&refusal);

    assert_eq!(document["schema"], "flightdeck/failure/v1");
    assert_eq!(document["code"], "flightdeck::run::refused");
    assert_eq!(
        document["message"],
        "--all of books list takes true or false"
    );
    assert_eq!(
        document["fields"],
        serde_json::json!({
            "path": ["books", "list"],
            "argument": "--all",
            "reason": "arity",
            "index": null,
            "takes": "flag",
            "earlier": null,
        })
    );
    assert_eq!(document["recovery"]["kind"], "hint");
}

#[test]
fn a_failure_with_a_source_carries_it_as_its_cause() {
    let failure = EndFailure::Spawn {
        tool: "shelf".to_owned(),
        source: SpawnError::Run(std::io::Error::other("the pipe broke")),
    };

    let document = document(&failure);

    assert_eq!(document["code"], "flightdeck::run::spawn");
    assert!(
        document["cause"]
            .as_str()
            .unwrap()
            .ends_with("the pipe broke"),
        "{document}"
    );
}

#[test]
fn a_failure_with_no_next_step_says_why_and_one_with_no_fields_has_none() {
    let refusal = RunFailure::Confirmation {
        problem: ConfirmationProblem::Expired,
    };

    let closed = document(&RunFailure::Closed);
    let confirmation = document(&refusal);

    assert_eq!(closed["recovery"]["kind"], "none");
    assert!(closed.get("fields").is_none(), "{closed}");
    assert_eq!(confirmation["fields"]["reason"], "expired");
}

#[test]
fn a_choices_failure_offers_typing_the_value_and_running_the_source_as_two_repairs() {
    let path = ["books".to_owned(), "list".to_owned()];
    let no_listing = document(&RunFailure::no_listing("shelf", &path, "failure"));
    let time = document(&RunFailure::choices_time("shelf", &path));

    assert_eq!(no_listing["recovery"]["text"], "type the value");
    assert_eq!(
        no_listing["alternatives"][0]["text"],
        "run shelf books list to see why it fails"
    );
    assert_eq!(no_listing["fields"]["path"], "books list");
    assert_eq!(time["recovery"]["text"], "type the value");
    assert_eq!(
        time["alternatives"][0]["text"],
        "run shelf books list to list every row"
    );
}

#[cfg(unix)]
#[test]
fn a_choices_failure_names_the_source_with_each_word_as_one_word_in_every_shell() {
    let path = ["books".to_owned(), "list".to_owned()];
    let no_listing = document(&RunFailure::no_listing(
        "/opt/my tools/shelf",
        &path,
        "failure",
    ));
    let time = document(&RunFailure::choices_time("/opt/my tools/shelf", &path));

    let line = |document: &Value, end: &str| {
        let text = document["alternatives"][0]["text"].as_str().unwrap();
        text.strip_prefix("run ")
            .and_then(|rest| rest.strip_suffix(end))
            .unwrap()
            .to_owned()
    };
    let words = ["/opt/my tools/shelf", "books", "list"];
    crumbkit_test::check_shell_words(&[
        (&line(&no_listing, " to see why it fails"), &words),
        (&line(&time, " to list every row"), &words),
    ]);
}

#[test]
fn a_read_only_refusal_recovers_by_running_flightdeck_open_on_the_same_program() {
    let refusal = RunFailure::ReadOnly {
        path: "books remove".to_owned(),
        program: "/tools/shelf".to_owned(),
    };

    let document = document(&refusal);

    assert_eq!(document["recovery"]["kind"], "run");
    assert_eq!(document["recovery"]["call"], "flightdeck open /tools/shelf");
}
