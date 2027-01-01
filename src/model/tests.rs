use super::command::CommandPath;
use super::{CommandsList, Document, Effects, Listing, NotDocument, StepCommand, Tool};

/// shelf's `commands list` document, with `goals` on its root row and
/// `built_in` on every row.
const WITH_GOALS: &str = include_str!("../../tests/fixtures/shelf/commands-list.json");

/// shelf's `books list --json` document, with a next step that calls a
/// shelf command and one that runs another program first.
const WITH_NEXT: &str = include_str!("../../tests/fixtures/shelf/books-list-with-run-step.json");

/// crumbkit's `commands list` schema, which declares `prints_no_result` and
/// `built_in`.
const COMMANDS_LIST_SCHEMA: &str =
    include_str!("../../tests/fixtures/crumbkit/commands-list-v1.json");

#[test]
fn null_effects_are_unknown() {
    let effects: Effects = serde_json::from_str("null").unwrap();

    assert_eq!(effects, Effects::Unknown);
}

#[test]
fn the_model_gives_each_command_the_class_that_its_effects_decide() {
    let hints = |read_only, destructive| {
        serde_json::json!({
            "read_only": read_only,
            "destructive": destructive,
            "idempotent": false,
            "open_world": false,
        })
    };
    let class_of = |effects: serde_json::Value| {
        let mut document: serde_json::Value = serde_json::from_str(WITH_GOALS).unwrap();
        for row in document["data"].as_array_mut().unwrap() {
            if row["path"] == "shelf books list" {
                row["effects"] = effects.clone();
            }
        }
        let commands: CommandsList = serde_json::from_value(document).unwrap();
        let tool = Tool::assemble("shelf 0.1.1", commands, Vec::new()).unwrap();
        let command = tool.command(&["books", "list"]).unwrap();
        serde_json::to_value(command).unwrap()["class"].clone()
    };

    assert_eq!(class_of(hints(true, false)), "read_only");
    assert_eq!(class_of(hints(false, false)), "additive");
    assert_eq!(class_of(hints(false, true)), "destructive");
    assert_eq!(class_of(hints(true, true)), "destructive");
    assert_eq!(class_of(serde_json::Value::Null), "destructive");
}

#[test]
fn only_the_runs_program_effect_makes_a_command_start_a_program_and_a_missing_one_reads_as_false() {
    let starts = |effects: serde_json::Value| {
        let mut document: serde_json::Value = serde_json::from_str(WITH_GOALS).unwrap();
        for row in document["data"].as_array_mut().unwrap() {
            if row["path"] == "shelf books list" {
                row["effects"] = effects.clone();
            }
        }
        let commands: CommandsList = serde_json::from_value(document).unwrap();
        let tool = Tool::assemble("shelf 0.1.1", commands, Vec::new()).unwrap();
        let command = tool.command(&["books", "list"]).unwrap();
        (
            command.starts_program(),
            serde_json::to_value(command).unwrap()["class"].clone(),
        )
    };
    let hints = |open_world, runs_program: Option<bool>| {
        let mut hints = serde_json::json!({
            "read_only": false,
            "destructive": false,
            "idempotent": false,
            "open_world": open_world,
        });
        if let Some(runs_program) = runs_program {
            hints["runs_program"] = runs_program.into();
        }
        hints
    };

    assert_eq!(starts(hints(true, Some(true))), (true, "additive".into()));
    assert_eq!(starts(hints(true, Some(false))), (false, "additive".into()));
    assert_eq!(starts(hints(true, None)), (false, "additive".into()));
    let mut read_only = hints(true, Some(true));
    read_only["read_only"] = true.into();
    assert_eq!(starts(read_only), (true, "additive".into()));
}

