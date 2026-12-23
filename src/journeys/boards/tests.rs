use std::path::PathBuf;

use super::{BoardName, Boards, Unnamed, list};
use crate::spawn::BoardAt;

/// Returns a known boards file holding `json`, in a folder of its own.
fn config(json: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("config.json");
    std::fs::write(&file, json).unwrap();
    (dir, file)
}

/// Returns each board's name, folder and whether it is the start board.
fn rows(boards: &Boards) -> Vec<(&str, Option<&str>, bool)> {
    boards
        .boards
        .iter()
        .map(|each| (each.name.as_str(), each.folder.as_deref(), each.start))
        .collect()
}

// RUST-10: the folders here are Unix paths, such as /b/harbour, which are not
// absolute on Windows. It misses Windows paths; a test with drive-letter folders
// replaces it when flightdeck reads known boards on Windows.
#[cfg(unix)]
#[test]
fn the_known_boards_file_is_found_where_board_reads_it() {
    use std::path::Path;

    use super::config_of;

    let home = Path::new("/home/ana");
    assert_eq!(
        config_of(Some(Path::new("/xdg")), Some(home)),
        Some(PathBuf::from("/xdg/board/config.json"))
    );
    assert_eq!(
        config_of(Some(Path::new("relative")), Some(home)),
        Some(PathBuf::from("/home/ana/.config/board/config.json"))
    );
    assert_eq!(config_of(None, Some(Path::new("relative"))), None);
}

// RUST-10: the folders here are Unix paths, such as /b/harbour, which are not
// absolute on Windows. It misses Windows paths; a test with drive-letter folders
// replaces it when flightdeck reads known boards on Windows.
#[cfg(unix)]
#[test]
fn each_listed_board_is_named_by_its_folder_and_the_personal_board_by_its_key() {
    let (_dir, file) = config(
        r#"{"boards": ["/home/ana/Code/board", "/home/ana/Code/board/harbour", "/Volumes/Archive/notes-board"],
            "personal": "/home/ana/Code/board", "day_start": "07:00"}"#,
    );
    let start = BoardAt::Directory("/home/ana/Code/board/harbour".into());

    let boards = list(Some(&file), &start, Some(std::path::Path::new("/home/ana")));

    assert_eq!(
        rows(&boards),
        [
            ("harbour", Some("~/Code/board/harbour"), true),
            ("personal", Some("~/Code/board"), false),
            ("notes-board", Some("/Volumes/Archive/notes-board"), false),
        ]
    );
    assert_eq!(boards.config, None);
    let personal = BoardName::find(&boards, "personal").unwrap();
    assert_eq!(
        personal.at(),
        &BoardAt::Directory("/home/ana/Code/board".into())
    );
    assert!(!personal.is_start());
}

// RUST-10: the folders here are Unix paths, such as /b/harbour, which are not
// absolute on Windows. It misses Windows paths; a test with drive-letter folders
// replaces it when flightdeck reads known boards on Windows.
#[cfg(unix)]
#[test]
fn a_start_board_the_file_does_not_name_is_listed_first_by_its_folder() {
    let (_dir, file) = config(r#"{"boards": ["/b/harbour"]}"#);

    let elsewhere = list(Some(&file), &BoardAt::Directory("/w/scratch".into()), None);
    assert_eq!(
        rows(&elsewhere),
        [
            ("scratch", Some("/w/scratch"), true),
            ("harbour", Some("/b/harbour"), false)
        ]
    );

    let personal = list(Some(&file), &BoardAt::Personal, None);
    assert_eq!(
        rows(&personal),
        [
            ("personal", None, true),
            ("harbour", Some("/b/harbour"), false)
        ]
    );
    assert_eq!(
        BoardName::find(&personal, "personal").unwrap().at(),
        &BoardAt::Personal
    );
}

#[test]
fn a_relative_folder_is_read_against_the_files_folder() {
    let (dir, file) = config(r#"{"boards": ["boards/harbour"]}"#);

    let boards = list(Some(&file), &BoardAt::Personal, None);

    let harbour = BoardName::find(&boards, "harbour").unwrap();
    assert_eq!(
        harbour.at(),
        &BoardAt::Directory(dir.path().join("boards/harbour"))
    );
}

#[test]
fn an_unreadable_or_malformed_file_lists_only_the_start_board_and_says_why() {
    for json in [
        "{\"boards\": 7}",
        "not json",
        &format!("[{}]", "1,".repeat(40_000)),
    ] {
        let (_dir, file) = config(json);

        let boards = list(Some(&file), &BoardAt::Personal, None);

        assert_eq!(rows(&boards), [("personal", None, true)], "{json:.20}");
        assert!(boards.config.is_some(), "{json:.20}");
    }
    let dir = tempfile::tempdir().unwrap();
    let missing = list(
        Some(&dir.path().join("config.json")),
        &BoardAt::Personal,
        None,
    );
    assert_eq!(rows(&missing), [("personal", None, true)]);
    assert_eq!(missing.config, None);
}

// RUST-10: the folders here are Unix paths, such as /b/harbour, which are not
// absolute on Windows. It misses Windows paths; a test with drive-letter folders
// replaces it when flightdeck reads known boards on Windows.
#[cfg(unix)]
#[test]
fn two_folders_that_share_a_name_are_both_listed_and_the_name_is_refused() {
    let (_dir, file) = config(r#"{"boards": ["/a/notes", "/b/notes", "/a/notes"]}"#);

    let boards = list(Some(&file), &BoardAt::Personal, None);

    assert_eq!(
        rows(&boards),
        [
            ("personal", None, true),
            ("notes", Some("/a/notes"), false),
            ("notes", Some("/b/notes"), false),
        ]
    );
    assert_eq!(BoardName::find(&boards, "notes"), Err(Unnamed::Ambiguous));
}

#[test]
fn only_a_listed_name_spelled_exactly_finds_a_board() {
    let (_dir, file) = config(r#"{"boards": ["/b/harbour"], "personal": "/b"}"#);
    let boards = list(Some(&file), &BoardAt::Personal, None);

    for name in [
        "/etc",
        "..",
        "../other",
        "harbour/..",
        "harbour/",
        "HARBOUR",
        "",
        " harbour",
        "b",
    ] {
        assert_eq!(
            BoardName::find(&boards, name),
            Err(Unnamed::Unknown),
            "{name:?}"
        );
    }
    assert_eq!(
        BoardName::find(&boards, "harbour").unwrap().as_str(),
        "harbour"
    );
}

#[test]
fn a_folder_that_is_not_on_this_mac_is_missing() {
    let dir = tempfile::tempdir().unwrap();
    let json = serde_json::json!({"boards": [dir.path(), "/no/such/archive"]}).to_string();
    let (_config, file) = config(&json);
    let boards = list(Some(&file), &BoardAt::Personal, None);

    assert!(BoardName::find(&boards, "archive").unwrap().missing());
    let here = dir.path().file_name().unwrap().to_str().unwrap();
    assert!(!BoardName::find(&boards, here).unwrap().missing());
    assert!(!BoardName::find(&boards, "personal").unwrap().missing());
}
