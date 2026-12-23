use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use crumbkit_process::Cancel;

use super::{EvidencePath, ShotName, run, shot};
use crate::journeys::JourneysError;
use crate::journeys::local::{find, root_of};
use crate::spawn::{BoardAt, Program};
use crate::workflows::Board;

const SHELF: &str =
    "/suites/journeys-shelf/evidence/20261222T0300Z-5e1f/a-missing-book-is-named/steps";
const OPEN: &str =
    "/suites/journeys-reading/evidence/20261221T2200Z-0b9c/open-todays-reading/steps";
const MARK: &str = "/suites/journeys-reading/evidence/20261221T2200Z-0b9c/mark-an-entry-read/steps";
const OPEN_JOURNEY: &str = "/journeys/reading/open-todays-reading.md";
const OPEN_STARTED: &str = "2026-12-21T22:01:12Z";

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// The folder of journey runs that the fixtures hold.
fn runs() -> PathBuf {
    fixtures().join("data/journeys")
}

/// The fake board, which logs each run's arguments to `log`.
fn board(log: &Path) -> Board {
    let program = Program::new(fixtures().join("board/fake/board"))
        .env("FAKE_BOARD_LOG", log.to_str().unwrap());
    Board::new(program, BoardAt::Personal)
}

fn evidence(text: &str) -> EvidencePath {
    EvidencePath::new(text).unwrap()
}

fn name(text: &str) -> ShotName {
    ShotName::new(text).unwrap()
}

/// Copies the fixtures' run of open-todays-reading into a new folder of
/// runs, under `<board>/reading/open-todays-reading/<time>`.
fn copied_runs(board: &str) -> (tempfile::TempDir, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let from = runs().join("home/reading/open-todays-reading/20261221T220112Z");
    let folder = root
        .path()
        .join(board)
        .join("reading/open-todays-reading/20261221T220112Z");
    std::fs::create_dir_all(&folder).unwrap();
    for file in ["steps.json", "today.png", "entry.png"] {
        std::fs::copy(from.join(file), folder.join(file)).unwrap();
    }
    (root, folder)
}

#[test]
fn the_steps_record_and_then_every_output_file_are_read_in_two_board_calls() {
    let log = tempfile::NamedTempFile::new().unwrap();

    let read = run(&board(log.path()), &evidence(SHELF), None, &Cancel::new()).unwrap();

    let calls = std::fs::read_to_string(log.path()).unwrap();
    let calls: Vec<&str> = calls.lines().collect();
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert!(calls[0].starts_with(&format!("--personal get {SHELF} --json")));
    assert_eq!(
        calls[1].matches(".stdout").count() + calls[1].matches(".stderr").count(),
        4
    );
    assert_eq!(read.schema, "flightdeck/journey-run/v1");
    assert_eq!(read.journey, "/journeys/shelf/a-missing-book-is-named.md");
    let ids: Vec<&str> = read.steps.iter().map(|step| step.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "list-the-books-on-the-shelf",
            "find-the-book-by-a-word-of-its-title",
            "show-the-book",
            "show-a-book-that-does-not-exist"
        ]
    );
    let failed = &read.steps[3];
    assert_eq!(
        (failed.verdict.as_str(), failed.cause.as_deref()),
        ("fail", Some("product"))
    );
    assert_eq!(failed.commands[0].status, Some(1));
    assert!(
        failed.commands[0]
            .stderr
            .text
            .as_deref()
            .unwrap()
            .contains("shelf::books::not_found")
    );
}

#[test]
fn a_run_names_the_shared_steps_record_of_each_step_and_every_value_it_kept() {
    let log = tempfile::NamedTempFile::new().unwrap();

    let read = run(&board(log.path()), &evidence(SHELF), None, &Cancel::new()).unwrap();

    let sources: Vec<Option<&str>> = read
        .steps
        .iter()
        .map(|step| step.source.as_deref())
        .collect();
    assert_eq!(
        sources,
        [
            Some("/journeys/shelf/steps/find-a-book.md"),
            Some("/journeys/shelf/steps/find-a-book.md"),
            None,
            None
        ]
    );
    let vars: Vec<(&str, &str)> = read
        .vars
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    assert_eq!(vars, [("book", "41"), ("word", "garden")]);
}

