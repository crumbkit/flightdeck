use std::path::Path;

use super::{Journeys, Known, path_of};
use crate::server::reply::Reply;
use crate::spawn::{BoardAt, Program};
use crate::workflows::Board;

/// Returns the routes of the fake board, which logs each run to `log`.
fn routes(log: &Path) -> Journeys {
    routes_on(log, BoardAt::Personal, Known::default())
}

/// Returns the routes of the fake board started on `start`, which may
/// read the boards `known` names and logs each run to `log`.
fn routes_on(log: &Path, start: BoardAt, known: Known) -> Journeys {
    let program =
        Program::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/board/fake/board"))
            .env("FAKE_BOARD_LOG", log.to_str().unwrap());
    Journeys::new(Board::new(program, start), None, None, known)
}

/// The five routes, each with a query that would read the board.
const QUERIES: [(&str, &str); 5] = [
    ("boards", ""),
    ("tree", ""),
    (
        "record",
        "path=%2Fjourneys%2Fshelf%2Fa-missing-book-is-named.md",
    ),
    (
        "run",
        "evidence=%2Fsuites%2Fjourneys-reading%2Fevidence%2Fr1%2Fcase%2Fsteps",
    ),
    (
        "shot",
        "evidence=%2Fsuites%2Fjourneys-reading%2Fevidence%2Fr1%2Fcase%2Fsteps&file=today.png",
    ),
];

/// Answers the route `route` with `query`.
fn answer(routes: &Journeys, route: &str, query: &str) -> Reply {
    let query = Some(query);
    match route {
        "boards" => routes.boards(query),
        "tree" => routes.tree(query),
        "record" => routes.record(query),
        "run" => routes.run(query),
        _ => routes.shot(query),
    }
}

/// Returns a known boards file that holds `json`, in its own folder.
fn known(json: &serde_json::Value) -> (tempfile::TempDir, Known) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("config.json");
    std::fs::write(&file, json.to_string()).unwrap();
    (
        dir,
        Known {
            file: Some(file),
            home: None,
        },
    )
}

