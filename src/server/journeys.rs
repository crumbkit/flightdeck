//! The journeys routes: `GET /api/journeys` answers with the journeys
//! plugin's tree of each app, `GET /api/journeys/record?path=<path>` with
//! the text of one journey or steps record, `GET
//! /api/journeys/run?evidence=<path>` with one run's steps and output, and
//! `GET /api/journeys/shot?evidence=<path>&file=<name>.png` with one
//! screenshot, all from the `journeys` module.
//!
//! One journeys read runs at a time, and a request that arrives while one
//! runs waits for it, so the page's polls hold Board's index only lightly
//! while agents write. The server's stop cancels the read in progress.

use std::path::PathBuf;
use std::sync::Mutex;

use crumbkit::Failure;
use crumbkit_process::Cancel;

use super::document;
use super::reply::Reply;
use crate::journeys::{self, EvidencePath, JourneysError, RecordPath, ShotName, ToolEntries};
use crate::lock::lock;
use crate::workflows::Board;

/// The journeys routes' Board, the tool's entry points, the folder of
/// journey runs on this Mac, their stop and the turn that one read holds
/// at a time.
#[derive(Debug)]
pub(super) struct Journeys {
    board: Board,
    tool: Option<ToolEntries>,
    runs: Option<PathBuf>,
    stop: Cancel,
    turn: Mutex<()>,
}

impl Journeys {
    /// Returns the routes of `board`, which give the app of `tool`, when
    /// flightdeck holds one, the tool's commands as its entry points.
    pub(super) fn new(board: Board, tool: Option<ToolEntries>, runs: Option<PathBuf>) -> Self {
        Self {
            board,
            tool,
            runs,
            stop: Cancel::new(),
            turn: Mutex::new(()),
        }
    }

    /// Answers `GET /api/journeys`.
    pub(super) fn tree(&self) -> Reply {
        let _turn = lock(&self.turn);
        reply(
            journeys::tree(&self.board, self.tool.as_ref(), &self.stop).map(|tree| tree.to_json()),
        )
    }

    /// Answers `GET /api/journeys/record?path=<path>`, with the query as
    /// the page sent it. A path that is not a journey or steps record's
    /// gets 422 and starts no Board.
    pub(super) fn record(&self, query: Option<&str>) -> Reply {
        let Some(path) = path_of(query) else {
            return reply(Err(JourneysError::Path));
        };
        let _turn = lock(&self.turn);
        reply(journeys::record(&self.board, &path, &self.stop).map(|text| text.to_json()))
    }

    /// Answers `GET /api/journeys/run?evidence=<path>`. A path that is not
    /// a steps record's in a run's evidence gets 422 and starts no Board.
    pub(super) fn run(&self, query: Option<&str>) -> Reply {
        let Some(evidence) = param(query, "evidence").and_then(|text| EvidencePath::new(&text))
        else {
            return reply(Err(JourneysError::Evidence));
        };
        let _turn = lock(&self.turn);
        reply(
            journeys::run::run(&self.board, &evidence, self.runs.as_deref(), &self.stop)
                .map(|run| run.to_json()),
        )
    }

    /// Answers `GET /api/journeys/shot?evidence=<path>&file=<name>.png`
    /// with the PNG's bytes. A path or name that flightdeck refuses gets
    /// 422 and starts no Board.
    pub(super) fn shot(&self, query: Option<&str>) -> Reply {
        let Some(evidence) = param(query, "evidence").and_then(|text| EvidencePath::new(&text))
        else {
            return reply(Err(JourneysError::Evidence));
        };
        let Some(name) = param(query, "file").and_then(|text| ShotName::new(&text)) else {
            return reply(Err(JourneysError::ShotName));
        };
        let _turn = lock(&self.turn);
        match journeys::run::shot(
            &self.board,
            &evidence,
            &name,
            self.runs.as_deref(),
            &self.stop,
        ) {
            Ok(bytes) => Reply::Png(bytes),
            Err(error) => reply(Err(error)),
        }
    }

    /// Cancels the read in progress and every later one, as the server
    /// stops.
    pub(super) fn stop(&self) {
        self.stop.cancel();
    }
}

/// Returns the record path that the query's `path` names.
fn path_of(query: Option<&str>) -> Option<RecordPath> {
    RecordPath::new(&param(query, "path")?)
}

/// Returns the value of the query's parameter `name`. `%2F` and `%2f` read
/// as `/`, as the page's `URLSearchParams` writes them; any other escape
/// is refused, and no path or name that these routes take needs one.
fn param(query: Option<&str>, name: &str) -> Option<String> {
    let value = query?.split('&').find_map(|pair| {
        pair.strip_prefix(name)
            .and_then(|rest| rest.strip_prefix('='))
    })?;
    let decoded = value.replace("%2F", "/").replace("%2f", "/");
    (!decoded.contains('%')).then_some(decoded)
}

/// Returns the reply of a read's result.
fn reply(result: Result<Vec<u8>, JourneysError>) -> Reply {
    match result {
        Ok(body) => Reply::Json(body),
        Err(error) => Reply::Failure {
            status: status_of(&error),
            document: document::to_json(&error as &dyn Failure),
        },
    }
}

/// Returns the HTTP status of a journeys failure: 422 for a path that
/// flightdeck refuses, 404 for a path that holds nothing, 500 for a Board
/// that will not start, and 502 for a Board without the journeys plugin
/// or whose call failed.
const fn status_of(error: &JourneysError) -> u16 {
    match error {
        JourneysError::Path | JourneysError::Evidence | JourneysError::ShotName => 422,
        JourneysError::NotFound { .. } | JourneysError::ShotNotFound { .. } => 404,
        JourneysError::BoardMissing { .. } => 500,
        JourneysError::NoPlugin { .. } | JourneysError::BoardFailed { .. } => 502,
    }
}

#[cfg(test)]
mod tests {
    use super::{Journeys, path_of};
    use crate::server::reply::Reply;
    use crate::spawn::{BoardAt, Program};
    use crate::workflows::Board;

    /// Returns the routes of the fake board, which logs each run to `log`.
    fn routes(log: &std::path::Path) -> Journeys {
        let program = Program::new(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/board/fake/board"),
        )
        .env("FAKE_BOARD_LOG", log.to_str().unwrap());
        Journeys::new(Board::new(program, BoardAt::Personal), None, None)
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
}