#[test]
fn an_output_file_the_board_lacks_is_marked_missing_and_the_other_steps_still_read() {
    let log = tempfile::NamedTempFile::new().unwrap();

    let read = run(&board(log.path()), &evidence(SHELF), None, &Cancel::new()).unwrap();

    let lost = &read.steps[2].commands[0].stdout;
    assert_eq!((lost.text.as_deref(), lost.missing), (None, true));
    assert!(read.steps[0].commands[0].stdout.text.is_some());
    let empty = &read.steps[0].commands[0].stderr;
    assert_eq!((empty.text.as_deref(), empty.missing), (None, false));
    assert!(read.committed > 0);
}

#[test]
fn the_bytes_committed_count_every_output_file_and_each_failed_steps_screenshot_the_board_holds() {
    let log = tempfile::NamedTempFile::new().unwrap();
    let shot = std::fs::metadata(fixtures().join("board/fake/journeys/shots/today-after.png"))
        .unwrap()
        .len();

    let read = run(&board(log.path()), &evidence(MARK), None, &Cancel::new()).unwrap();

    assert_eq!(read.committed, shot);
    let calls = std::fs::read_to_string(log.path()).unwrap();
    let calls: Vec<&str> = calls.lines().collect();
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert!(
        calls[1].contains("/mark-an-entry-read/today-after.png"),
        "{calls:?}"
    );
    assert_eq!(read.kept_here, None);
}

#[test]
fn the_bytes_kept_on_this_mac_count_every_file_of_the_run_folder() {
    let log = tempfile::NamedTempFile::new().unwrap();
    let folder = runs().join("home/reading/open-todays-reading/20261221T220112Z");
    let sizes: u64 = ["steps.json", "today.png", "entry.png"]
        .iter()
        .map(|file| std::fs::metadata(folder.join(file)).unwrap().len())
        .sum();

    let read = run(
        &board(log.path()),
        &evidence(OPEN),
        Some(&runs()),
        &Cancel::new(),
    )
    .unwrap();

    assert_eq!(read.kept_here, Some(sizes));
    assert_eq!(read.committed, 0);
}

#[test]
fn a_link_in_the_run_folder_adds_nothing_to_the_bytes_kept_on_this_mac() {
    let (root, folder) = copied_runs("home");
    let before: u64 = ["steps.json", "today.png", "entry.png"]
        .iter()
        .map(|file| std::fs::metadata(folder.join(file)).unwrap().len())
        .sum();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("big.bin"), vec![0_u8; 4096]).unwrap();
    symlink(outside.path().join("big.bin"), folder.join("big.png")).unwrap();
    let log = tempfile::NamedTempFile::new().unwrap();

    let read = run(
        &board(log.path()),
        &evidence(OPEN),
        Some(root.path()),
        &Cancel::new(),
    )
    .unwrap();

    assert_eq!(read.kept_here, Some(before));
}

#[test]
fn a_steps_record_the_board_does_not_hold_is_not_found() {
    let log = tempfile::NamedTempFile::new().unwrap();
    let gone = evidence("/suites/journeys-shelf/evidence/r1/gone/steps");

    let error = run(&board(log.path()), &gone, None, &Cancel::new()).unwrap_err();

    assert!(
        matches!(&error, JourneysError::NotFound { path } if path == gone.as_str()),
        "{error:?}"
    );
}

#[test]
fn the_run_folder_is_the_one_whose_steps_json_names_the_same_journey_and_start_time() {
    let log = tempfile::NamedTempFile::new().unwrap();

    let read = run(
        &board(log.path()),
        &evidence(OPEN),
        Some(&runs()),
        &Cancel::new(),
    )
    .unwrap();

    let folder = read.folder.as_deref().unwrap();
    assert!(
        folder.ends_with("home/reading/open-todays-reading/20261221T220112Z"),
        "{folder}"
    );
    let froms: Vec<(&str, Option<&str>)> = read
        .steps
        .iter()
        .flat_map(|step| &step.shots)
        .map(|shot| (shot.file.as_str(), shot.from.as_deref()))
        .collect();
    assert_eq!(
        froms,
        [
            ("today.png", Some("this-mac")),
            ("entry.png", Some("this-mac"))
        ]
    );
    assert!(read.steps[2].shots.is_empty());
}

