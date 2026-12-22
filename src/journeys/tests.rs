use std::path::{Path, PathBuf};

use crumbkit_process::Cancel;

use super::{AppTree, JourneysError, RecordPath, ToolEntries, app_of, record, tree};
use crate::spawn::{BoardAt, Program};
use crate::workflows::Board;

/// Returns the path of the fake board in the fixtures.
fn fake_board() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/board/fake/board")
}

/// Returns the fake board with the variables `vars`.
fn board(vars: &[(&str, &str)]) -> Board {
    let mut program = Program::new(fake_board());
    for (name, value) in vars {
        program = program.env(*name, *value);
    }
    Board::new(program, BoardAt::Personal)
}

/// Returns the entry points of a tool named `name` with `commands`.
fn tool(name: &str, commands: &[&[&str]]) -> ToolEntries {
    let paths: Vec<Vec<String>> = commands
        .iter()
        .map(|words| words.iter().map(|word| (*word).to_owned()).collect())
        .collect();
    ToolEntries::new(name, paths.iter().map(Vec::as_slice)).unwrap()
}

#[test]
fn the_tree_asks_the_plugin_once_for_each_app_that_has_a_journey_at_the_board_root() {
    let journeys = tree(&board(&[]), None, &Cancel::new()).unwrap();

    let apps: Vec<&str> = journeys.apps.iter().map(|app| app.app.as_str()).collect();
    // The nested board's shelf journey is that board's own, and the steps
    // record is no journey, so neither adds an app.
    assert_eq!(apps, ["reading", "shelf"]);
    assert_eq!(journeys.tool, None);
    let shelf = &journeys.apps[1];
    assert_eq!(shelf.journeys, 5);
    assert_eq!(shelf.gaps, None);
    let first = &shelf.tree[0];
    assert_eq!(
        (first.kind.as_str(), first.name.as_str()),
        ("entry", "shelf books list")
    );
    let shared = &first.children[0];
    assert_eq!(shared.kind, "steps");
    assert_eq!(
        shared.path.as_deref(),
        Some("/journeys/shelf/steps/find-a-book.md")
    );
    assert_eq!(shared.journeys, 3);
}

#[test]
fn the_tree_passes_each_journeys_last_result_on_as_the_plugin_sent_it() {
    let journeys = tree(&board(&[]), None, &Cancel::new()).unwrap();

    let missing = &journeys.apps[1].tree[0].children[0].children[0].children[0];
    assert_eq!(missing.name, "a-missing-book-is-named");
    let last = missing.journey.as_ref().unwrap().last.as_ref().unwrap();
    assert_eq!(last.outcome, "fail");
    assert_eq!(last.run, "/suites/journeys-shelf/runs/20261222T0300Z-5e1f");
    assert!(
        last.note
            .as_deref()
            .unwrap()
            .starts_with("product defect at step ")
    );
    let never = &journeys.apps[1].tree[0].children[1];
    assert_eq!(never.journey.as_ref().unwrap().last, None);
}

#[test]
fn the_tool_that_flightdeck_holds_gives_its_app_the_tools_commands_as_entry_points() {
    let log = tempfile::NamedTempFile::new().unwrap();
    let held = tool("shelf", &[&["books", "list"], &["books", "summarize"]]);

    let journeys = tree(
        &board(&[("FAKE_BOARD_LOG", log.path().to_str().unwrap())]),
        Some(&held),
        &Cancel::new(),
    )
    .unwrap();

    assert_eq!(journeys.tool.as_deref(), Some("shelf"));
    assert_eq!(
        journeys.apps[1].gaps.as_deref(),
        Some(["shelf books summarize".to_owned()].as_slice())
    );
    let calls = std::fs::read_to_string(log.path()).unwrap();
    assert!(calls.contains(
        "call journeys.tree --app shelf --entries shelf books list --entries shelf books summarize"
    ));
    assert!(calls.contains("call journeys.tree --app reading --json"));
}

#[test]
fn a_tool_with_no_journey_still_gets_its_tree_so_the_page_can_list_its_gaps() {
    let held = tool("lantern", &[&["lamps", "list"]]);

    let journeys = tree(&board(&[]), Some(&held), &Cancel::new()).unwrap();

    let apps: Vec<&str> = journeys.apps.iter().map(|app| app.app.as_str()).collect();
    assert_eq!(apps, ["lantern", "reading", "shelf"]);
    assert_eq!(journeys.apps[0].journeys, 0);
}

