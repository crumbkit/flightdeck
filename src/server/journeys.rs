//! The journeys routes: `GET /api/journeys` answers with the journeys
//! plugin's tree of each app, `GET /api/journeys/record?path=<path>` with
//! the text of one journey or steps record, `GET
//! /api/journeys/run?evidence=<path>` with one run's steps and output, and
//! `GET /api/journeys/shot?evidence=<path>&file=<name>.png` with one
//! screenshot, all from the `journeys` module. `GET /api/journeys/boards`
//! answers with the boards the page may show.
//!
//! Each route takes an optional `board=<name>`. Without it, a route reads
//! the board flightdeck started on. With it, the route reads the known
//! boards file again and runs Board in the folder that the file gives the
//! one board of that name, as the `journeys::boards` module describes. A
//! name that no board has, or that more than one has, gets 422 and starts
//! no Board.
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
use crate::journeys::boards::{self, BoardName, Unnamed};
use crate::journeys::{self, EvidencePath, JourneysError, RecordPath, ShotName, ToolEntries};
use crate::lock::lock;
use crate::workflows::Board;

/// Where the journeys routes find the boards they may read: the known
/// boards file and the home directory that its folders are shown under.
#[derive(Clone, Debug, Default)]
pub(super) struct Known {
    /// The known boards file, `~/.config/board/config.json`, or `None`.
    pub(super) file: Option<PathBuf>,
    /// The home directory, which the boards reply shows as `~`, or `None`.
    pub(super) home: Option<PathBuf>,
}

/// The journeys routes' Board, the tool's entry points, the folder of
/// journey runs on this Mac, the known boards, their stop and the turn
/// that one read holds at a time.
#[derive(Debug)]
pub(super) struct Journeys {
    board: Board,
    tool: Option<ToolEntries>,
    runs: Option<PathBuf>,
    known: Known,
    stop: Cancel,
    turn: Mutex<()>,
}

impl Journeys {
    /// Returns the routes of `board`, which give the app of `tool`, when
    /// flightdeck holds one, the tool's commands as its entry points, and
    /// which may read the boards that `known` names.
    pub(super) fn new(
        board: Board,
        tool: Option<ToolEntries>,
        runs: Option<PathBuf>,
        known: Known,
    ) -> Self {
        Self {
            board,
            tool,
            runs,
            known,
            stop: Cancel::new(),
            turn: Mutex::new(()),
        }
    }

    /// Returns the boards the page may show, read from the file now.
    fn listed(&self) -> boards::Boards {
        boards::list(
            self.known.file.as_deref(),
            self.board.at(),
            self.known.home.as_deref(),
        )
    }

    /// Returns the board that the query's `board` names, or `None` when it
    /// names none.
    ///
    /// # Errors
    ///
    /// Returns [`JourneysError::UnknownBoard`] when no listed board has the
    /// name, or the value is no name, and [`JourneysError::AmbiguousBoard`]
    /// when more than one has it.
    fn chosen(&self, query: Option<&str>) -> Result<Option<BoardName>, JourneysError> {
        let Some(value) = raw(query, "board") else {
            return Ok(None);
        };
        let name = decoded(value).ok_or(JourneysError::UnknownBoard)?;
        match BoardName::find(&self.listed(), &name) {
            Ok(board) => Ok(Some(board)),
            Err(Unnamed::Unknown) => Err(JourneysError::UnknownBoard),
            Err(Unnamed::Ambiguous) => Err(JourneysError::AmbiguousBoard { board: name }),
        }
    }

    /// Runs `read` on the board that the query's `board` names, or on the
    /// start board when it names none, holding the turn. When Board fails
    /// because the board's folder is missing or holds no board, the
    /// failure names the board.
    fn on<T>(
        &self,
        query: Option<&str>,
        read: impl FnOnce(&Board) -> Result<T, JourneysError>,
    ) -> Result<T, JourneysError> {
        let chosen = self.chosen(query)?;
        let _turn = lock(&self.turn);
        match chosen {
            Some(board) if !board.is_start() => {
                read(&self.board.on(board.at().clone())).map_err(|error| error.on(&board))
            }
            _ => read(&self.board),
        }
    }

