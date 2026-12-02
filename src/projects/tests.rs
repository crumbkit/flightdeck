use std::path::{Path, PathBuf};

use crumbkit_process::Cancel;

use super::{
    Action, BoardMount, ChangeCounts, NameError, ProjectName, ProjectShow, ProjectsError, Section,
    ShowCounts, act, list, show, show_headline,
};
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

/// Shows the project `name` of the fake board.
fn shown(name: &str) -> ProjectShow {
    show(
        &board(&[]),
        &BoardMount::root(),
        &ProjectName::new(name).unwrap(),
        &Cancel::new(),
    )
    .unwrap()
}

#[test]
fn projects_list_groups_projects_by_realm_and_puts_each_child_under_its_parent() {
    let listed = list(&board(&[]), &Cancel::new()).unwrap();

    let rows: Vec<(&str, &str, usize)> = listed
        .rows
        .iter()
        .map(|row| (row.realm.as_str(), row.name.as_str(), row.depth))
        .collect();
    // Realms by path; below each project its children, the most recently
    // active first.
    assert_eq!(
        rows,
        [
            ("/projects/crumbverse.md", "crumbverse", 0),
            ("/projects/crumbverse.md", "board", 1),
            ("/projects/crumbverse.md", "projects-plugin", 2),
            ("/projects/crumbverse.md", "flightdeck", 1),
            ("/projects/crumbverse.md", "multiverse", 1),
            ("/projects/crumbverse.md", "deadband", 1),
            ("/projects/crumbverse.md", "shelf", 1),
            ("/projects/home.md", "home", 0),
            ("/projects/home.md", "dotfiles", 1),
            ("/projects/home.md", "notes-sync", 1),
            ("/projects/home.md", "old-blog", 1),
            ("/team/projects/reading-group.md", "reading-group", 0),
            ("/team/projects/reading-group.md", "weekly-list", 1),
        ]
    );
    assert_eq!(listed.summary.boards, ["/", "/team"]);
    assert_eq!(
        listed.rows[1].repositories,
        [
            "crumbkit/board",
            "crumbkit/board-app",
            "crumbkit/homebrew-tap"
        ]
    );
}

#[test]
fn the_list_headline_counts_what_waits_on_the_owner_from_the_reply() {
    let listed = list(&board(&[]), &Cancel::new()).unwrap();

    // board 2, projects-plugin 1, flightdeck 2 and weekly-list 1 questions;
    // board has the one change ready to land.
    assert_eq!(listed.summary.questions, 6);
    assert_eq!(listed.summary.landing, Some(1));
    assert_eq!(listed.summary.waiting, 4);
    assert_eq!(
        listed.summary.headline,
        "4 projects wait on you: 6 questions to answer and 1 change ready to land"
    );
    assert_eq!(listed.summary.statuses["paused"], 1);
    assert_eq!(listed.summary.statuses["dropped"], 1);
}

#[test]
fn projects_show_keeps_every_section_and_an_unavailable_one_keeps_its_code() {
    let flightdeck = shown("flightdeck");

    assert_eq!(
        flightdeck.changes.unavailable(),
        Some("projects::changes::unlinked")
    );
    assert_eq!(
        flightdeck.questions.unavailable(),
        Some("plans::open::timeout")
    );
    assert_eq!(
        flightdeck.workspaces.unavailable(),
        Some("projects::workspaces::unlinked")
    );
    assert_eq!(flightdeck.tasks.items().map(<[_]>::len), Some(10));
    assert_eq!(
        flightdeck.headline,
        "flightdeck has 2 questions for you and 9 open tasks; Board cannot list its changes yet"
    );
    let text = flightdeck.to_string();
    assert!(
        text.contains("changes: not available (projects::changes::unlinked)"),
        "{text}"
    );
    assert!(
        text.contains("questions: not available (plans::open::timeout)"),
        "{text}"
    );
}

