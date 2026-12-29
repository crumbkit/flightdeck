//! The projects pages against a real Board: the pinned build that
//! `scripts/install-test-tools.sh` installs, or the one that `BOARD_BIN`
//! names, on a scratch board with its own home. One test compares the fake
//! board's documents with what the build prints; the others read the board
//! with flightdeck's commands and press each button that writes, as the
//! page's route does.

#![cfg(test)]
#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]
#![cfg(unix)]

use std::path::Path;
use std::process::Output;

use crumbkit_flightdeck::projects::{Action, ActionReply, act};
use crumbkit_flightdeck::spawn::{BoardAt, Person, Program};
use crumbkit_flightdeck::workflows::Board;
use crumbkit_process::Cancel;
use serde_json::{Value, json};

#[path = "support/contract.rs"]
mod contract;

/// Fails the test with standard error when the exit code is not `expected`.
fn assert_exit(output: &Output, expected: i32) {
    assert_eq!(
        output.status.code(),
        Some(expected),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Runs `flightdeck` with `args` on the scratch board and returns the JSON
/// document it printed, which must exit 0.
fn flightdeck(scratch: &contract::Scratch, args: &[&str]) -> Value {
    let ran = scratch.run(
        Path::new(env!("CARGO_BIN_EXE_flightdeck")),
        args,
        &[
            ("FLIGHTDECK_BOARD_PROGRAM", scratch.bin()),
            ("FLIGHTDECK_BOARD", &scratch.board()),
        ],
    );
    assert_exit(&ran, 0);
    serde_json::from_slice(&ran.stdout).unwrap()
}

/// Runs the button `action` on the scratch board, as the page's action
/// route does for a flightdeck whose `USER` is bo.
fn press(scratch: &contract::Scratch, action: &Value) -> ActionReply {
    let mut program = Program::new(scratch.bin());
    for (name, value) in scratch.vars() {
        program = program.env(name, value);
    }
    let board = Board::new(program, BoardAt::Directory(scratch.board())).person(Person::new("bo"));
    let action: Action = serde_json::from_value(action.clone()).unwrap();
    act(&board, &action, &Cancel::new()).unwrap()
}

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
/// one of these, so the list shrinks as the gaps close.
const KNOWN_GAPS: &[&str] = &[
    // Board names a row's repositories `repositories`, and flightdeck reads
    // `repos`, so a real list shows no repository. A task of its own reads
    // the field by Board's name.
    "list.data.output.projects[].repos",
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
fn the_fake_projects_documents_have_the_fields_and_types_a_real_board_prints() {
    let scratch = contract::Scratch::new(contract::board_bin());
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
fn flightdeck_reads_a_real_boards_projects_list_and_show() {
    let scratch = contract::Scratch::new(contract::board_bin());

    let list = flightdeck(&scratch, &["projects", "list", "--json", "--full"]);
    let shown = flightdeck(&scratch, &["projects", "show", "tool", "--json"]);

    let names: Vec<&str> = list["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["home", "tool", "old"]);
    assert_eq!(list["data"][2]["status"], "paused");
    assert_eq!(list["summary"]["questions"], 2);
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
    assert_eq!(data["tasks"][0]["claimed_by"], "ana");
    assert_eq!(data["tasks"][0]["due"], "2026-12-24");
    assert_eq!(data["decisions"][0]["decision"], "Ship a plugin");
    assert_eq!(data["decisions"][0]["by"], "ana");
    assert_eq!(data["decisions"][1]["by"], "release-agent");
    assert_eq!(data["answers"][0]["path"], "/projects/tool/answers/lost");
    assert_eq!(data["answers"][0]["question"], "question not found");
    assert_eq!(data["answers"][0]["text"], "Keep the old names");
    let records = data["records"].as_array().unwrap();
    assert!(
        records.contains(&json!({
            "path": "/projects/tool/questions/settled",
            "type": "plans/question/v1",
        })),
        "{records:?}"
    );
    assert_eq!(data["counts"]["tasks_open"], 1);
    assert_eq!(data["counts"]["tasks_done"], 1);
    assert_eq!(
        data["headline"],
        "tool has 2 questions for you and 1 open task"
    );
}

#[test]
fn flightdeck_answers_a_real_boards_question_whose_option_approves_a_plan() {
    let scratch = contract::Scratch::new(contract::board_bin());

    let reply = press(
        &scratch,
        &json!({
            "action": "answer",
            "question": "/projects/tool/questions/plan",
            "option": "yes",
            "words": "--go on, then",
        }),
    );

    let [step] = reply.steps.as_slice() else {
        panic!("{:?}", reply.steps);
    };
    assert!(step.ok, "{step:?}");
    let shown = flightdeck(&scratch, &["projects", "show", "tool", "--json"]);
    let data = &shown["data"];
    let waiting: Vec<&Value> = data["questions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|question| &question["path"])
        .collect();
    assert_eq!(waiting, ["/projects/tool/questions/way"]);
    let answer = data["answers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|answer| answer["path"] == "/projects/tool/answers/plan")
        .unwrap();
    assert_eq!(answer["question"], "Approve the plan?");
    assert_eq!(answer["option"], "yes");
}

/// Presses Remove from project for `task` of the project tool and returns
/// its one step, which must have succeeded.
fn remove(scratch: &contract::Scratch, task: &str) -> Value {
    let reply = press(
        scratch,
        &json!({"action": "remove_task", "project": "/projects/tool.md", "task": task}),
    );
    let [step] = reply.steps.as_slice() else {
        panic!("{:?}", reply.steps);
    };
    assert!(step.ok, "{step:?}");
    serde_json::to_value(step).unwrap()
}

/// Returns the root tasks that the project tool's record lists.
fn root_tasks(scratch: &contract::Scratch) -> Value {
    let shown = scratch.board_json(&[
        "projects",
        "show",
        "--path",
        "/projects/tool.md",
        "--json",
        "--no-input",
    ]);
    shown["data"]["output"]["project"]["tasks"].clone()
}

#[test]
fn flightdeck_removes_a_root_task_from_a_real_boards_project_and_keeps_the_others() {
    let scratch = contract::Scratch::new(contract::board_bin());

    let step = remove(&scratch, "/tasks/gone.md");

    assert_eq!(
        step["argv"],
        json!([
            "board",
            "projects",
            "edit",
            "--path",
            "/projects/tool.md",
            "--tasks",
            "/tasks/release.md"
        ])
    );
    assert_eq!(root_tasks(&scratch), json!(["/tasks/release.md"]));
}

#[test]
fn flightdeck_removes_a_projects_last_root_task_with_tasks_none() {
    let scratch = contract::Scratch::new(contract::board_bin());

    remove(&scratch, "/tasks/gone.md");
    let step = remove(&scratch, "/tasks/release.md");

    assert_eq!(
        step["argv"].as_array().unwrap()[5..],
        [json!("--tasks"), json!("none")]
    );
    assert_eq!(root_tasks(&scratch), json!([]));
}

#[test]
fn flightdeck_claims_a_real_boards_task_for_the_login_name() {
    let scratch = contract::Scratch::new(contract::board_bin());

    let reply = press(
        &scratch,
        &json!({"action": "claim", "task": "/tasks/spare.md"}),
    );

    let [step] = reply.steps.as_slice() else {
        panic!("{:?}", reply.steps);
    };
    assert!(step.ok, "{step:?}");
    let output = step.output.as_ref().unwrap();
    assert_eq!(output["owner"], json!({"person": "bo"}));
    let text = std::fs::read_to_string(scratch.board().join("tasks/spare.md")).unwrap();
    assert!(text.contains("bo"), "{text}");
}
