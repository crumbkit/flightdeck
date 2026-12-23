//! End-to-end tests of flightdeck's usage log (crumbkit's KIT-8, KIT-USE-1
//! and KIT-USE-2). Each test runs the built binary with a cleared
//! environment and a state directory of its own, and reads the lines that
//! the runs appended to `flightdeck/usage.jsonl` there.

#![cfg(test)]
#![expect(
    clippy::disallowed_methods,
    reason = "the tests start the flightdeck binary and read the files it writes"
)]
// Only the page test, which runs on Unix, holds the child that serves it.
#![cfg_attr(
    unix,
    expect(
        clippy::disallowed_types,
        reason = "the page test keeps the flightdeck that serves the page as a child and stops it with a signal"
    )
)]

#[cfg(unix)]
#[path = "support/http.rs"]
#[expect(dead_code, reason = "these tests use only part of the shared client")]
mod http;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use clap::CommandFactory as _;
use crumbkit_flightdeck::{Cli, TOOL};
use serde_json::Value;

/// The word that each test plants in a value, so a log that holds it holds
/// a value that the caller typed.
const PLANTED: &str = "PLANTED";

/// The variables that each run of the PLANTED tests sets: a variable that
/// nothing reads, the trace state, a program name that the log refuses
/// because it is not lower case, a malformed trace parent, and each
/// variable that flightdeck itself reads, other than `PATH` and the folders
/// that the tests set. The log copies an environment value into a line on
/// purpose only in three fields: `program`, from a valid
/// `FLIGHTDECK_PROGRAM`, and `trace` and `parent`, from a valid
/// `TRACEPARENT`. Each value here is invalid for those fields or read by no
/// field, so none may reach the log.
const PLANTED_VARIABLES: [(&str, &str); 9] = [
    ("FLIGHTDECK_TEST_UNRELATED", PLANTED),
    ("TRACESTATE", "vendor=PLANTED"),
    ("FLIGHTDECK_PROGRAM", PLANTED),
    ("TRACEPARENT", "00-PLANTED-PLANTED-01"),
    ("FLIGHTDECK_PORT", PLANTED),
    ("FLIGHTDECK_MXV", PLANTED),
    ("FLIGHTDECK_BOARD_PROGRAM", PLANTED),
    ("FLIGHTDECK_BOARD", PLANTED),
    ("BOARD_BIN", PLANTED),
];

/// The folders of one test: the state directory that holds the log, and a
/// home, config, data and cache folder of its own, because some commands,
/// such as `skills install` and `plugin install`, write files there.
struct Dirs {
    root: tempfile::TempDir,
}

impl Dirs {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("home")).unwrap();
        Self { root }
    }

    /// Returns the folder that `XDG_STATE_HOME` names.
    fn state(&self) -> PathBuf {
        self.root.path().join("state")
    }

    /// Returns the path of flightdeck's usage log.
    fn log(&self) -> PathBuf {
        self.state().join("flightdeck").join("usage.jsonl")
    }

    /// Returns the text of flightdeck's usage log.
    fn text(&self) -> String {
        fs::read_to_string(self.log()).unwrap()
    }

    /// Returns each line of flightdeck's usage log, parsed.
    fn lines(&self) -> Vec<Value> {
        self.text()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    /// Returns `command` with a cleared environment and these folders.
    fn apply(&self, mut command: Command) -> Command {
        let home = self.root.path().join("home");
        command
            .env_clear()
            .env("XDG_STATE_HOME", self.state())
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", home.join("config"))
            .env("XDG_DATA_HOME", home.join("data"))
            .env("XDG_CACHE_HOME", home.join("cache"))
            .stdin(Stdio::null());
        command
    }

    /// Returns flightdeck with a cleared environment and these folders.
    fn flightdeck(&self) -> Command {
        self.apply(Command::new(env!("CARGO_BIN_EXE_flightdeck")))
    }
}

/// Runs `command` and returns its output.
fn output(mut command: Command) -> Output {
    command.output().unwrap()
}

