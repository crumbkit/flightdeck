//! The journeys routes: `GET /api/journeys` answers with the journeys
//! plugin's tree of each app, and `GET /api/journeys/record?path=<path>`
//! with the text of one journey or steps record, both from the `journeys`
//! module.
//!
//! One journeys read runs at a time, and a request that arrives while one
//! runs waits for it, so the page's polls hold Board's index only lightly
//! while agents write. The server's stop cancels the read in progress.

use std::sync::Mutex;

use crumbkit::Failure;
use crumbkit_process::Cancel;

use super::document;
use super::reply::Reply;
use crate::journeys::{self, JourneysError, RecordPath, ToolEntries};
use crate::lock::lock;
use crate::workflows::Board;

/// The journeys routes' Board, the tool's entry points, their stop and the
/// turn that one read holds at a time.
#[derive(Debug)]
pub(super) struct Journeys {
    board: Board,
    tool: Option<ToolEntries>,
    stop: Cancel,
    turn: Mutex<()>,
}

impl Journeys {
    /// Returns the routes of `board`, which give the app of `tool`, when
    /// flightdeck holds one, the tool's commands as its entry points.
    pub(super) fn new(board: Board, tool: Option<ToolEntries>) -> Self {
        Self {
            board,
            tool,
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

    /// Cancels the read in progress and every later one, as the server
    /// stops.
    pub(super) fn stop(&self) {
        self.stop.cancel();
    }
}

/// Returns the record path that the query's `path` names. `%2F` and `%2f`
/// read as `/`, as the page's `URLSearchParams` writes them; any other
/// escape is refused, and no record path needs one.
fn path_of(query: Option<&str>) -> Option<RecordPath> {
    let value = query?
        .split('&')
        .find_map(|pair| pair.strip_prefix("path="))?;
    let decoded = value.replace("%2F", "/").replace("%2f", "/");
    if decoded.contains('%') {
        return None;
    }
    RecordPath::new(&decoded)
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
        JourneysError::Path => 422,
        JourneysError::NotFound { .. } => 404,
        JourneysError::BoardMissing { .. } => 500,
        JourneysError::NoPlugin { .. } | JourneysError::BoardFailed { .. } => 502,
    }
}

#[cfg(test)]
mod tests {
    use super::path_of;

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
