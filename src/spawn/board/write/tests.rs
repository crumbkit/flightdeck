use std::path::PathBuf;
use std::time::Duration;

use crumbkit_process::Cancel;
use tempfile::TempDir;

use super::{BoardWrite, OptionId, Person, Words, run_write};
use crate::spawn::{BoardAt, BoardPath, Exit, Program, Stdout};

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

fn path(text: &str) -> BoardPath {
    BoardPath::new(text).unwrap()
}

#[test]
fn a_write_joins_free_text_to_its_flag_so_text_that_starts_with_a_dash_stays_a_value() {
    let (_directory, board) = fake_board(r#"printf '%s|' "$@""#);
    let write = BoardWrite::Answer {
        question: path("/projects/board/questions/typed-refs-plan"),
        option: OptionId::new("a").unwrap(),
        words: Words::new("--yes, and keep the plan"),
    };

    let finished = run_write(
        &Program::new(&board),
        &BoardAt::Directory("/boards/home".into()),
        &write,
        Duration::from_secs(10),
        &Cancel::new(),
    )
    .unwrap();

    let Stdout::Whole(bytes) = finished.stdout() else {
        panic!("over the limit");
    };
    assert_eq!(
        String::from_utf8_lossy(bytes),
        "-C|/boards/home|plans|answer|--path|/projects/board/questions/typed-refs-plan|--option|a|--words=--yes, and keep the plan|--json|--no-input|"
    );
}

#[test]
fn an_option_id_and_free_text_refuse_what_no_argument_should_hold() {
    assert_eq!(OptionId::new(""), None);
    assert_eq!(OptionId::new("a b"), None);
    assert_eq!(OptionId::new("--all"), None);
    assert_eq!(OptionId::new(&"a".repeat(65)), None);
    assert_eq!(Words::new("  "), None);
    assert_eq!(Words::new("a\0b"), None);
    assert!(Words::new("Mac only, as the frame check says").is_some());
}

#[test]
fn every_write_names_its_paths_after_the_flags_the_page_shows() {
    let words = |write: BoardWrite| write.words().join(" ");

    assert_eq!(
        words(BoardWrite::SetTasks {
            project: path("/projects/board.md"),
            tasks: vec![path("/tasks/a.md"), path("/repos/notes-shared/tasks/b.md")],
        }),
        "projects edit --path /projects/board.md --tasks /tasks/a.md --tasks /repos/notes-shared/tasks/b.md"
    );
    assert_eq!(
        words(BoardWrite::Claim {
            task: path("/tasks/release.md"),
            person: Person::new("--ana").unwrap(),
        }),
        "tasks claim --path /tasks/release.md --person=--ana"
    );
}

#[test]
fn a_project_left_with_no_root_task_gets_tasks_none_which_no_path_can_be() {
    let write = BoardWrite::SetTasks {
        project: path("/projects/board.md"),
        tasks: Vec::new(),
    };

    assert_eq!(
        write.words().join(" "),
        "projects edit --path /projects/board.md --tasks none"
    );
}

#[test]
fn a_person_refuses_what_no_owner_name_should_hold() {
    assert_eq!(Person::new(""), None);
    assert_eq!(Person::new(" "), None);
    assert_eq!(Person::new("a\0b"), None);
    assert_eq!(Person::new("a\nb"), None);
    assert_eq!(Person::new(&"a".repeat(65)), None);
    assert!(Person::new("ana").is_some());
}

#[test]
fn the_write_operation_cancels_a_write_that_passes_its_time() {
    let (_directory, board) = fake_board("sleep 30");
    let started = crate::clock::instant();

    let finished = run_write(
        &Program::new(&board),
        &BoardAt::Personal,
        &BoardWrite::Claim {
            task: path("/tasks/release.md"),
            person: Person::new("ana").unwrap(),
        },
        Duration::from_millis(300),
        &Cancel::new(),
    )
    .unwrap();

    assert_eq!(finished.exit(), Exit::TimedOut);
    assert!(crate::clock::elapsed(started) < Duration::from_secs(10));
}