#[test]
fn one_run_appends_exactly_one_line() {
    let dirs = Dirs::new();
    let mut command = dirs.flightdeck();
    command.args(["schemas", "list"]);
    assert!(output(command).status.success());
    let lines = dirs.lines();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0]["command"], "schemas list");
    assert_eq!(lines[0]["exit"], 0);
}

#[test]
fn a_command_line_that_parsing_refuses_still_appends_its_line() {
    let dirs = Dirs::new();
    let mut command = dirs.flightdeck();
    command.args(["schemas", "list", "--no-such-flag"]);
    assert_eq!(output(command).status.code(), Some(2));
    let lines = dirs.lines();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0]["exit"], 2);
}

/// One leaf command of flightdeck's tree: its words, the long name of each
/// flag that takes a value, the global flags such as `--fields` included,
/// and the number of its positional arguments.
struct Leaf {
    path: Vec<String>,
    flags: Vec<String>,
    positionals: usize,
}

/// Returns each leaf command of `command`, in the order of the command
/// tree.
fn leaves(command: &mut clap::Command) -> Vec<Leaf> {
    fn walk(command: &clap::Command, path: &mut Vec<String>, leaves: &mut Vec<Leaf>) {
        if command.has_subcommands() {
            for sub in command.get_subcommands() {
                path.push(sub.get_name().to_owned());
                walk(sub, path, leaves);
                path.pop();
            }
            return;
        }
        let flags = command
            .get_arguments()
            .filter(|arg| !arg.is_positional() && arg.get_action().takes_values())
            .filter_map(|arg| arg.get_long().map(|long| format!("--{long}")))
            .collect();
        let positionals = command.get_positionals().count();
        leaves.push(Leaf {
            path: path.clone(),
            flags,
            positionals,
        });
    }
    command.build();
    let mut leaves = Vec::new();
    walk(command, &mut Vec::new(), &mut leaves);
    leaves
}

/// Returns the words that keep `open` from serving: a tool that does not
/// exist, so the run ends before the server starts, and `--no-browser`.
fn without_serving(path: &[String], missing: &Path) -> Vec<String> {
    if path == ["open"] {
        vec![
            missing.to_str().unwrap().to_owned(),
            "--no-browser".to_owned(),
        ]
    } else {
        Vec::new()
    }
}

/// Returns every command line of the PLANTED test: each pair of a leaf
/// command and a flag that takes a value, as `--flag=PLANTED` and as
/// `--flag PLANTED`; each leaf with `PLANTED` in each of its positional
/// arguments; unknown subcommands under the root and under each group; and
/// unknown flag names, alone and with a value.
fn planted_command_lines(missing: &Path) -> Vec<Vec<String>> {
    let leaves = leaves(&mut Cli::command());
    let mut lines = Vec::new();
    for leaf in &leaves {
        let tail = without_serving(&leaf.path, missing);
        for flag in &leaf.flags {
            for spelling in [
                vec![format!("{flag}={PLANTED}")],
                vec![flag.clone(), PLANTED.to_owned()],
            ] {
                lines.push([leaf.path.clone(), spelling, tail.clone()].concat());
            }
        }
        if leaf.positionals > 0 {
            let planted = vec![PLANTED.to_owned(); leaf.positionals];
            lines.push([leaf.path.clone(), planted].concat());
        }
        lines.push(
            [
                leaf.path.clone(),
                vec![format!("--{PLANTED}"), format!("--{PLANTED}-x={PLANTED}")],
                tail,
            ]
            .concat(),
        );
    }
    let groups: std::collections::BTreeSet<Vec<String>> = leaves
        .iter()
        .flat_map(|leaf| (0..leaf.path.len()).map(|end| leaf.path[..end].to_vec()))
        .collect();
    for group in groups {
        lines.push([group, vec![PLANTED.to_owned()]].concat());
    }
    lines
}