#[test]
fn a_folder_of_the_same_journey_with_another_start_time_is_not_used() {
    let (root, folder) = copied_runs("home");
    let steps = std::fs::read_to_string(folder.join("steps.json")).unwrap();
    std::fs::write(
        folder.join("steps.json"),
        steps.replace(OPEN_STARTED, "2026-12-21T09:00:00Z"),
    )
    .unwrap();

    assert_eq!(find(root.path(), OPEN_JOURNEY, OPEN_STARTED), None);
    assert!(find(root.path(), OPEN_JOURNEY, "2026-12-21T09:00:00Z").is_some());
}

#[test]
fn with_no_run_folder_on_this_mac_the_run_still_reads_and_each_passing_frame_says_why_it_is_empty()
{
    let log = tempfile::NamedTempFile::new().unwrap();
    let empty = tempfile::tempdir().unwrap();

    let read = run(
        &board(log.path()),
        &evidence(OPEN),
        Some(empty.path()),
        &Cancel::new(),
    )
    .unwrap();

    assert_eq!(read.folder, None);
    assert_eq!(read.kept_here, None);
    let shot = &read.steps[0].shots[0];
    assert_eq!(
        (shot.from.as_deref(), shot.why.as_deref()),
        (None, Some("no-folder"))
    );
}

#[test]
fn a_failed_steps_picture_comes_from_the_board_and_a_passing_one_without_a_folder_is_empty() {
    let log = tempfile::NamedTempFile::new().unwrap();
    let board = board(log.path());

    let read = run(&board, &evidence(MARK), Some(&runs()), &Cancel::new()).unwrap();

    let passed = &read.steps[0].shots[0];
    assert_eq!(
        (passed.from.as_deref(), passed.why.as_deref()),
        (None, Some("no-folder"))
    );
    let failed = &read.steps[1].shots[0];
    assert_eq!(failed.from.as_deref(), Some("board"));
    let bytes = shot(
        &board,
        &evidence(MARK),
        &name("today-after.png"),
        None,
        &Cancel::new(),
    )
    .unwrap();
    assert_eq!(
        bytes,
        std::fs::read(fixtures().join("board/fake/journeys/shots/today-after.png")).unwrap()
    );
}

#[test]
fn a_passing_steps_picture_is_served_from_the_run_folder_on_this_mac() {
    let log = tempfile::NamedTempFile::new().unwrap();

    let bytes = shot(
        &board(log.path()),
        &evidence(OPEN),
        &name("entry.png"),
        Some(&runs()),
        &Cancel::new(),
    )
    .unwrap();

    assert_eq!(
        bytes,
        std::fs::read(runs().join("home/reading/open-todays-reading/20261221T220112Z/entry.png"))
            .unwrap()
    );
}

#[test]
fn a_picture_that_neither_the_board_nor_this_mac_holds_is_not_found() {
    let log = tempfile::NamedTempFile::new().unwrap();

    let error = shot(
        &board(log.path()),
        &evidence(OPEN),
        &name("entry.png"),
        None,
        &Cancel::new(),
    )
    .unwrap_err();

    assert!(
        matches!(&error, JourneysError::ShotNotFound { file } if file == "entry.png"),
        "{error:?}"
    );
}

#[test]
fn an_image_name_with_a_parent_segment_is_refused() {
    for text in [
        "../steps.json",
        "../../x.png",
        "a/../b.png",
        "../today.png",
        "..",
        "..png",
    ] {
        assert_eq!(ShotName::new(text), None, "{text}");
    }
    assert!(ShotName::new("today.png").is_some());
}

#[test]
fn an_absolute_image_name_is_refused() {
    for text in ["/etc/x.png", "/Users/x/y.png", "//x.png", "C:\\x.png"] {
        assert_eq!(ShotName::new(text), None, "{text}");
    }
}

#[test]
fn a_file_that_is_not_a_png_is_refused() {
    for text in [
        "steps.json",
        "today.yml",
        "today.PNG",
        "today.png.txt",
        ".png",
        "",
    ] {
        assert_eq!(ShotName::new(text), None, "{text}");
    }
}

