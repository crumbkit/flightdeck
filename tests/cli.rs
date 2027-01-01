//! Consolidated CLI integration tests for flightdeck: structural CLI and
//! skill checks, shell completion, skills management, closed-stdout handling,
//! and usage.jsonl recording/privacy.

#![cfg(test)]
#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use clap::CommandFactory as _;
use crumbkit_flightdeck::{Cli, TOOL};
use serde_json::Value;

fn flightdeck(home: &Path, args: &[&str], extra: &[(&str, &str)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_flightdeck"));
    command
        .args(args)
        .current_dir(home)
        .env_clear()
        .env("HOME", home)
        .env("XDG_STATE_HOME", home.join("state"))
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_DATA_HOME", home.join("data"))
        .env("XDG_CACHE_HOME", home.join("cache"))
        .stdin(Stdio::null());
    for (name, value) in extra {
        command.env(name, value);
    }
    command.output().unwrap()
}

fn text(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn json(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap()
}

// --- Structural CLI & skill conventions ---

#[test]
fn cli_conventions_and_embedded_skill_pass() {
    crumbkit_test::check_cli(&Cli::command(), &TOOL);
    crumbkit_test::check_skill(&Cli::command(), include_str!("../skill/SKILL.md"));
}

// --- Shell completion ---

#[test]
fn completion_print_writes_a_fish_registration_that_runs_flightdeck() {
    let home = tempfile::tempdir().unwrap();
    let output = flightdeck(
        home.path(),
        &["completion", "print", "--shell", "fish"],
        &[],
    );
    assert_eq!(output.status.code(), Some(0));
    let script = text(&output);
    assert!(script.contains("COMPLETE=fish"), "{script}");
    assert!(script.contains("flightdeck"), "{script}");
    assert!(!home.path().join("config/fish").exists());
}

#[test]
fn the_complete_variable_makes_flightdeck_print_a_fish_registration() {
    let home = tempfile::tempdir().unwrap();
    let output = flightdeck(home.path(), &[], &[("COMPLETE", "fish")]);
    assert_eq!(output.status.code(), Some(0));
    let script = text(&output);
    assert!(script.contains("complete"), "{script}");
    assert!(script.contains("COMPLETE=fish"), "{script}");
}

#[test]
fn a_completion_request_completes_the_names_of_flightdeck_commands() {
    let home = tempfile::tempdir().unwrap();
    let output = flightdeck(
        home.path(),
        &["--", "flightdeck", "com"],
        &[("COMPLETE", "fish"), ("_CLAP_COMPLETE_INDEX", "1")],
    );
    assert_eq!(output.status.code(), Some(0));
    assert!(text(&output).contains("completion"), "{}", text(&output));
}

// --- Skills ---

#[test]
fn skills_install_check_and_print_work() {
    let home = tempfile::tempdir().unwrap();
    fs::create_dir_all(home.path().join(".agents").join("skills")).unwrap();

    let missing = flightdeck(home.path(), &["skills", "check", "--json"], &[]);
    assert_eq!(missing.status.code(), Some(1));
    assert_eq!(json(&missing)["data"][0]["state"], "missing");

    let install = flightdeck(home.path(), &["skills", "install", "--json"], &[]);
    assert_eq!(install.status.code(), Some(0));
    assert_eq!(json(&install)["data"][0]["state"], "written");

    let ok = flightdeck(home.path(), &["skills", "check"], &[]);
    assert_eq!(ok.status.code(), Some(0));
    assert_eq!(text(&ok), "");

    let printed = flightdeck(home.path(), &["skills", "print"], &[]);
    assert_eq!(printed.status.code(), Some(0));
    assert_eq!(text(&printed), include_str!("../skill/SKILL.md"));
}

// --- Closed stdout ---

#[test]
fn a_closed_standard_output_stops_a_command_without_a_panic_or_a_message() {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);

    let output = Command::new(env!("CARGO_BIN_EXE_flightdeck"))
        .env("FLIGHTDECK_USAGE_LOG", "off")
        .args(["commands", "list", "--json", "--full"])
        .stdin(Stdio::null())
        .stdout(writer)
        .stderr(Stdio::piped())
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
}

// --- Usage log recording & privacy ---

fn usage_log(home: &Path) -> PathBuf {
    home.join("state").join("flightdeck").join("usage.jsonl")
}

#[test]
fn usage_log_records_runs_respects_off_switch_and_never_leaks_planted_values() {
    let home = tempfile::tempdir().unwrap();

    let off = flightdeck(
        home.path(),
        &["schemas", "list"],
        &[("FLIGHTDECK_USAGE_LOG", "off")],
    );
    assert!(off.status.success());
    assert!(!usage_log(home.path()).exists());

    let ok = flightdeck(home.path(), &["schemas", "list"], &[]);
    assert!(ok.status.success());

    let bad = flightdeck(
        home.path(),
        &["open", "PLANTED_TOOL", "--no-such-flag"],
        &[
            ("FLIGHTDECK_PORT", "PLANTED_PORT"),
            ("FLIGHTDECK_PROGRAM", "PLANTED_PROGRAM"),
        ],
    );
    assert_eq!(bad.status.code(), Some(2));

    let raw = fs::read_to_string(usage_log(home.path())).unwrap();
    assert!(!raw.contains("PLANTED"), "usage log leaked a value: {raw}");
    let lines: Vec<Value> = raw
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0]["command"], "schemas list");
    assert_eq!(lines[0]["exit"], 0);
    assert_eq!(lines[1]["exit"], 2);
}