/// Returns the lines the fake board logged.
fn logged(log: &Path) -> Vec<String> {
    std::fs::read_to_string(log)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

/// Returns the JSON body of a reply, or the failure document's.
fn body(reply: &Reply) -> serde_json::Value {
    match reply {
        Reply::Json(body) => serde_json::from_slice(body).unwrap(),
        Reply::Failure { document, .. } => serde_json::from_slice(document).unwrap(),
        _ => serde_json::Value::Null,
    }
}

#[test]
fn a_crafted_board_value_runs_nothing_and_is_refused_as_unknown() {
    let boards = tempfile::tempdir().unwrap();
    let harbour = boards.path().join("harbour");
    std::fs::create_dir(&harbour).unwrap();
    let (_config, known) = known(&serde_json::json!({"boards": [harbour], "personal": "/etc"}));
    let log = tempfile::NamedTempFile::new().unwrap();
    let routes = routes_on(log.path(), BoardAt::Personal, known);

    for value in [
        "%2Fetc",
        "..",
        "..%2Fother",
        "harbour%2F..",
        "%2e%2e",
        "harbour%2F",
        "HARBOUR",
        "",
        "shelf",
        "%zz",
        "%c3%28",
    ] {
        for (route, query) in QUERIES {
            let reply = answer(&routes, route, &format!("board={value}&{query}"));
            assert_eq!(status(&reply), 422, "{route} {value}");
            assert_eq!(
                body(&reply)["code"],
                "flightdeck::journeys::unknown_board",
                "{route} {value}"
            );
        }
    }
    assert_eq!(logged(log.path()), Vec::<String>::new());
}

// The fake board is a shell script, which Windows cannot run, as in
// tests/workspaces.rs.
#[cfg(unix)]
#[test]
fn a_listed_board_is_read_in_the_folder_the_file_gives_it() {
    let boards = tempfile::tempdir().unwrap();
    let harbour = boards.path().join("harbour");
    std::fs::create_dir(&harbour).unwrap();
    let (_config, known) =
        known(&serde_json::json!({"boards": [harbour], "personal": boards.path()}));
    let log = tempfile::NamedTempFile::new().unwrap();
    let routes = routes_on(log.path(), BoardAt::Personal, known);

    assert_eq!(status(&routes.tree(Some("board=harbour"))), 200);
    assert_eq!(status(&routes.tree(Some("board=personal"))), 200);
    assert_eq!(status(&routes.tree(None)), 200);

    let lines = logged(log.path());
    assert!(
        lines[0].starts_with(&format!("-C {} query", harbour.display())),
        "{lines:?}"
    );
    // The file's personal board is the one flightdeck started on.
    let rest: Vec<&String> = lines
        .iter()
        .filter(|line| !line.starts_with("-C"))
        .collect();
    assert!(
        !rest.is_empty() && rest.iter().all(|line| line.starts_with("--personal")),
        "{lines:?}"
    );
}

// The fake board is a shell script, which Windows cannot run, as in
// tests/workspaces.rs.
#[cfg(unix)]
#[test]
fn the_start_board_is_listed_first_and_read_as_flightdeck_started() {
    let start = tempfile::tempdir().unwrap();
    let (_config, known) = known(&serde_json::json!({"boards": []}));
    let log = tempfile::NamedTempFile::new().unwrap();
    let at = BoardAt::Directory(start.path().to_path_buf());
    let routes = routes_on(log.path(), at, known);
    let name = start
        .path()
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();

    let listed = body(&routes.boards(None));
    assert_eq!(listed["schema"], "flightdeck/journey-boards/v1");
    assert_eq!(listed["boards"][0]["name"], name.as_str());
    assert_eq!(listed["boards"][0]["start"], true);
    assert_eq!(listed["boards"].as_array().unwrap().len(), 1);

    assert_eq!(status(&routes.tree(Some(&format!("board={name}")))), 200);
    let lines = logged(log.path());
    assert!(
        lines[0].starts_with(&format!("-C {} query", start.path().display())),
        "{lines:?}"
    );
}

#[test]
fn a_name_two_folders_share_is_listed_twice_and_refused() {
    let boards = tempfile::tempdir().unwrap();
    for folder in ["a/notes", "b/notes"] {
        std::fs::create_dir_all(boards.path().join(folder)).unwrap();
    }
    let (_config, known) = known(&serde_json::json!({
        "boards": [boards.path().join("a/notes"), boards.path().join("b/notes")]
    }));
    let log = tempfile::NamedTempFile::new().unwrap();
    let routes = routes_on(log.path(), BoardAt::Personal, known);

    let listed = body(&routes.boards(None));
    let names: Vec<&str> = listed["boards"]
        .as_array()
        .unwrap()
        .iter()
        .map(|each| each["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["personal", "notes", "notes"]);
    for (route, query) in QUERIES {
        let reply = answer(&routes, route, &format!("board=notes&{query}"));
        assert_eq!(status(&reply), 422, "{route}");
        assert_eq!(
            body(&reply)["code"],
            "flightdeck::journeys::ambiguous_board"
        );
    }
    assert_eq!(logged(log.path()), Vec::<String>::new());
}

// The fake board is a shell script, which Windows cannot run, as in
// tests/workspaces.rs.
#[cfg(unix)]
#[test]
fn a_board_removed_from_the_file_while_flightdeck_runs_is_refused_on_the_next_request() {
    let boards = tempfile::tempdir().unwrap();
    let harbour = boards.path().join("harbour");
    std::fs::create_dir(&harbour).unwrap();
    let (_config, known) = known(&serde_json::json!({"boards": [harbour]}));
    let file = known.file.clone().unwrap();
    let log = tempfile::NamedTempFile::new().unwrap();
    let routes = routes_on(log.path(), BoardAt::Personal, known);
    assert_eq!(status(&routes.tree(Some("board=harbour"))), 200);
    let before = logged(log.path()).len();

    std::fs::write(&file, r#"{"boards": []}"#).unwrap();

    assert_eq!(status(&routes.tree(Some("board=harbour"))), 422);
    assert_eq!(logged(log.path()).len(), before);
}

// The fake board is a shell script, which Windows cannot run, as in
// tests/workspaces.rs.
#[cfg(unix)]
#[test]
fn an_unreadable_file_lists_the_start_board_and_says_so() {
    let (_config, known) = known(&serde_json::json!(["not", "boards"]));
    let log = tempfile::NamedTempFile::new().unwrap();
    let routes = routes_on(log.path(), BoardAt::Personal, known);

    let listed = body(&routes.boards(None));

    assert_eq!(listed["boards"].as_array().unwrap().len(), 1);
    assert_eq!(listed["boards"][0]["name"], "personal");
    assert!(listed["config"].is_string(), "{listed}");
    assert_eq!(status(&routes.tree(None)), 200);
}

// The fake board is a shell script, which Windows cannot run, as in
// tests/workspaces.rs.
#[cfg(unix)]
#[test]
fn a_board_whose_folder_is_missing_is_named_as_holding_no_board() {
    let (_config, known) = known(&serde_json::json!({"boards": ["/no/such/notes-archive"]}));
    let log = tempfile::NamedTempFile::new().unwrap();
    let program =
        Program::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/board/fake/board"))
            .env("FAKE_BOARD_LOG", log.path().to_str().unwrap())
            .env("FAKE_BOARD_OPEN", "refuse");
    let routes = Journeys::new(Board::new(program, BoardAt::Personal), None, None, known);

    let reply = routes.tree(Some("board=notes-archive"));

    assert_eq!(status(&reply), 404);
    let document = body(&reply);
    assert_eq!(document["code"], "flightdeck::journeys::no_board");
    assert_eq!(document["fields"]["board"], "notes-archive");
    let lines = logged(log.path());
    assert!(
        lines[0].starts_with("-C /no/such/notes-archive query"),
        "{lines:?}"
    );
}

/// Returns the status of a refusal, or 200 for any other reply.
const fn status(reply: &Reply) -> u16 {
    match reply {
        Reply::Failure { status, .. } => *status,
        _ => 200,
    }
}

#[test]
fn an_evidence_path_outside_the_evidence_folder_is_refused_before_board_runs() {
    let log = tempfile::NamedTempFile::new().unwrap();
    let routes = routes(log.path());

    for query in [
        "evidence=%2Fsuites%2Fjourneys-x%2Fevidence%2F..%2F..%2Fa.png",
        "evidence=%2Fsuites%2Fjourneys-shelf%2Fevidence%2Fr1%2F..%2Fsteps",
        "evidence=%2Frepos%2Fx%2Fsteps",
        "evidence=%2Fsuites%2Fjourneys-shelf%2Fevidence%2Fr1%2Fcase%2Fsteps%252F",
        "other=1",
    ] {
        assert_eq!(status(&routes.run(Some(query))), 422, "{query}");
        assert_eq!(
            status(&routes.shot(Some(&format!("{query}&file=today.png")))),
            422,
            "{query}"
        );
    }
    let good = "evidence=%2Fsuites%2Fjourneys-reading%2Fevidence%2Fr1%2Fcase%2Fsteps";
    for file in [
        "..%2Fsteps.json",
        "%2Fetc%2Fx.png",
        "steps.json",
        "a%2F..%2Fb.png",
    ] {
        assert_eq!(
            status(&routes.shot(Some(&format!("{good}&file={file}")))),
            422,
            "{file}"
        );
    }
    assert_eq!(std::fs::read_to_string(log.path()).unwrap(), "");
}

#[test]
fn the_record_route_reads_the_path_as_the_page_escapes_it_and_refuses_any_other_escape() {
    assert_eq!(
        path_of(Some("path=%2Fjourneys%2Fshelf%2Fsteps%2Ffind-a-book.md"))
            .map(|path| path.as_str().to_owned()),
        Some("/journeys/shelf/steps/find-a-book.md".to_owned())
    );
    assert_eq!(path_of(Some("path=%2Fjourneys%2Fshelf%2F%2E%2E.md")), None);
    assert_eq!(path_of(Some("other=1")), None);
    assert_eq!(path_of(None), None);
}
