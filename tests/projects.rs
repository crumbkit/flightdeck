//! `flightdeck projects list` and `flightdeck projects show` against the
//! fake board in `tests/fixtures/board/fake`. The text and JSON each prints
//! are held in golden files under `tests/golden/projects/`, which
//! `SNAPSHOTS=overwrite cargo test` rewrites, and the page's routes send the
//! same JSON.

#![cfg(test)]
#![cfg(unix)]
#![expect(
    clippy::disallowed_methods,
    reason = "the test starts the flightdeck binary"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::Value;

/// Returns the path of the fake board.
fn fake_board() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/board/fake/board")
}

/// Runs flightdeck with `args`, `FLIGHTDECK_BOARD_PROGRAM` naming `board`
/// and the variables `vars`, and returns what it printed.
fn flightdeck_with(board: &Path, args: &[&str], vars: &[(&str, &str)]) -> Output {
    let state = tempfile::tempdir().unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_flightdeck"));
    command
        .args(args)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("XDG_STATE_HOME", state.path())
        .env("FLIGHTDECK_BOARD_PROGRAM", board)
        .stdin(Stdio::null());
    for (name, value) in vars {
        command.env(name, value);
    }
    command.output().unwrap()
}

/// Runs flightdeck with `args` against the fake board.
fn flightdeck(args: &[&str]) -> Output {
    flightdeck_with(&fake_board(), args, &[])
}

/// Compares `actual` with the golden file `name`, or rewrites the file when
/// `SNAPSHOTS=overwrite` is set.
fn golden(name: &str, actual: &[u8]) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden/projects")
        .join(name);
    if std::env::var_os("SNAPSHOTS").is_some_and(|value| value == "overwrite") {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let expected = std::fs::read(&path).unwrap_or_default();
    assert_eq!(
        String::from_utf8_lossy(actual),
        String::from_utf8_lossy(&expected),
        "{} differs; run SNAPSHOTS=overwrite cargo test to rewrite it",
        path.display()
    );
}

