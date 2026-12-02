use std::path::PathBuf;

use tempfile::TempDir;

use super::{ReportLimits, run_report};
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

/// Runs the report of `/` on the board at `/boards/home` with `board` and
/// `limits`.
fn report(board: &PathBuf, limits: ReportLimits) -> crate::spawn::Finished {
    run_report(
        &Program::new(board),
        &BoardAt::Directory("/boards/home".into()),
        &BoardPath::new("/").unwrap(),
        limits,
    )
    .unwrap()
}

#[test]
fn a_report_runs_rules_report_on_the_board_with_nothing_after_the_path_and_reads_no_input() {
    let (_directory, board) =
        fake_board(r#"printf '%s|' "$@"; printf 'stdin=%s' "$(cat | wc -c | tr -d ' ')""#);

    let finished = report(&board, ReportLimits::new());

    assert_eq!(finished.exit(), Exit::Code(0));
    let Stdout::Whole(bytes) = finished.stdout() else {
        panic!("over the limit");
    };
    assert_eq!(
        String::from_utf8_lossy(bytes),
        "-C|/boards/home|rules|report|--path|/|stdin=0"
    );
}

#[test]
fn a_report_over_its_stdout_limit_reads_over_limit() {
    let (_directory, board) = fake_board("printf '0123456789'");

    let finished = report(&board, ReportLimits::new().stdout(4));

    assert!(matches!(finished.stdout(), Stdout::OverLimit));
}

#[test]
fn a_report_that_outlasts_its_time_limit_reads_timed_out() {
    let (_directory, board) = fake_board("sleep 5");

    let finished = report(
        &board,
        ReportLimits::new().time(std::time::Duration::from_millis(200)),
    );

    assert_eq!(finished.exit(), Exit::TimedOut);
}
