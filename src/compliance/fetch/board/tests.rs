use std::path::{Path, PathBuf};
use std::time::Duration;

use tempfile::TempDir;

use super::{report, settle};
use crate::compliance::config::{Config, RepositoryName, Source};
use crate::compliance::fetch::{BOARD_FAILED, FetchState, Place, Sources};
use crate::spawn::{Program, ReportLimits};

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

/// The board source of owner/home.
fn source() -> Source {
    Config::parse(
        "schema = \"flightdeck/compliance-config/v1\"\ntitle = \"Compliance\"\n[imposed]\nname = \"controls\"\nfrom = \"owner/controls\"\n[[repositories]]\nname = \"owner/home\"\nsource = { kind = \"board\", board = \"home\" }\n",
    )
    .unwrap()
    .repositories
    .remove(0)
    .source
    .unwrap()
}

/// Seeds an old report for owner/home in `reports` and fetches it with
/// `board` within `limits`.
fn fetch(
    reports: &Path,
    board: &Path,
    limits: ReportLimits,
) -> Result<super::FetchRow, super::Failed> {
    let name = RepositoryName::parse("owner/home").unwrap();
    std::fs::create_dir_all(reports.join("owner")).unwrap();
    std::fs::write(reports.join("owner/home.json"), "old report\n").unwrap();
    let program = Program::new(board);
    report(
        &Place::new(reports, &name),
        &name,
        &source(),
        &Sources {
            base: reports,
            gh: None,
            board: Some(&program),
            host_digest: Some("here"),
        },
        "2026-12-02T06:00:00Z",
        limits,
    )
}

#[test]
fn a_board_report_that_outlasts_its_time_limit_fails_with_board_failed_and_keeps_the_old_report() {
    let (_bin, board) = fake_board("sleep 5; printf '{\"$type\":\"rules/report/v2\"}'");
    let reports = tempfile::tempdir().unwrap();

    let failed = fetch(
        reports.path(),
        &board,
        ReportLimits::new().time(Duration::from_millis(200)),
    )
    .unwrap_err();

    assert_eq!(failed.code, BOARD_FAILED.as_str());
    assert_eq!(
        std::fs::read_to_string(reports.path().join("owner/home.json")).unwrap(),
        "old report\n"
    );
    let record = std::fs::read_to_string(reports.path().join("owner/home.fetch.json")).unwrap();
    assert!(
        record.contains("flightdeck::compliance::board_failed"),
        "{record}"
    );
}

#[test]
fn a_board_report_within_its_time_limit_replaces_the_old_report() {
    let (_bin, board) = fake_board("printf '{\"$type\":\"rules/report/v2\"}'");
    let reports = tempfile::tempdir().unwrap();

    let row = fetch(
        reports.path(),
        &board,
        ReportLimits::new().time(Duration::from_secs(30)),
    )
    .unwrap();

    assert_eq!(row.state, FetchState::Reported);
    assert_eq!(
        std::fs::read_to_string(reports.path().join("owner/home.json")).unwrap(),
        "{\"$type\":\"rules/report/v2\"}"
    );
}

/// A writer that fails, as a full or read-only disk would.
fn failing_write(_dir: &Path, path: &Path, _bytes: &[u8]) -> Result<(), super::Failed> {
    Err(super::Failed::new(
        crate::compliance::fetch::WRITE_FAILED,
        format!("{}: no space left", path.display()),
    ))
}

#[test]
fn a_read_report_whose_record_cannot_be_written_removes_an_old_refused_record() {
    let reports = tempfile::tempdir().unwrap();
    let name = RepositoryName::parse("owner/home").unwrap();
    let place = Place::new(reports.path(), &name);
    std::fs::create_dir_all(reports.path().join("owner")).unwrap();
    std::fs::write(reports.path().join("owner/home.json"), "new report\n").unwrap();
    std::fs::write(
        reports.path().join("owner/home.fetch.json"),
        "{\"code\": \"board::query::timeout\"}\n",
    )
    .unwrap();

    settle(&place, b"{}\n", failing_write).unwrap();

    assert!(!reports.path().join("owner/home.fetch.json").exists());
    assert_eq!(
        std::fs::read_to_string(reports.path().join("owner/home.json")).unwrap(),
        "new report\n"
    );
}

#[test]
fn a_read_report_whose_record_is_written_replaces_an_old_refused_record() {
    let reports = tempfile::tempdir().unwrap();
    let name = RepositoryName::parse("owner/home").unwrap();
    let place = Place::new(reports.path(), &name);
    std::fs::create_dir_all(reports.path().join("owner")).unwrap();
    std::fs::write(
        reports.path().join("owner/home.fetch.json"),
        "{\"code\": \"board::query::timeout\"}\n",
    )
    .unwrap();

    settle(&place, b"{}\n", crate::compliance::fetch::write_file).unwrap();

    assert_eq!(
        std::fs::read_to_string(reports.path().join("owner/home.fetch.json")).unwrap(),
        "{}\n"
    );
}
