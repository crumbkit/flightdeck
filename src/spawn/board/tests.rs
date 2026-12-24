use std::path::PathBuf;
use std::time::Duration;

use crumbkit_process::Cancel;
use tempfile::TempDir;

use super::{
    AppName, BoardAt, BoardLimits, BoardPath, BoardQuery, Commit, EntryPoint, RecordType, run_all,
};
use crate::spawn::{BoardWrite, Exit, OptionId, Person, Program, Stdout, Words};

/// Writes a shell script named `board` that runs `body`, and returns its
/// directory and path.
fn fake_board(body: &str) -> (TempDir, PathBuf) {
    use std::os::unix::fs::PermissionsExt as _;

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("board");
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    (directory, path)
}

/// Returns what one finished query printed, as text.
fn text_of(finished: &crate::spawn::Finished) -> String {
    match finished.stdout() {
        Stdout::Whole(bytes) => String::from_utf8(bytes.clone()).unwrap(),
        Stdout::OverLimit => panic!("over the limit"),
    }
}

#[test]
fn the_board_operation_refuses_a_record_type_holding_a_quote_before_any_process_starts() {
    // A query of one type takes a RecordType, so a type with a quote has no
    // query to run, and no process can start for it.
    assert_eq!(RecordType::new("changes/change'--/v2"), None);
    assert_eq!(RecordType::new("changes/change/v2' OR '1"), None);
    assert_eq!(RecordType::new("Changes/change/v2"), None);
    assert_eq!(RecordType::new("changes/v2"), None);
    assert!(RecordType::new("changes/change/v2").is_some());
}