#[test]
fn a_listing_reads_its_next_steps_with_calls_and_runs() {
    let listing: Listing<serde_json::Value> = serde_json::from_str(WITH_NEXT).unwrap();

    let steps: Vec<(&str, &[StepCommand])> = listing
        .next()
        .iter()
        .map(|step| (step.text(), step.commands()))
        .collect();
    assert_eq!(
        steps,
        [
            (
                "takes up to 100 ids in one call.",
                &[StepCommand::Call("shelf books show <ID>...".to_owned())][..],
            ),
            (
                "Delete the file of removed books to put every book back, then list them.",
                &[
                    StepCommand::Run("rm /home/reader/.local/state/shelf/removed.txt".to_owned()),
                    StepCommand::Call("shelf books list".to_owned()),
                ][..],
            ),
        ]
    );
}

#[test]
fn null_goals_on_the_root_row_read_as_no_goals() {
    let mut document: serde_json::Value = serde_json::from_str(WITH_GOALS).unwrap();
    for row in document["data"].as_array_mut().unwrap() {
        if row.get("goals").is_some() {
            row["goals"] = serde_json::Value::Null;
        }
    }
    let commands: CommandsList = serde_json::from_value(document).unwrap();

    let tool = Tool::assemble("shelf 0.1.1", commands, Vec::new()).unwrap();

    let titles: Vec<&str> = tool.headings().iter().map(|h| h.title()).collect();
    assert_eq!(titles, ["shelf"]);
}

#[test]
fn null_next_steps_on_a_listing_read_as_no_next_steps() {
    let mut document: serde_json::Value = serde_json::from_str(WITH_NEXT).unwrap();
    document["next"] = serde_json::Value::Null;

    let listing: Listing<serde_json::Value> = serde_json::from_value(document).unwrap();

    assert!(listing.next().is_empty());
}