    /// Answers `GET /api/journeys/boards`. It starts no Board.
    pub(super) fn boards(&self, query: Option<&str>) -> Reply {
        reply(self.chosen(query).map(|_| self.listed().to_json()))
    }

    /// Answers `GET /api/journeys`.
    pub(super) fn tree(&self, query: Option<&str>) -> Reply {
        reply(
            self.on(query, |board| {
                journeys::tree(board, self.tool.as_ref(), &self.stop)
            })
            .map(|tree| tree.to_json()),
        )
    }

    /// Answers `GET /api/journeys/record?path=<path>`, with the query as
    /// the page sent it. A path that is not a journey or steps record's
    /// gets 422 and starts no Board.
    pub(super) fn record(&self, query: Option<&str>) -> Reply {
        let Some(path) = path_of(query) else {
            return reply(Err(JourneysError::Path));
        };
        reply(
            self.on(query, |board| journeys::record(board, &path, &self.stop))
                .map(|text| text.to_json()),
        )
    }

    /// Answers `GET /api/journeys/run?evidence=<path>`. A path that is not
    /// a steps record's in a run's evidence gets 422 and starts no Board.
    pub(super) fn run(&self, query: Option<&str>) -> Reply {
        let Some(evidence) = param(query, "evidence").and_then(|text| EvidencePath::new(&text))
        else {
            return reply(Err(JourneysError::Evidence));
        };
        reply(
            self.on(query, |board| {
                journeys::run::run(board, &evidence, self.runs.as_deref(), &self.stop)
            })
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
        match self.on(query, |board| {
            journeys::run::shot(board, &evidence, &name, self.runs.as_deref(), &self.stop)
        }) {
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

/// Returns the value of the query's first parameter `name` as the page
/// sent it, escapes and all.
fn raw<'a>(query: Option<&'a str>, name: &str) -> Option<&'a str> {
    query?.split('&').find_map(|pair| {
        pair.strip_prefix(name)
            .and_then(|rest| rest.strip_prefix('='))
    })
}

/// Returns the value of the query's parameter `name`. `%2F` and `%2f` read
/// as `/`, as the page's `URLSearchParams` writes them; any other escape
/// is refused, and no path or name that these routes take needs one.
fn param(query: Option<&str>, name: &str) -> Option<String> {
    let decoded = raw(query, name)?.replace("%2F", "/").replace("%2f", "/");
    (!decoded.contains('%')).then_some(decoded)
}

/// Returns a board name as the page's `URLSearchParams` wrote it, with
/// each `%XX` escape and `+` read back, or `None` when an escape is broken
/// or the bytes are not UTF-8. The name is only compared with the names
/// that the known boards file gives, so any text may come back.
fn decoded(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while let Some(&byte) = bytes.get(at) {
        match byte {
            b'%' => {
                let hex = bytes.get(at + 1..at + 3)?;
                if !hex.iter().all(u8::is_ascii_hexdigit) {
                    return None;
                }
                out.push(u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()?);
                at += 3;
            }
            b'+' => {
                out.push(b' ');
                at += 1;
            }
            other => {
                out.push(other);
                at += 1;
            }
        }
    }
    String::from_utf8(out).ok()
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

/// Returns the HTTP status of a journeys failure: 422 for a path or board
/// name that flightdeck refuses, 404 for a path or board folder that holds
/// nothing, 500 for a Board
/// that will not start, and 502 for a Board without the journeys plugin
/// or whose call failed.
const fn status_of(error: &JourneysError) -> u16 {
    match error {
        JourneysError::Path
        | JourneysError::Evidence
        | JourneysError::ShotName
        | JourneysError::UnknownBoard
        | JourneysError::AmbiguousBoard { .. } => 422,
        JourneysError::NotFound { .. }
        | JourneysError::ShotNotFound { .. }
        | JourneysError::NoBoard { .. } => 404,
        JourneysError::BoardMissing { .. } => 500,
        JourneysError::NoPlugin { .. } | JourneysError::BoardFailed { .. } => 502,
    }
}

#[cfg(test)]
mod tests;
