//! scripts/install-test-tools.sh, run with a stand-in `cargo` first on
//! PATH that records its arguments, so no tool is built, and
//! scripts/canary-revision.sh, run with a stand-in `git` that prints fixed
//! refs. The canary workflow uses both to test flightdeck against the
//! newest release and the main branch of Board and mxv.

#![cfg(test)]
#![cfg(unix)]
#![expect(
    clippy::disallowed_methods,
    reason = "the tests run the scripts with sh, as CI does"
)]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output};

/// The Board commit that the script pins.
const PINNED_BOARD_REV: &str = "2bab7243b92162c1db78d75a53c11fb3ec846924";

/// Runs the script with `vars` and returns the `--rev` that each
/// `cargo install` of `board-cli` was given.
fn board_revisions(vars: &[(&str, &str)]) -> Vec<String> {
    let scratch = tempfile::tempdir().unwrap();
    let bin = scratch.path().join("bin");
    std::fs::create_dir(&bin).unwrap();
    let cargo = bin.join("cargo");
    std::fs::write(
        &cargo,
        "#!/bin/sh\nprintf '%s ' \"$@\" >>\"$CARGO_LOG\"\necho >>\"$CARGO_LOG\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&cargo, std::fs::Permissions::from_mode(0o755)).unwrap();
    let log = scratch.path().join("cargo.log");

    let mut command = Command::new("sh");
    command
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/install-test-tools.sh"))
        .env_clear()
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .env("CARGO_LOG", &log);
    for (name, value) in vars {
        command.env(name, value);
    }
    let output = command.output().unwrap();
    assert!(output.status.success(), "{output:?}");

    std::fs::read_to_string(&log)
        .unwrap()
        .lines()
        .filter(|line| line.split_whitespace().any(|word| word == "board-cli"))
        .map(|line| {
            let words: Vec<&str> = line.split_whitespace().collect();
            let at = words.iter().position(|word| *word == "--rev").unwrap();
            words[at + 1].to_owned()
        })
        .collect()
}

#[test]
fn the_script_builds_the_pinned_board_when_board_rev_is_unset() {
    assert_eq!(board_revisions(&[]), [PINNED_BOARD_REV]);
}

#[test]
fn the_script_builds_the_board_commit_that_board_rev_names() {
    let main = "0123456789abcdef0123456789abcdef01234567";
    assert_eq!(board_revisions(&[("BOARD_REV", main)]), [main]);
}

/// What the stand-in `git ls-remote --tags` prints: an annotated tag, whose
/// peeled line names its commit, lightweight tags, and a pre-release tag
/// newer than every release.
const TAGS: &str = "\
1111111111111111111111111111111111111111\trefs/tags/v0.9.0
2222222222222222222222222222222222222222\trefs/tags/v0.10.0
3333333333333333333333333333333333333333\trefs/tags/v0.10.0^{}
4444444444444444444444444444444444444444\trefs/tags/v0.2.0
5555555555555555555555555555555555555555\trefs/tags/v0.11.0-rc.1
";

/// What the stand-in `git ls-remote <url> refs/heads/main` prints.
const MAIN: &str = "6666666666666666666666666666666666666666\trefs/heads/main\n";

/// Runs scripts/canary-revision.sh for `revision` of an example producer,
/// with a stand-in `git` that prints `tags` or `MAIN`.
fn run_canary_revision(revision: &str, tags: &str) -> Output {
    let scratch = tempfile::tempdir().unwrap();
    let bin = scratch.path().join("bin");
    std::fs::create_dir(&bin).unwrap();
    std::fs::write(scratch.path().join("tags"), tags).unwrap();
    std::fs::write(scratch.path().join("main"), MAIN).unwrap();
    let git = bin.join("git");
    std::fs::write(
        &git,
        format!(
            "#!/bin/sh\ncase \"$*\" in\n  'ls-remote --tags https://example.invalid/owner/repo') cat '{0}/tags' ;;\n  'ls-remote https://example.invalid/owner/repo refs/heads/main') cat '{0}/main' ;;\n  *) echo \"unexpected git $*\" >&2; exit 1 ;;\nesac\n",
            scratch.path().display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&git, std::fs::Permissions::from_mode(0o755)).unwrap();

    Command::new("sh")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/canary-revision.sh"))
        .args(["https://example.invalid/owner/repo", revision])
        .env_clear()
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .output()
        .unwrap()
}

/// Returns what scripts/canary-revision.sh printed for `revision` with
/// `TAGS`, which must exit 0.
fn canary_revision(revision: &str) -> String {
    let output = run_canary_revision(revision, TAGS);
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn the_release_revision_is_the_commit_of_the_newest_release_tag() {
    assert_eq!(
        canary_revision("release"),
        "version=v0.10.0\ncommit=3333333333333333333333333333333333333333\n"
    );
}

#[test]
fn the_main_revision_is_the_commit_that_main_names() {
    assert_eq!(
        canary_revision("main"),
        "version=main\ncommit=6666666666666666666666666666666666666666\n"
    );
}

#[test]
fn the_release_revision_fails_when_the_producer_has_only_pre_release_tags() {
    let output = run_canary_revision(
        "release",
        "5555555555555555555555555555555555555555\trefs/tags/v0.11.0-rc.1\n",
    );
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("found no release commit"),
        "{output:?}"
    );
}
