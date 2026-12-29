//! `flightdeck projects list` and `flightdeck projects show` against the
//! fake board in `tests/fixtures/board/fake`. The text and JSON each prints
//! are held in golden files under `tests/golden/projects/`, which
//! `SNAPSHOTS=overwrite cargo test` rewrites, and the page's routes send the
//! same JSON.

#![cfg(test)]
#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]
#![cfg(unix)]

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
        "board has 2 questions for you and 12 open tasks"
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

#[test]
fn projects_list_text_prints_one_screen_in_realm_order_and_json_keeps_every_row() {
    // 25 realms of one project each. A project has no problem to put first.
    let listed: Value = serde_json::from_slice(
        &std::fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/board/fake/projects/list.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let projects: Vec<Value> = (1..=25)
        .map(|number| {
            let mut project = listed["data"]["output"]["projects"][0].clone();
            let path = format!("/projects/realm-{number:02}.md");
            project["name"] = Value::from(format!("realm-{number:02}"));
            project["path"] = Value::from(path.clone());
            project["realm"] = Value::from(path);
            project
        })
        .collect();
    let mut answer = listed.clone();
    answer["data"]["output"]["projects"] = Value::from(projects);
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("list.json");
    std::fs::write(&file, answer.to_string()).unwrap();
    let vars = [("FAKE_BOARD_PROJECTS_LIST", file.to_str().unwrap())];
    let run = |args: &[&str]| flightdeck_with(&fake_board(), args, &vars);

    let text = run(&["projects", "list"]);
    let json = run(&["projects", "list", "--json"]);
    let all = run(&["projects", "list", "--all"]);
    let limited = run(&["projects", "list", "--limit", "2"]);

    assert_exit(&text, 0);
    let stdout = String::from_utf8_lossy(&text.stdout);
    let names: Vec<&str> = stdout
        .lines()
        .skip(2)
        .map(|line| line.split(' ').next().unwrap())
        .collect();
    assert_eq!(names.len(), 18, "{stdout}");
    assert_eq!((names[0], names[17]), ("realm-01", "realm-18"), "{stdout}");
    assert!(
        String::from_utf8_lossy(&text.stderr)
            .starts_with("18 of 25 projects; `flightdeck projects list --all` prints every one"),
        "{}",
        String::from_utf8_lossy(&text.stderr)
    );
    assert_exit(&json, 0);
    let document: Value = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(document["data"].as_array().unwrap().len(), 25);
    assert_eq!(document["total"], 25);
    assert_eq!(document["truncated"], false);
    assert_exit(&all, 0);
    assert_eq!(String::from_utf8_lossy(&all.stdout).lines().count(), 27);
    assert_exit(&limited, 0);
    let limited = String::from_utf8_lossy(&limited.stdout);
    assert_eq!(
        limited.lines().nth(2).unwrap().split(' ').next(),
        Some("realm-01"),
        "{limited}"
    );
}