#[test]
fn the_planted_command_lines_reach_every_flag_and_positional_of_every_command() {
    let missing = Path::new("/no-such-folder").join(PLANTED);
    let lines = planted_command_lines(&missing);
    let has = |words: &[&str]| {
        lines
            .iter()
            .any(|line| line.iter().map(String::as_str).eq(words.iter().copied()))
    };
    let joined = format!("--fields={PLANTED}");
    for words in [
        &["commands", "list", "--fields", PLANTED][..],
        &["schemas", "show", PLANTED],
        &["open", PLANTED],
        &["projects", "show", "--mount", PLANTED],
        &["self", "runs", "list", "--exclude-program", PLANTED],
        &["self", "figures", "list", "--since", PLANTED],
        &["self", "runs", "export", "--log", PLANTED],
        &["self", PLANTED],
        &[PLANTED],
    ] {
        assert!(has(words), "{words:?} is missing from {lines:?}");
    }
    let open = [
        "open",
        joined.as_str(),
        missing.to_str().unwrap(),
        "--no-browser",
    ];
    assert!(has(&open), "{open:?} is missing from {lines:?}");
}

#[test]
fn no_value_that_the_caller_typed_reaches_the_log() {
    let dirs = Dirs::new();
    let scratch = tempfile::tempdir().unwrap();
    // Each run starts in a folder named PLANTED, and `open` names a tool
    // under it, so a log that held a path would hold the word.
    let folder = scratch.path().join(PLANTED);
    fs::create_dir(&folder).unwrap();
    let missing = folder.join("no-such-tool");
    let lines = planted_command_lines(&missing);
    for words in &lines {
        let mut command = dirs.flightdeck();
        command
            .current_dir(&folder)
            .envs(PLANTED_VARIABLES)
            .args(words);
        output(command);
    }
    let log = dirs.text();
    assert_eq!(log.lines().count(), lines.len(), "{log}");
    assert!(
        !log.contains(PLANTED),
        "the usage log holds a value that the caller typed:\n{log}"
    );
}

#[test]
fn each_self_command_that_reads_the_log_exits_with_0() {
    let dirs = Dirs::new();
    let mut command = dirs.flightdeck();
    command.args(["schemas", "list"]);
    output(command);
    for path in [
        &["self", "usage"][..],
        &["self", "figures", "list"],
        &["self", "runs", "list"],
        &["self", "runs", "export"],
    ] {
        let mut command = dirs.flightdeck();
        command.args(path).args(["--json", "--no-input"]);
        let output = output(command);
        assert!(output.status.success(), "{path:?}: {output:?}");
    }
}

/// Runs flightdeck with `args` and `--json --full`, and returns the rows of
/// the document it prints.
fn rows(dirs: &Dirs, args: &[&str]) -> Vec<Value> {
    let mut command = dirs.flightdeck();
    command.args(args).args(["--json", "--full", "--no-input"]);
    let output = output(command);
    assert!(output.status.success(), "{output:?}");
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    document["data"].as_array().unwrap().clone()
}

