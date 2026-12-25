use std::path::Path;

use crumbkit_process::Cancel;
use starmap::Env as _;

use super::{Action, ActionReply, act};
use crate::environment::Environment;
use crate::projects::ProjectsError;
use crate::spawn::{BoardAt, Person, Program};
use crate::workflows::Board;

/// Runs `action` against the fake board in the fixtures, whose claims name
/// `person`, and returns the result and the lines the fake board logged,
/// one per run.
fn pressed(
    action: &str,
    person: Option<Person>,
) -> (Result<ActionReply, ProjectsError>, Vec<String>) {
    let directory = tempfile::tempdir().unwrap();
    let log = directory.path().join("runs");
    let program =
        Program::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/board/fake/board"))
            .env("FAKE_BOARD_LOG", log.as_os_str());
    let board = Board::new(program, BoardAt::Personal).person(person);
    let action: Action = serde_json::from_str(action).unwrap();
    let result = act(&board, &action, &Cancel::new());
    let lines = std::fs::read_to_string(&log)
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect();
    (result, lines)
}

#[test]
fn remove_from_project_reads_the_root_tasks_and_sets_every_other_one() {
    let (result, lines) = pressed(
        r#"{"action":"remove_task","project":"/projects/board.md","task":"/tasks/session-budget.md"}"#,
        None,
    );

    let reply = result.unwrap();
    assert_eq!(
        lines,
        [
            "--personal projects show --path /projects/board.md --json --no-input",
            "--personal projects edit --path /projects/board.md --tasks /tasks/board-010-release.md --tasks /tasks/autosync.md --tasks /repos/notes-shared/tasks/tidy-the-plugin-index.md --json --no-input",
        ]
    );
    assert!(reply.steps[0].ok, "{:?}", reply.steps);
}

#[test]
fn remove_from_project_refuses_a_task_the_project_does_not_list_and_writes_nothing() {
    let (result, lines) = pressed(
        r#"{"action":"remove_task","project":"/projects/board.md","task":"/tasks/board-010-plan.md"}"#,
        None,
    );

    assert!(
        matches!(result, Err(ProjectsError::Action { reason }) if reason.contains("no such root task")),
        "{result:?}"
    );
    assert_eq!(
        lines,
        ["--personal projects show --path /projects/board.md --json --no-input"]
    );
}

#[test]
fn claim_it_names_the_person_flightdeck_runs_as() {
    let (result, lines) = pressed(
        r#"{"action":"claim","task":"/tasks/board-010-plan.md"}"#,
        Person::new("ana"),
    );

    let reply = result.unwrap();
    assert_eq!(
        lines,
        ["--personal tasks claim --path /tasks/board-010-plan.md --person=ana --json --no-input"]
    );
    assert!(reply.steps[0].ok, "{:?}", reply.steps);
}

#[test]
fn claim_it_with_no_person_is_refused_before_board_starts() {
    let (result, lines) = pressed(
        r#"{"action":"claim","task":"/tasks/board-010-plan.md"}"#,
        None,
    );

    assert!(
        matches!(result, Err(ProjectsError::Action { reason }) if reason.contains("USER")),
        "{result:?}"
    );
    assert!(lines.is_empty(), "{lines:?}");
}

#[test]
fn claim_it_names_the_person_in_username_when_user_is_unset() {
    let environment = Environment::from_vars([("USERNAME".into(), "bo".into())]).unwrap();

    let (result, lines) = pressed(
        r#"{"action":"claim","task":"/tasks/board-010-plan.md"}"#,
        environment.person(),
    );

    assert!(result.unwrap().steps[0].ok);
    assert_eq!(
        lines,
        ["--personal tasks claim --path /tasks/board-010-plan.md --person=bo --json --no-input"]
    );
}