#[test]
fn an_image_that_is_a_link_leading_outside_the_run_folder_is_refused() {
    let (root, folder) = copied_runs("home");
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("secret.png"), b"not the run's").unwrap();
    std::fs::remove_file(folder.join("entry.png")).unwrap();
    symlink(outside.path().join("secret.png"), folder.join("entry.png")).unwrap();
    let log = tempfile::NamedTempFile::new().unwrap();

    let found = find(root.path(), OPEN_JOURNEY, OPEN_STARTED).unwrap();
    assert_eq!(found.picture(&name("entry.png")), None);
    assert!(found.picture(&name("today.png")).is_some());
    let error = shot(
        &board(log.path()),
        &evidence(OPEN),
        &name("entry.png"),
        Some(root.path()),
        &Cancel::new(),
    )
    .unwrap_err();
    assert!(
        matches!(error, JourneysError::ShotNotFound { .. }),
        "{error:?}"
    );
}

#[test]
fn a_run_folder_that_is_a_link_leading_outside_the_root_is_skipped() {
    let (outside, _) = copied_runs("elsewhere");
    let root = tempfile::tempdir().unwrap();
    // The board's folder is a link out of the root, and so is a run folder.
    symlink(outside.path().join("elsewhere"), root.path().join("home")).unwrap();
    let journey = root.path().join("other/reading/open-todays-reading");
    std::fs::create_dir_all(&journey).unwrap();
    symlink(
        outside
            .path()
            .join("elsewhere/reading/open-todays-reading/20261221T220112Z"),
        journey.join("20261221T220112Z"),
    )
    .unwrap();

    assert_eq!(find(root.path(), OPEN_JOURNEY, OPEN_STARTED), None);
}

#[test]
fn an_evidence_path_outside_an_apps_evidence_folder_is_no_evidence_path() {
    for text in [
        "/suites/journeys-x/evidence/../../a.png",
        "/suites/journeys-shelf/evidence/r1/../steps",
        "/suites/journeys-shelf/evidence/r1/./steps",
        "/suites/journeys-shelf/runs/r1/case/steps",
        "/suites/other/evidence/r1/case/steps",
        "/suites/journeys-shelf/evidence/r1/case/1.stdout",
        "/suites/journeys-shelf/evidence/r1/case/deeper/steps",
        "/repos/x/steps",
        "suites/journeys-shelf/evidence/r1/case/steps",
    ] {
        assert_eq!(EvidencePath::new(text), None, "{text}");
    }
    assert!(EvidencePath::new(SHELF).is_some());
}

#[test]
fn the_runs_folder_is_under_the_data_home_or_else_under_home() {
    assert_eq!(
        root_of(Some(Path::new("/data")), Some(Path::new("/home/ana"))),
        Some(PathBuf::from("/data/journeys"))
    );
    assert_eq!(
        root_of(Some(Path::new("data")), Some(Path::new("/home/ana"))),
        Some(PathBuf::from("/home/ana/.local/share/journeys"))
    );
    assert_eq!(root_of(None, Some(Path::new("home"))), None);
}

#[test]
fn a_shot_line_without_a_file_says_the_run_took_no_picture() {
    let step: super::wire::StepRecord = serde_json::from_value(serde_json::json!({
        "id": "open-the-page",
        "verdict": "blocked",
        "checks": [{"line": "shot: today", "ok": null, "missing": "/tmp/run/today.png"}]
    }))
    .unwrap();

    let shots = super::shots_of(&step, None);

    assert_eq!(shots[0].file, "today.png");
    assert_eq!(shots[0].why.as_deref(), Some("not-taken"));
}

#[test]
fn a_folder_that_lacks_a_passing_steps_picture_says_so() {
    let (root, folder) = copied_runs("home");
    std::fs::remove_file(folder.join("entry.png")).unwrap();
    let log = tempfile::NamedTempFile::new().unwrap();

    let read = run(
        &board(log.path()),
        &evidence(OPEN),
        Some(root.path()),
        &Cancel::new(),
    )
    .unwrap();

    let shot = &read.steps[1].shots[0];
    assert_eq!(
        (shot.from.as_deref(), shot.why.as_deref()),
        (None, Some("not-in-folder"))
    );
}