#[test]
fn self_figures_list_and_self_runs_list_read_back_the_runs_in_the_log() {
    let dirs = Dirs::new();
    for args in [
        &["schemas", "list"][..],
        &["schemas", "list"],
        &["commands", "list"],
    ] {
        let mut command = dirs.flightdeck();
        command.args(args);
        output(command);
    }
    let figures: Vec<(String, u64)> = rows(&dirs, &["self", "figures", "list"])
        .iter()
        .map(|row| {
            (
                row["command"].as_str().unwrap().to_owned(),
                row["runs"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        figures,
        [
            ("commands list".to_owned(), 1),
            ("schemas list".to_owned(), 2),
        ]
    );
    let runs: Vec<String> = rows(&dirs, &["self", "runs", "list", "--all"])
        .iter()
        .take(3)
        .map(|row| row["command"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(runs, ["schemas list", "schemas list", "commands list"]);
}

#[test]
fn flightdeck_usage_log_off_creates_no_directory() {
    for value in ["off", "OFF", "no"] {
        let dirs = Dirs::new();
        let mut command = dirs.flightdeck();
        command
            .env("FLIGHTDECK_USAGE_LOG", value)
            .args(["schemas", "list"]);
        assert!(output(command).status.success());
        assert!(
            !dirs.state().join("flightdeck").exists(),
            "FLIGHTDECK_USAGE_LOG={value} left a directory"
        );
    }
}

#[test]
fn an_empty_flightdeck_usage_log_and_crumbkit_usage_log_leave_the_log_on() {
    for (name, value) in [
        ("FLIGHTDECK_USAGE_LOG", ""),
        ("FLIGHTDECK_USAGE_LOG", "On"),
        ("CRUMBKIT_USAGE_LOG", "off"),
    ] {
        let dirs = Dirs::new();
        let mut command = dirs.flightdeck();
        command.env(name, value).args(["schemas", "list"]);
        assert!(output(command).status.success());
        assert_eq!(dirs.lines().len(), 1, "{name}={value:?}");
    }
}

#[test]
fn the_help_of_self_usage_names_the_log_file_and_flightdecks_own_variable() {
    let dirs = Dirs::new();
    let mut command = dirs.flightdeck();
    command.args(["self", "usage", "--help"]);
    let output = output(command);
    assert!(output.status.success(), "{output:?}");
    let help = String::from_utf8(output.stdout).unwrap();
    assert!(help.contains("usage.jsonl"), "{help}");
    assert!(help.contains("FLIGHTDECK_USAGE_LOG"), "{help}");
    assert!(!help.to_lowercase().contains("crumbkit"), "{help}");
}

#[test]
fn flightdeck_mounts_each_command_of_crumbkit_at_its_fixed_path() {
    crumbkit_test::check_mounts(&Cli::command(), &TOOL);
}

/// A running `flightdeck open` of the tool `tool`, after its two lines.
#[cfg(unix)]
struct Open {
    child: std::process::Child,
    port: u16,
    token: String,
}

#[cfg(unix)]
impl Open {
    /// Starts `flightdeck open <tool> --no-browser` with `dirs` and the
    /// planted variables in `folder`, reads its two lines and takes the
    /// page's token.
    fn start(dirs: &Dirs, folder: &Path, tool: &Path) -> Self {
        use std::io::BufRead as _;

        let mut command = dirs.flightdeck();
        command
            .current_dir(folder)
            // A planted port would keep the server from starting.
            .envs(
                PLANTED_VARIABLES
                    .into_iter()
                    .filter(|(name, _)| *name != "FLIGHTDECK_PORT"),
            )
            .arg("open")
            .arg(tool)
            .arg("--no-browser")
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        let mut child = command.spawn().unwrap();
        let mut stderr = std::io::BufReader::new(child.stderr.take().unwrap());
        let mut read_line = || {
            let mut line = String::new();
            stderr.read_line(&mut line).unwrap();
            line.trim_end_matches('\n').to_owned()
        };
        // crumbkit-usage warns about the planted FLIGHTDECK_PROGRAM before
        // `open` prints its two lines.
        let warning = read_line();
        assert!(
            warning.starts_with("warning: FLIGHTDECK_PROGRAM was ignored"),
            "{warning}"
        );
        let lines = [read_line(), read_line()];
        let port = lines[0]
            .strip_prefix("http://127.0.0.1:")
            .and_then(|rest| rest.split_once(' '))
            .unwrap_or_else(|| panic!("no address first in {lines:?}"))
            .0
            .parse()
            .unwrap();
        let page = lines[1]
            .strip_prefix("Open ")
            .and_then(|rest| rest.split_once(" in a browser."))
            .unwrap_or_else(|| panic!("no opener page in {lines:?}"))
            .0;
        let token = http::exchange(port, &http::launch_code(&fs::read_to_string(page).unwrap()));
        Self { child, port, token }
    }

    /// Stops flightdeck with SIGTERM and returns its exit code.
    fn stop(mut self) -> Option<i32> {
        let pid = rustix::process::Pid::from_child(&self.child);
        rustix::process::kill_process(pid, rustix::process::Signal::TERM).unwrap();
        self.child.wait().unwrap().code()
    }
}

/// Returns the request that runs `command` of the page's model with
/// `PLANTED` in each argument that takes a value, in `folder`. The runner
/// sets crumbkit's own flags, such as `--fields` and `--limit`, itself and
/// refuses a value for one, so the request gives none, and an argument with
/// a list of possible values, such as `--shell`, takes the first.
#[cfg(unix)]
fn planted_request(command: &Value, folder: &Path) -> Value {
    let mut values = serde_json::Map::new();
    for argument in command["arguments"].as_array().unwrap() {
        if !argument["crumbkit_flag"].is_null() {
            continue;
        }
        let name = argument["name"].as_str().unwrap().to_owned();
        let value = argument["possible_values"]
            .as_array()
            .unwrap()
            .first()
            .map_or(PLANTED, |first| first.as_str().unwrap());
        match argument["arity"]["kind"].as_str().unwrap() {
            "one" => {
                values.insert(name, Value::from(value));
            }
            "many" => {
                values.insert(name, Value::from(vec![value]));
            }
            _ => {}
        }
    }
    serde_json::json!({
        "path": command["path"],
        "values": values,
        "directory": folder.to_str().unwrap(),
    })
}

#[cfg(unix)]
#[test]
fn no_value_that_a_request_to_the_page_carries_reaches_the_log() {
    let dirs = Dirs::new();
    let scratch = tempfile::tempdir().unwrap();
    let folder = scratch.path().join(PLANTED);
    fs::create_dir(&folder).unwrap();
    // The page serves flightdeck itself, by a path that holds the word, so
    // each run that the page starts is a flightdeck run that writes its
    // own line to the same log.
    let tool = folder.join("flightdeck");
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_flightdeck"), &tool).unwrap();
    let open = Open::start(&dirs, &folder, &tool);
    let (port, token) = (open.port, open.token.clone());
    let model = http::Call::get(port, "/api/model")
        .bearer(&token)
        .send(port)
        .json();
    let mut started = Vec::new();
    for command in model["tool"]["commands"].as_array().unwrap() {
        let path: Vec<&str> = command["path"]
            .as_array()
            .unwrap()
            .iter()
            .map(|word| word.as_str().unwrap())
            .collect();
        // A run of `open` would serve a page of its own until stopped.
        if path == ["open"] {
            continue;
        }
        let request = planted_request(command, &folder);
        let mut lines = http::Call::post(port, "/api/runs", &request.to_string())
            .bearer(&token)
            .stream(port);
        assert_eq!(lines.reply.status, 200, "the runner refused {request}");
        assert_eq!(lines.next_event().unwrap()["event"], "started");
        let rest = lines.rest();
        assert_eq!(rest.last().unwrap()["event"], "ended", "{rest:?}");
        started.push(path.join(" "));
    }
    // The page asks for the choices of `schemas show`'s ID in the planted
    // folder, which runs `schemas list` there.
    let choices = serde_json::json!({
        "source": ["schemas", "list"],
        "target": ["schemas", "show"],
        "argument": "<ID>",
        "directory": folder.to_str().unwrap(),
    });
    let reply = http::Call::post(port, "/api/choices", &choices.to_string())
        .bearer(&token)
        .send(port);
    assert_eq!(
        reply.status,
        200,
        "{}",
        String::from_utf8_lossy(&reply.body)
    );
    started.push("schemas list".to_owned());
    assert_eq!(open.stop(), Some(0));

    let log = dirs.text();
    assert!(
        !log.contains(PLANTED),
        "the usage log holds a value that the caller typed:\n{log}"
    );
    let commands: Vec<String> = dirs
        .lines()
        .iter()
        .map(|line| line["command"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        started.len(),
        model["tool"]["commands"].as_array().unwrap().len(),
        "every command but open, and the choices' source: {started:?}"
    );
    for command in started.iter().chain(&["open".to_owned()]) {
        let runs = started
            .iter()
            .filter(|other| *other == command)
            .count()
            .max(1);
        assert!(
            commands.iter().filter(|other| *other == command).count() >= runs,
            "the log holds no line for each run of {command}: {commands:?}"
        );
    }
}