#[test]
fn a_repository_that_no_mount_names_has_no_checkout_and_open_changes_count_by_repository() {
    let board = shown("board");
    let Section::Items(repos) = &board.repos else {
        panic!("no repositories");
    };

    let counts: Vec<(&str, usize, Option<usize>)> = repos
        .iter()
        .map(|repo| {
            (
                repo.repository.remote.as_str(),
                repo.repository.mounts.len(),
                repo.open_changes,
            )
        })
        .collect();
    assert_eq!(
        counts,
        [
            ("crumbkit/board", 1, Some(5)),
            ("crumbkit/board-app", 1, Some(1)),
            ("crumbkit/homebrew-tap", 0, Some(0)),
        ]
    );
    assert!(
        board
            .to_string()
            .contains("crumbkit/homebrew-tap: no checkout on this Mac")
    );
    let flightdeck = shown("flightdeck");
    let Section::Items(repos) = &flightdeck.repos else {
        panic!("no repositories");
    };
    assert_eq!(repos[1].open_changes, None);
}

#[test]
fn a_missing_task_stays_in_the_tree_as_a_row_that_cannot_be_read() {
    let board = shown("board");
    let tasks = board.tasks.items().unwrap();

    let missing: Vec<&str> = tasks
        .iter()
        .filter(|task| task.missing)
        .map(|task| task.path.as_str())
        .collect();
    assert_eq!(
        missing,
        ["/repos/notes-shared/tasks/tidy-the-plugin-index.md"]
    );
    assert!(
        board
            .to_string()
            .contains("not readable: /repos/notes-shared/tasks/tidy-the-plugin-index.md (missing)")
    );
}

#[test]
fn the_show_headline_takes_each_count_from_the_reply() {
    let counts = |questions, landing: Option<usize>, tasks_open| ShowCounts {
        tasks_open,
        tasks_done: 0,
        questions,
        decisions: 0,
        changes: landing.map(|landing| ChangeCounts { open: 4, landing }),
    };

    assert_eq!(
        show_headline("board", &counts(2, Some(1), 14)),
        "board has 2 questions for you, 1 change ready to land and 14 open tasks"
    );
    assert_eq!(
        show_headline("deadband", &counts(0, Some(0), 1)),
        "deadband has 1 open task"
    );
    assert_eq!(
        show_headline("flightdeck", &counts(1, None, 9)),
        "flightdeck has 1 question for you and 9 open tasks; Board cannot list its changes yet"
    );
    assert_eq!(
        shown("board").headline,
        "board has 2 questions for you, 1 change ready to land and 12 open tasks"
    );
}

#[test]
fn a_project_in_a_nested_board_is_read_through_its_mount() {
    let weekly = show(
        &board(&[]),
        &BoardMount::new("/team").unwrap(),
        &ProjectName::new("weekly-list").unwrap(),
        &Cancel::new(),
    )
    .unwrap();

    assert_eq!(weekly.project.path, "/team/projects/weekly-list.md");
    assert_eq!(weekly.project.board, "/team");
}

#[test]
fn a_name_that_is_not_a_slug_or_a_mount_that_is_not_one_is_refused() {
    for name in ["Board", "-rf", "a--b", "a/b", "", "a_b"] {
        assert_eq!(ProjectName::new(name), Err(NameError::Name), "{name}");
    }
    for mount in ["team", "/team/", "/Team", "/../x", "//x"] {
        assert_eq!(BoardMount::new(mount), Err(NameError::Mount), "{mount}");
    }
    assert_eq!(
        BoardMount::new("/team")
            .unwrap()
            .project(&ProjectName::new("weekly-list").unwrap()),
        "/team/projects/weekly-list.md"
    );
}

#[test]
fn a_board_without_the_projects_plugin_and_a_name_with_no_project_say_so() {
    let missing = list(
        &board(&[("FAKE_BOARD_PROJECTS", "missing")]),
        &Cancel::new(),
    );
    let unknown = show(
        &board(&[]),
        &BoardMount::root(),
        &ProjectName::new("no-such-project").unwrap(),
        &Cancel::new(),
    );

    assert!(
        matches!(missing, Err(ProjectsError::NoPlugin { .. })),
        "{missing:?}"
    );
    assert!(
        matches!(&unknown, Err(ProjectsError::NotFound { path }) if path == "/projects/no-such-project.md"),
        "{unknown:?}"
    );
}

