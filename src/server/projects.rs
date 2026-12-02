//! The projects routes: `GET /api/projects` answers with the document of
//! `flightdeck projects list --json --full`, `GET
//! /api/projects/<name>[?board=<mount>]` with the document of `flightdeck
//! projects show <name> [--mount <mount>] --json`, both from the library
//! that the commands call, and `POST /api/projects/actions` runs the one
//! Board command that a page's button names.
//!
//! One projects read runs at a time, and a request that arrives while one
//! runs waits for it, so the page's polls run at most one Board process at
//! once and hold Board's index only lightly while agents write. One button
//! runs at a time too, on its own turn, so a write never waits for a poll.
//! The server's stop cancels the call in progress.
//!
//! The routes remember the checkouts that each show reported, by their real
//! paths, and open only one of those.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Mutex;

use crumbkit::Failure;
use crumbkit_process::Cancel;

use super::document;
use super::reply::Reply;
use crate::lock::lock;
use crate::projects::{
    self, Action, BoardMount, NameError, ProjectName, ProjectShow, ProjectsError,
};
use crate::spawn;
use crate::workflows::Board;

/// The projects routes' Board, whether the page is read-only, their stop,
/// and the turns of the reads and the buttons.
#[derive(Debug)]
pub(super) struct Projects {
    board: Board,
    read_only: bool,
    stop: Cancel,
    read_turn: Mutex<()>,
    write_turn: Mutex<()>,
    checkouts: Mutex<BTreeSet<PathBuf>>,
}

#[cfg(unix)]
#[cfg(test)]
mod tests;

/// Returns the real path of the checkout `asked`, when it is one of the
/// real paths in `shown`, or `None`.
fn reported(shown: &BTreeSet<PathBuf>, asked: &str) -> Option<PathBuf> {
    spawn::checkout_path(std::path::Path::new(asked)).filter(|real| shown.contains(real))
}

/// Returns the real path of each checkout that `shown` reports.
fn checkouts_of(shown: &ProjectShow) -> impl Iterator<Item = PathBuf> + '_ {
    shown
        .repos
        .items()
        .into_iter()
        .flatten()
        .flat_map(|repo| &repo.repository.mounts)
        .filter_map(|mount| mount.checkout.as_deref())
        .filter_map(|checkout| spawn::checkout_path(std::path::Path::new(checkout)))
}

impl Projects {
    /// Returns the routes of `board`, which refuse every button that writes
    /// to the board when `read_only` is set.
    pub(super) fn new(board: Board, read_only: bool) -> Self {
        Self {
            board,
            read_only,
            stop: Cancel::new(),
            read_turn: Mutex::new(()),
            write_turn: Mutex::new(()),
            checkouts: Mutex::new(BTreeSet::new()),
        }
    }

    /// Answers `GET /api/projects`.
    pub(super) fn list(&self) -> Reply {
        let _turn = lock(&self.read_turn);
        reply(projects::list(&self.board, &self.stop).map(|list| list.to_json()))
    }

    /// Answers `GET /api/projects/<name>`, with `name` and `query` as the
    /// page sent them. A name that is not a slug, or a `board` that is not
    /// a mount, gets 422 and starts no Board.
    pub(super) fn show(&self, name: &str, query: Option<&str>) -> Reply {
        let parsed = ProjectName::new(name).and_then(|name| Ok((name, mount_of(query)?)));
        let (name, mount) = match parsed {
            Ok(parsed) => parsed,
            Err(reason) => return reply(Err(ProjectsError::Name { reason })),
        };
        let _turn = lock(&self.read_turn);
        reply(
            projects::show(&self.board, &mount, &name, &self.stop).map(|shown| {
                lock(&self.checkouts).extend(checkouts_of(&shown));
                shown.to_json()
            }),
        )
    }

    /// Answers `POST /api/projects/actions` with the button's `body`. A body
    /// that is no action gets 422, as does an action whose path, option or
    /// text no Board command takes, and neither starts Board. On a
    /// read-only page, an action that writes to the board gets 403 and
    /// starts no Board.
    pub(super) fn act(&self, body: &[u8]) -> Reply {
        let Ok(action) = serde_json::from_slice::<Action>(body) else {
            return reply(Err(ProjectsError::Action {
                reason: "the body is no action the project pages send",
            }));
        };
        if self.read_only
            && let Some(name) = action.write_name()
        {
            return reply(Err(ProjectsError::ReadOnly { action: name }));
        }
        let action = match action {
            Action::OpenCheckout { checkout } => {
                let Some(real) = reported(&lock(&self.checkouts), &checkout) else {
                    return reply(Err(ProjectsError::Action {
                        reason: "the checkout is not one that a project's page showed",
                    }));
                };
                Action::OpenCheckout {
                    checkout: real.to_string_lossy().into_owned(),
                }
            }
            action => action,
        };
        let _turn = lock(&self.write_turn);
        reply(projects::act(&self.board, &action, &self.stop).map(|done| done.to_json()))
    }

    /// Cancels the call in progress and every later one, as the server
    /// stops.
    pub(super) fn stop(&self) {
        self.stop.cancel();
    }
}

/// Returns the mount that the query's `board` names, or the board itself
/// when it names none. `%2F` and `%2f` read as `/`, as the page's
/// `URLSearchParams` writes them; any other escape is refused.
fn mount_of(query: Option<&str>) -> Result<BoardMount, NameError> {
    let Some(value) = query
        .into_iter()
        .flat_map(|query| query.split('&'))
        .find_map(|pair| pair.strip_prefix("board="))
    else {
        return Ok(BoardMount::root());
    };
    let decoded = value.replace("%2F", "/").replace("%2f", "/");
    if decoded.contains('%') {
        return Err(NameError::Mount);
    }
    BoardMount::new(&decoded)
}

/// Returns the reply of a call's result.
fn reply(result: Result<Vec<u8>, ProjectsError>) -> Reply {
    match result {
        Ok(body) => Reply::Json(body),
        Err(error) => Reply::Failure {
            status: status_of(&error),
            document: document::to_json(&error as &dyn Failure),
        },
    }
}

/// Returns the HTTP status of a projects failure: 422 for a name or a
/// button that flightdeck refuses, 403 for a write on a read-only page, 404 for a name with no project, 500 for
/// a Board that will not start, and 502 for a Board that has no projects
/// plugin or whose call failed.
const fn status_of(error: &ProjectsError) -> u16 {
    match error {
        ProjectsError::Name { .. } | ProjectsError::Action { .. } => 422,
        ProjectsError::ReadOnly { .. } => 403,
        ProjectsError::NotFound { .. } => 404,
        ProjectsError::BoardMissing { .. } => 500,
        ProjectsError::NoPlugin { .. } | ProjectsError::BoardFailed { .. } => 502,
    }
}