#[test]
fn a_command_word_or_an_argument_name_with_a_control_character_is_refused_when_the_model_loads() {
    for (from, to, named) in [
        (r#""--limit""#, r#""--li\u001bmit""#, r"--li\u{1b}mit"),
        (
            r#""path":"shelf books show""#,
            r#""path":"shelf books sh\u202eow""#,
            r"books sh\u{202e}ow",
        ),
    ] {
        assert!(WITH_GOALS.contains(from), "{from}");
        let commands: CommandsList = serde_json::from_str(&WITH_GOALS.replace(from, to)).unwrap();

        let refused = Tool::assemble("shelf 0.1.1", commands, Vec::new());

        let Err(NotDocument::Control(name)) = refused else {
            panic!("{to} was not refused for a control character");
        };
        assert_eq!(name.escape_debug().to_string(), named);
    }
}

#[test]
fn a_command_path_with_a_word_that_starts_with_a_dash_or_an_empty_word_is_refused_when_the_model_loads()
 {
    for (to, named) in [
        (
            r#""path":"shelf books --config=/x""#,
            "shelf books --config=/x",
        ),
        (r#""path":"shelf books  show""#, "shelf books  show"),
    ] {
        let from = r#""path":"shelf books show""#;
        let commands: CommandsList = serde_json::from_str(&WITH_GOALS.replace(from, to)).unwrap();

        let refused = Tool::assemble("shelf 0.1.1", commands, Vec::new());

        let Err(NotDocument::OptionWord(path)) = refused else {
            panic!("{to} was not refused for an option word");
        };
        assert_eq!(path, named);
    }
}

#[test]
fn a_refused_name_is_quoted_in_the_failure_with_each_control_character_escaped() {
    let failure = |problem| {
        super::LoadError::load(
            "shelf",
            &[
                "commands",
                "list",
                "--json",
                "--full",
                "--all",
                "--no-input",
            ],
            super::Problem::NotDocument(problem),
            crate::spawn::Exit::Code(0),
            &[],
        )
        .to_string()
    };

    assert_eq!(
        failure(NotDocument::OptionWord(
            "shelf books\u{202e} --x".to_owned()
        )),
        r#"shelf commands list --json --full --all --no-input names a command with an empty word or a word that starts with -: "shelf books\u{202e} --x""#
    );
    assert_eq!(
        failure(NotDocument::Control("--li\u{1b}mit".to_owned())),
        r#"shelf commands list --json --full --all --no-input names a command or an argument with a control character: "--li\u{1b}mit""#
    );
}

#[test]
fn a_goal_or_a_schemas_list_path_that_does_not_parse_is_skipped() {
    let from = r#""commands":["books"]"#;
    assert!(WITH_GOALS.contains(from));
    let commands: CommandsList =
        serde_json::from_str(&WITH_GOALS.replace(from, r#""commands":["books","-x"]"#)).unwrap();
    let schemas: super::SchemasList = serde_json::from_value(serde_json::json!({
        "schema": "shelf/schemas-list/v1",
        "truncated": false,
        "data": [{
            "id": "shelf/books-list/v1",
            "kind": "output",
            "form": "document",
            "commands": ["shelf --books list", "shelf books list"],
        }],
    }))
    .unwrap();
    let documents = schemas
        .into_rows()
        .into_iter()
        .map(|row| Document::new(row, serde_json::json!({})))
        .collect();

    let tool = Tool::assemble("shelf 0.1.1", commands, documents).unwrap();

    let browse = &tool.headings()[0];
    assert_eq!(browse.title(), "Browse the catalogue");
    assert_eq!(browse.commands().len(), 4);
    assert_eq!(
        tool.document("shelf/books-list/v1").unwrap().commands(),
        [CommandPath::from_row("shelf books list").unwrap()]
    );
}

#[test]
fn a_tool_marks_no_result_only_when_its_own_commands_list_schema_declares_the_field() {
    let schema: serde_json::Value = serde_json::from_str(COMMANDS_LIST_SCHEMA).unwrap();
    let mut before = schema.clone();
    before["$defs"]["CommandRow"]["properties"]
        .as_object_mut()
        .unwrap()
        .remove("prints_no_result")
        .unwrap();
    let assemble = |documents| {
        let commands: CommandsList = serde_json::from_str(WITH_GOALS).unwrap();
        Tool::assemble("shelf 0.1.1", commands, documents).unwrap()
    };

    let marking = assemble(vec![Document::output(
        "shelf/commands-list/v1",
        schema.clone(),
    )]);
    let older = assemble(vec![Document::output("shelf/commands-list/v1", before)]);
    let elsewhere = assemble(vec![Document::output("other/commands-list/v1", schema)]);

    assert!(marking.marks_no_result());
    assert!(!older.marks_no_result());
    assert!(!elsewhere.marks_no_result());
}

#[test]
fn a_tool_that_is_not_found_offers_a_name_on_path_and_a_path_as_two_repairs() {
    use crumbkit::{Failure as _, Recovery};

    let failure = super::LoadError::NotFound {
        tool: "shelf".to_owned(),
        source: std::io::Error::from(std::io::ErrorKind::NotFound),
    };

    assert_eq!(
        failure.recovery(),
        Recovery::hint("give the name of a program on PATH")
    );
    assert_eq!(
        failure.alternatives(),
        [Recovery::hint("give the path of a program")]
    );
}

#[test]
fn a_state_directory_that_cannot_be_made_is_a_load_failure_that_says_so() {
    use crumbkit::Failure as _;

    let failure = super::LoadError::State {
        tool: "shelf".to_owned(),
        source: std::io::Error::from(std::io::ErrorKind::PermissionDenied),
    };

    assert_eq!(failure.code(), super::TOOL_LOAD);
    assert_eq!(
        failure.to_string(),
        "cannot make a temporary state directory for shelf's queries"
    );
}

#[cfg(unix)]
#[test]
fn the_load_hint_gives_a_tool_path_with_a_space_and_each_query_word_as_one_word_in_every_shell() {
    use crumbkit::{Failure as _, Recovery};

    let words = ["commands", "list", "--json"];
    let failure = super::LoadError::load(
        "/opt/my tools/shelf",
        &words,
        super::Problem::Exit,
        crate::spawn::Exit::Code(2),
        &[],
    );

    let Recovery::Hint(hint) = failure.recovery() else {
        panic!("{:?}", failure.recovery());
    };
    let line = hint
        .strip_prefix("run ")
        .and_then(|rest| rest.strip_suffix(" to see what it prints"))
        .unwrap();
    assert_eq!(line, "'/opt/my tools/shelf' commands list --json");
    crate::check_shell_words(&[(line, &["/opt/my tools/shelf", "commands", "list", "--json"])]);
}

#[test]
fn the_load_hint_says_the_step_in_words_when_a_word_of_the_command_holds_a_backtick() {
    use crumbkit::{Failure as _, Recovery};

    let failure = super::LoadError::load(
        "/opt/a`b/shelf",
        &["commands", "list", "--json"],
        super::Problem::Exit,
        crate::spawn::Exit::Code(2),
        &[],
    );

    assert_eq!(
        failure.recovery(),
        Recovery::hint("run the tool with the words of the command field to see what it prints")
    );
}

#[test]
fn a_terminal_step_and_an_after_step_read_as_their_kinds() {
    let failure: super::ToolFailure = serde_json::from_value(serde_json::json!({
        "code": "board::writer::missing",
        "message": "this board has no writer installed",
        "recovery": { "kind": "terminal", "call": "board upgrade apply" },
        "alternatives": [{
            "kind": "after",
            "repair": "sync the clone",
            "then": { "kind": "terminal", "call": "board sync" },
        }],
    }))
    .unwrap();

    assert_eq!(
        failure.recovery(),
        &super::Recovery::Terminal {
            call: "board upgrade apply".to_owned()
        }
    );
    assert_eq!(
        failure.alternatives(),
        [super::Recovery::After {
            repair: "sync the clone".to_owned(),
            then: super::Then::Terminal {
                call: "board sync".to_owned()
            },
        }]
    );
}

#[test]
fn a_step_of_a_kind_flightdeck_does_not_know_reads_as_other_and_keeps_the_rest() {
    let failure: super::ToolFailure = serde_json::from_value(serde_json::json!({
        "code": "board::plugin::not_enabled",
        "message": "plugin runs is not enabled on this board",
        "recovery": { "kind": "teleport", "where": "elsewhere" },
        "alternatives": [
            { "kind": "after", "repair": "wait", "then": { "kind": "teleport" } },
            { "kind": "run", "call": "board call runs.latest" },
        ],
    }))
    .unwrap();

    assert_eq!(failure.recovery(), &super::Recovery::Other);
    assert_eq!(
        failure.alternatives(),
        [
            super::Recovery::After {
                repair: "wait".to_owned(),
                then: super::Then::Other
            },
            super::Recovery::Run {
                call: "board call runs.latest".to_owned(),
                all: None
            },
        ]
    );
    let page = serde_json::to_value(&failure).unwrap();
    assert_eq!(page["recovery"], serde_json::json!({ "kind": "other" }));
    assert_eq!(
        page["alternatives"][0]["then"],
        serde_json::json!({ "kind": "other" })
    );
}

#[test]
fn a_terminal_program_or_after_step_without_its_fields_reads_as_other_and_keeps_the_failure() {
    let failure: super::ToolFailure = serde_json::from_value(serde_json::json!({
        "code": "board::writer::missing",
        "message": "this board has no writer installed",
        "recovery": { "kind": "terminal" },
        "alternatives": [
            { "kind": "program", "program": "rm" },
            { "kind": "after", "then": { "kind": "retry" } },
            { "kind": "after", "repair": "sync the clone", "then": { "kind": "terminal" } },
            { "kind": "run", "call": "board sync" },
        ],
    }))
    .unwrap();

    assert_eq!(failure.code(), "board::writer::missing");
    assert_eq!(failure.message(), "this board has no writer installed");
    assert_eq!(failure.recovery(), &super::Recovery::Other);
    assert_eq!(
        failure.alternatives(),
        [
            super::Recovery::Other,
            super::Recovery::Other,
            super::Recovery::After {
                repair: "sync the clone".to_owned(),
                then: super::Then::Other
            },
            super::Recovery::Run {
                call: "board sync".to_owned(),
                all: None
            },
        ]
    );
}