/// Fails the test with standard error when the exit code is not `expected`.
fn assert_exit(output: &Output, expected: i32) {
    assert_eq!(
        output.status.code(),
        Some(expected),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn projects_list_prints_each_project_by_realm_with_what_waits_on_the_owner() {
    let output = flightdeck(&["projects", "list"]);

    assert_exit(&output, 0);
    golden("list.txt", &output.stdout);
}

#[test]
fn projects_list_json_full_prints_the_document_the_projects_page_reads() {
    let output = flightdeck(&["projects", "list", "--json", "--full"]);

    assert_exit(&output, 0);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(document["schema"], "flightdeck/projects-list/v1");
    assert_eq!(document["summary"]["projects"], 13);
    assert_eq!(document["data"][2]["name"], "projects-plugin");
    assert_eq!(document["data"][2]["depth"], 2);
    golden("list.json", &output.stdout);
}

#[test]
fn projects_show_prints_every_section_and_the_code_of_one_board_cannot_fill() {
    let board = flightdeck(&["projects", "show", "board", "--json"]);
    let flightdeck_json = flightdeck(&["projects", "show", "flightdeck", "--json"]);
    let text = flightdeck(&["projects", "show", "flightdeck"]);

    assert_exit(&board, 0);
    let document: Value = serde_json::from_slice(&board.stdout).unwrap();
    assert_eq!(document["schema"], "flightdeck/projects-show/v1");
    assert_eq!(
        document["data"]["headline"],
        "board has 2 questions for you, 1 change ready to land and 12 open tasks"
    );
    golden("show-board.json", &board.stdout);
    assert_exit(&flightdeck_json, 0);
    golden("show-flightdeck.json", &flightdeck_json.stdout);
    assert_exit(&text, 0);
    golden("show-flightdeck.txt", &text.stdout);
}

#[test]
fn projects_show_mount_reads_a_project_of_a_nested_board() {
    let directory = tempfile::tempdir().unwrap();
    let log = directory.path().join("runs");

    let output = flightdeck_with(
        &fake_board(),
        &[
            "projects",
            "show",
            "weekly-list",
            "--mount",
            "/team",
            "--json",
        ],
        &[("FAKE_BOARD_LOG", log.to_str().unwrap())],
    );

    assert_exit(&output, 0);
    let runs = std::fs::read_to_string(&log).unwrap();
    assert_eq!(
        runs,
        "--personal projects show --path /team/projects/weekly-list.md --json --no-input\n"
    );
}

#[test]
fn projects_show_of_an_unknown_name_fails_with_not_found_and_names_the_list() {
    let output = flightdeck(&["projects", "show", "no-such-project", "--json"]);

    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(failure["code"], "flightdeck::projects::not_found");
    assert_eq!(failure["recovery"]["call"], "flightdeck projects list");
}

#[test]
fn projects_show_refuses_a_name_that_is_not_a_slug_before_board_runs() {
    let directory = tempfile::tempdir().unwrap();
    let log = directory.path().join("runs");

    let output = flightdeck_with(
        &fake_board(),
        &["projects", "show", "Board"],
        &[("FAKE_BOARD_LOG", log.to_str().unwrap())],
    );

    assert_exit(&output, 2);
    assert!(!log.exists());
}

#[test]
fn a_board_without_the_projects_plugin_fails_with_a_code_that_says_so() {
    let output = flightdeck_with(
        &fake_board(),
        &["projects", "list", "--json"],
        &[("FAKE_BOARD_PROJECTS", "missing")],
    );

    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(failure["code"], "flightdeck::projects::no_plugin");
    assert_eq!(failure["fields"]["board_code"], "board::cli::usage");
}

#[test]
fn a_missing_board_fails_with_board_not_found() {
    let output = flightdeck_with(
        Path::new("/no/such/board"),
        &["projects", "list", "--json"],
        &[],
    );

    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(failure["code"], "flightdeck::board::not_found");
}

#[path = "support/contract.rs"]
mod contract;

/// Reads the fake board's document `name` from `tests/fixtures/board/fake/projects`.
fn fake_document(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/board/fake/projects")
        .join(name);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

/// The fields the fake documents print that the Board build does not print,
/// with everything below each. Every other field the fake prints, the build
/// prints with the same type. The test fails when the build starts printing
/// one of these, so the list shrinks as Board fills them.
///
/// The change counts wait for changes to name their project, as the
/// owner's answer on the projects plugin's order of work says. The others
/// are fields the signed project artboards show that the projects plugin's
/// first release leaves out; the fakes keep them until the owner decides
/// whether Board adds them or the pages go without them.
const KNOWN_GAPS: &[&str] = &[
    // Until changes name their project. Board leaves the whole changes
    // section unavailable, so the test cannot reach its items; among them
    // the fake's `changes[].task`, the task a change was started for, is a
    // field Board does not print, which the Selected task panel reads.
    // Once Board fills the section, the test reports it as a departure and
    // `show.data.output.changes[].task` joins this list.
    "list.data.output.projects[].counts.changes",
    "show.data.output.counts.changes",
    // Shown by the signed artboards; the projects plugin does not print them.
    "list.data.output.projects[].counts.tasks_done",
    "list.data.output.projects[].counts.tasks_open",
    "list.data.output.projects[].paused_reason",
    "list.data.output.projects[].repos",
    "show.data.output.answers",
    "show.data.output.children[].questions",
    "show.data.output.children[].tasks_open",
    "show.data.output.decisions[].by",
    "show.data.output.repositories[].mounts",
    "show.data.output.tasks[].claimed_by",
    "show.data.output.tasks[].due",
    "show.data.output.tasks[].summary",
    "show.data.output.workspaces",
];

/// Whether the departure `departure`, `<field>: <what>`, is at the gap
/// `gap` or below it.
fn within(departure: &str, gap: &str) -> bool {
    let field = departure
        .split_once(": ")
        .map_or(departure, |(field, _)| field);
    field == gap || field.starts_with(&format!("{gap}.")) || field.starts_with(&format!("{gap}[]"))
}

#[test]
#[ignore = "needs BOARD_BIN set to a Board build; run with --ignored"]
fn the_fake_projects_documents_have_the_fields_and_types_a_real_board_prints() {
    let Some(bin) = contract::board_bin() else {
        eprintln!(
            "skipped: set {} to a Board build to run the contract test",
            contract::BOARD_BIN
        );
        return;
    };
    let scratch = contract::Scratch::new(bin);
    let (mut fake, mut real) = (contract::Shapes::new(), contract::Shapes::new());

    contract::shape(&fake_document("list.json"), "list", &mut fake);
    contract::shape(
        &scratch.board_json(&["projects", "list", "--json", "--no-input"]),
        "list",
        &mut real,
    );
    for name in [
        "board.json",
        "flightdeck.json",
        "flightdeck_first.json",
        "team_weekly-list.json",
        "home.json",
    ] {
        contract::shape(&fake_document(name), "show", &mut fake);
    }
    for project in ["/projects/tool.md", "/projects/home.md", "/projects/old.md"] {
        let shown = scratch.board_json(&[
            "projects",
            "show",
            "--path",
            project,
            "--json",
            "--no-input",
        ]);
        contract::shape(&shown, "show", &mut real);
    }

    let departures = contract::departures(&fake, &real);
    let unexplained: Vec<&String> = departures
        .iter()
        .filter(|departure| !KNOWN_GAPS.iter().any(|gap| within(departure, gap)))
        .collect();
    let closed: Vec<&&str> = KNOWN_GAPS
        .iter()
        .filter(|gap| !departures.iter().any(|departure| within(departure, gap)))
        .collect();
    assert!(
        unexplained.is_empty() && closed.is_empty(),
        "the fake documents depart from Board:\n{}\nknown gaps Board now closes: {closed:?}",
        unexplained
            .iter()
            .map(|each| format!("  {each}"))
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
#[ignore = "needs BOARD_BIN set to a Board build; run with --ignored"]
fn flightdeck_reads_a_real_boards_projects_list_and_show() {
    let Some(bin) = contract::board_bin() else {
        eprintln!(
            "skipped: set {} to a Board build to run the contract test",
            contract::BOARD_BIN
        );
        return;
    };
    let scratch = contract::Scratch::new(bin);
    let flightdeck = Path::new(env!("CARGO_BIN_EXE_flightdeck"));
    let vars = [
        ("FLIGHTDECK_BOARD_PROGRAM", scratch.bin()),
        ("FLIGHTDECK_BOARD", &scratch.board()),
    ];

    let list = scratch.run(flightdeck, &["projects", "list", "--json", "--full"], &vars);
    let show = scratch.run(flightdeck, &["projects", "show", "tool", "--json"], &vars);

    assert_exit(&list, 0);
    let list: Value = serde_json::from_slice(&list.stdout).unwrap();
    let names: Vec<&str> = list["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["home", "tool", "old"]);
    assert_eq!(list["data"][2]["status"], "paused");
    assert_eq!(list["summary"]["questions"], 2);
    assert_exit(&show, 0);
    let shown: Value = serde_json::from_slice(&show.stdout).unwrap();
    let data = &shown["data"];
    assert_eq!(data["project"]["ancestors"][0]["name"], "home");
    assert_eq!(data["repos"][0]["remote"], "crumbkit/tool");
    let tasks: Vec<(&str, bool)> = data["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|task| {
            (
                task["path"].as_str().unwrap(),
                task["missing"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        tasks,
        [
            ("/tasks/release.md", false),
            ("/tasks/installer.md", false),
            ("/tasks/gone.md", true)
        ]
    );
    assert_eq!(data["children"][0]["name"], "old");
    assert_eq!(data["questions"][0]["options"][1]["id"], "b");
    assert_eq!(
        data["questions"][1]["options"][0]["approves"],
        "/changes/tool-ships/plans/r1.md"
    );
    assert_eq!(data["decisions"][0]["decision"], "Ship a plugin");
    assert_eq!(data["records"][0]["path"], "/projects/tool/notes.md");
    assert_eq!(data["counts"]["tasks_open"], 1);
    assert_eq!(data["counts"]["tasks_done"], 1);
    assert_eq!(
        data["changes"]["unavailable"],
        "projects::changes::unlinked"
    );
    assert_eq!(
        data["headline"],
        "tool has 2 questions for you and 1 open task; Board cannot list its changes yet"
    );
}