#[test]
fn a_board_without_the_journeys_plugin_says_so_by_its_own_code() {
    let error = tree(
        &board(&[("FAKE_BOARD_JOURNEYS", "missing")]),
        None,
        &Cancel::new(),
    )
    .unwrap_err();

    assert!(
        matches!(&error, JourneysError::NoPlugin { code } if code == "board::plugin::not_installed"),
        "{error:?}"
    );
}

#[test]
fn a_board_that_refuses_the_calls_arguments_is_a_failure_and_not_a_missing_plugin() {
    let error = tree(
        &board(&[("FAKE_BOARD_JOURNEYS", "usage")]),
        None,
        &Cancel::new(),
    )
    .unwrap_err();

    assert!(
        matches!(&error, JourneysError::BoardFailed { code: Some(code), .. } if code == "board::cli::usage"),
        "{error:?}"
    );
}

#[test]
fn a_kind_surface_change_or_outcome_that_a_later_plugin_adds_is_passed_on_as_sent() {
    let sent = serde_json::json!({
        "app": "shelf",
        "folder": "/journeys/shelf",
        "journeys": 1,
        "tree": [{
            "kind": "lane",
            "name": "shelf books list",
            "path": null,
            "title": null,
            "journeys": 1,
            "children": [{
                "kind": "journey",
                "name": "a-reader-lists-books",
                "path": "/journeys/shelf/a-reader-lists-books.md",
                "title": "A reader lists the books",
                "journeys": 1,
                "children": [],
                "journey": {
                    "surface": "tui",
                    "changes": "archives",
                    "last": {
                        "run": "/suites/journeys-shelf/runs/r1",
                        "outcome": "flaky",
                        "finished": null,
                        "note": null,
                        "evidence": null
                    }
                }
            }],
            "journey": null
        }],
        "gaps": null,
        "problems": []
    });

    let app: AppTree = serde_json::from_value(sent.clone()).unwrap();

    assert_eq!(serde_json::to_value(&app).unwrap(), sent);
}

#[test]
fn a_board_program_that_will_not_start_is_named_by_its_file_name() {
    let board = Board::new(Program::new("/no/such/board"), BoardAt::Personal);

    let error = tree(&board, None, &Cancel::new()).unwrap_err();

    assert!(
        matches!(&error, JourneysError::BoardMissing { program } if program == "board"),
        "{error:?}"
    );
}

#[test]
fn only_a_journey_at_journeys_app_name_names_an_app() {
    assert_eq!(app_of("/journeys/shelf/a.md").unwrap().as_str(), "shelf");
    assert_eq!(app_of("/journeys/shelf/steps/a.md"), None);
    assert_eq!(app_of("/team/journeys/shelf/a.md"), None);
    assert_eq!(app_of("/journeys/Shelf/a.md"), None);
    assert_eq!(app_of("/journeys/shelf/.md"), None);
}

#[test]
fn the_panel_reads_a_journey_or_steps_record_and_nothing_else() {
    assert!(RecordPath::new("/journeys/shelf/read-a-books-details.md").is_some());
    assert!(RecordPath::new("/journeys/shelf/steps/find-a-book.md").is_some());
    assert_eq!(RecordPath::new("/journeys/shelf/other/x.md"), None);
    assert_eq!(RecordPath::new("/journeys/shelf/../../secrets.md"), None);
    assert_eq!(RecordPath::new("/tasks/x.md"), None);
    assert_eq!(RecordPath::new("/journeys/shelf/x.json"), None);
}

#[test]
fn a_record_is_read_whole_with_its_frontmatter() {
    let path = RecordPath::new("/journeys/shelf/steps/find-a-book.md").unwrap();

    let text = record(&board(&[]), &path, &Cancel::new()).unwrap();

    assert_eq!(text.schema, "flightdeck/journey-record/v1");
    assert!(text.text.starts_with("---\n$type: journeys/steps/v1\n"));
    assert!(
        text.text
            .contains("### 2. Find the book by a word of its title")
    );
}

#[test]
fn a_record_that_is_gone_is_not_found() {
    let path = RecordPath::new("/journeys/shelf/gone.md").unwrap();

    let error = record(&board(&[]), &path, &Cancel::new()).unwrap_err();

    assert!(
        matches!(&error, JourneysError::NotFound { path } if path == "/journeys/shelf/gone.md"),
        "{error:?}"
    );
}