/// Runs `action` against the fake board with a log, and returns the reply
/// and the lines the fake board logged.
fn acted(action: &str, vars: &[(&str, &str)]) -> (super::ActionReply, Vec<String>) {
    let directory = tempfile::tempdir().unwrap();
    let log = directory.path().join("runs");
    let mut all = vec![("FAKE_BOARD_LOG", log.to_str().unwrap())];
    all.extend_from_slice(vars);
    let action: Action = serde_json::from_str(action).unwrap();
    let reply = act(&board(&all), &action, &Cancel::new()).unwrap();
    let lines = std::fs::read_to_string(&log)
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect();
    (reply, lines)
}

#[test]
fn an_answer_whose_option_approves_a_change_is_followed_by_changes_approve_and_writes_no_decision()
{
    let (reply, lines) = acted(
        r#"{"action":"answer","question":"/projects/board/questions/typed-refs-plan","option":"a","words":"Approved","approves":"/changes/a-task-names-its-records-in-a-typed-refs-list"}"#,
        &[],
    );

    assert_eq!(
        lines,
        [
            "--personal get /projects/board/questions/typed-refs-plan --json --no-input",
            "--personal plans answer --path /projects/board/questions/typed-refs-plan --option a --words=Approved --json --no-input",
            "--personal changes approve --path /changes/a-task-names-its-records-in-a-typed-refs-list --json --no-input",
        ]
    );
    // The read of the question and the two writes are every command that
    // ran: no decision is written.
    assert!(reply.steps.iter().all(|step| step.ok));
}

#[test]
fn a_refused_answer_runs_no_approval_and_names_boards_code() {
    let (reply, lines) = acted(
        r#"{"action":"answer","question":"/projects/board/questions/typed-refs-plan","option":"a","approves":"/changes/a-task-names-its-records-in-a-typed-refs-list"}"#,
        &[("FAKE_BOARD_REFUSE", "board::put::stale")],
    );

    // The read of the question, then the refused answer, and no approval.
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(reply.steps.len(), 1);
    assert!(!reply.steps[0].ok);
    assert_eq!(reply.steps[0].code.as_deref(), Some("board::put::stale"));
}

#[test]
fn the_remove_button_runs_projects_edit_with_remove_task_and_the_tasks_path() {
    let (reply, lines) = acted(
        r#"{"action":"remove_task","project":"/projects/board.md","task":"/repos/notes-shared/tasks/tidy-the-plugin-index.md"}"#,
        &[],
    );

    assert_eq!(
        reply.steps[0].argv.join(" "),
        "board projects edit --path /projects/board.md --remove-task /repos/notes-shared/tasks/tidy-the-plugin-index.md"
    );
    assert_eq!(lines.len(), 1);
}

#[test]
fn an_action_with_a_path_that_could_read_as_a_flag_is_refused_before_board_runs() {
    let directory = tempfile::tempdir().unwrap();
    let log = directory.path().join("runs");
    let board = board(&[("FAKE_BOARD_LOG", log.to_str().unwrap())]);

    for body in [
        r#"{"action":"claim","task":"--all"}"#,
        r#"{"action":"answer","question":"/q","option":"--yes"}"#,
        r#"{"action":"start_change","mount":"/repos/board","task":"/tasks/x.md","title":" "}"#,
        r#"{"action":"open_checkout","checkout":"/no/such/checkout"}"#,
    ] {
        let action: Action = serde_json::from_str(body).unwrap();

        let refused = act(&board, &action, &Cancel::new());

        assert!(
            matches!(refused, Err(ProjectsError::Action { .. })),
            "{body}: {refused:?}"
        );
    }
    assert!(!log.exists());
}