#[test]
fn each_query_names_its_board_and_has_a_fixed_argument_vector() {
    let (_directory, board) = fake_board(r#"printf '%s|' "$@""#);
    let queries = [
        BoardQuery::OfType(RecordType::new("changes/change/v2").unwrap()),
        BoardQuery::Log {
            path: BoardPath::new("/workflow-graphs/small-flow").unwrap(),
            at: Commit::new("07dee52642e50bb3f69169d5cafff3e30de876b2"),
            every: false,
        },
    ];

    let finished = run_all(
        &Program::new(&board),
        &BoardAt::Directory("/boards/home".into()),
        &queries,
        BoardLimits::new().start(),
        &Cancel::new(),
    );

    let printed: Vec<String> = finished
        .iter()
        .map(|each| text_of(each.as_ref().unwrap()))
        .collect();
    assert_eq!(
        printed,
        [
            "-C|/boards/home|query|SELECT logical, type, status, code, body FROM records WHERE type = 'changes/change/v2' ORDER BY logical|--all|--json|--no-input|",
            "-C|/boards/home|log|/workflow-graphs/small-flow|--at|07dee52642e50bb3f69169d5cafff3e30de876b2|--limit|1|--json|--no-input|",
        ]
    );
    let personal = run_all(
        &Program::new(&board),
        &BoardAt::Personal,
        &[BoardQuery::Graphs],
        BoardLimits::new().start(),
        &Cancel::new(),
    );
    assert!(text_of(personal[0].as_ref().unwrap()).starts_with("--personal|query|"));
}

#[test]
fn the_journeys_tree_names_its_app_and_each_entry_point_as_a_flag_value() {
    let (_directory, board) = fake_board(r#"printf '%s|' "$@""#);
    let query = BoardQuery::JourneysTree {
        app: AppName::new("shelf").unwrap(),
        entries: vec![
            EntryPoint::new("shelf books list").unwrap(),
            EntryPoint::new("/settings").unwrap(),
        ],
    };

    let finished = run_all(
        &Program::new(&board),
        &BoardAt::Personal,
        &[
            query,
            BoardQuery::Get(BoardPath::new("/journeys/shelf/a.md").unwrap()),
        ],
        BoardLimits::new().start(),
        &Cancel::new(),
    );

    let printed: Vec<String> = finished
        .iter()
        .map(|each| text_of(each.as_ref().unwrap()))
        .collect();
    assert_eq!(
        printed,
        [
            "--personal|call|journeys.tree|--app|shelf|--entries|shelf books list|--entries|/settings|--json|--no-input|",
            "--personal|get|/journeys/shelf/a.md|--json|--no-input|",
        ]
    );
}

#[test]
fn the_files_of_a_journey_run_are_read_in_one_get_with_each_path_as_its_own_word() {
    let (_directory, board) = fake_board(r#"printf '%s|' "$@""#);
    let paths = [
        "/suites/journeys-shelf/evidence/r1/a/steps",
        "/suites/journeys-shelf/evidence/r1/a/b c/1.stdout",
    ]
    .map(|text| BoardPath::new(text).unwrap());

    let finished = run_all(
        &Program::new(&board),
        &BoardAt::Personal,
        &[BoardQuery::Files(paths.to_vec())],
        BoardLimits::new().start(),
        &Cancel::new(),
    );

    assert_eq!(
        text_of(finished[0].as_ref().unwrap()),
        "--personal|get|/suites/journeys-shelf/evidence/r1/a/steps|/suites/journeys-shelf/evidence/r1/a/b c/1.stdout|--json|--no-input|"
    );
}

#[test]
fn an_app_or_entry_point_that_could_read_as_a_flag_is_refused() {
    assert_eq!(AppName::new("-x"), None);
    assert_eq!(AppName::new("Shelf"), None);
    assert_eq!(AppName::new(""), None);
    assert_eq!(EntryPoint::new("--all"), None);
    assert_eq!(EntryPoint::new("shelf  books"), None);
    assert_eq!(EntryPoint::new("shelf -x"), None);
    assert!(EntryPoint::new("shelf books list").is_some());
}

#[test]
fn a_path_that_could_read_as_a_flag_is_no_board_path() {
    assert_eq!(BoardPath::new("--all"), None);
    assert_eq!(BoardPath::new("/a\nb"), None);
}

#[test]
fn the_board_operation_cancels_a_query_that_passes_its_deadline() {
    let (_directory, board) = fake_board("sleep 30");
    let started = crate::clock::instant();

    let finished = run_all(
        &Program::new(&board),
        &BoardAt::Personal,
        &[BoardQuery::Graphs],
        BoardLimits::new().time(Duration::from_millis(300)).start(),
        &Cancel::new(),
    );

    assert_eq!(finished[0].as_ref().unwrap().exit(), Exit::TimedOut);
    assert!(crate::clock::elapsed(started) < Duration::from_secs(10));
}

/// Returns one query of each kind. The match fails to compile when a kind is
/// added, so the list below gains it too.
fn every_query() -> Vec<BoardQuery> {
    let path = BoardPath::new("/projects/board.md").unwrap();
    let all = vec![
        BoardQuery::Graphs,
        BoardQuery::OfType(RecordType::new("changes/change/v2").unwrap()),
        BoardQuery::Log {
            path: path.clone(),
            at: None,
            every: true,
        },
        BoardQuery::Projects,
        BoardQuery::Project(path.clone()),
        BoardQuery::JourneysTree {
            app: AppName::new("shelf").unwrap(),
            entries: vec![],
        },
        BoardQuery::Get(path.clone()),
        BoardQuery::Files(vec![path]),
    ];
    for query in &all {
        match query {
            BoardQuery::Graphs
            | BoardQuery::OfType(_)
            | BoardQuery::Log { .. }
            | BoardQuery::Projects
            | BoardQuery::Project(_)
            | BoardQuery::JourneysTree { .. }
            | BoardQuery::Get(_)
            | BoardQuery::Files(_) => {}
        }
    }
    all
}

/// Returns one write of each kind, as [`every_query`] does for the queries.
fn every_write() -> Vec<BoardWrite> {
    let path = |text| BoardPath::new(text).unwrap();
    let all = vec![
        BoardWrite::Answer {
            question: path("/projects/board/questions/ios-in-010"),
            option: OptionId::new("a").unwrap(),
            words: Words::new("Mac only"),
        },
        BoardWrite::SetTasks {
            project: path("/projects/board.md"),
            tasks: vec![path("/tasks/release.md")],
        },
        BoardWrite::Claim {
            task: path("/tasks/release.md"),
            person: Person::new("ana").unwrap(),
        },
    ];
    for write in &all {
        match write {
            BoardWrite::Answer { .. } | BoardWrite::SetTasks { .. } | BoardWrite::Claim { .. } => {}
        }
    }
    all
}

#[test]
fn flightdeck_sends_board_these_commands_and_none_that_starts_approves_moves_or_merges_a_change() {
    let command = |words: Vec<String>| match words.first().map(String::as_str) {
        // The words after these two are a statement or a path.
        Some("query" | "log" | "get") => words[0].clone(),
        _ => words[..2].join(" "),
    };
    let mut commands: Vec<String> = every_query()
        .iter()
        .map(BoardQuery::words)
        .chain(every_write().iter().map(BoardWrite::words))
        .map(command)
        .collect();
    commands.sort();
    commands.dedup();

    assert_eq!(
        commands,
        [
            "call journeys.tree",
            "get",
            "log",
            "plans answer",
            "projects edit",
            "projects list",
            "projects show",
            "query",
            "tasks claim",
        ]
    );
    for removed in [
        "changes start",
        "changes approve",
        "changes next",
        "github merge",
    ] {
        assert!(!commands.iter().any(|sent| sent == removed), "{removed}");
    }
}
