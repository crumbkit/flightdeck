//! The journeys of a board, which the Journeys page draws. Board's
//! journeys plugin works the tree out; flightdeck only asks for it and
//! passes it on.
//!
//! [`tree`] finds each app that has a journey at `/journeys/<app>/<name>.md`
//! with one `board query`, then calls `journeys.tree` once for each app and
//! returns the plugin's outputs in one `flightdeck/journeys/v1` reply. When
//! flightdeck holds a tool, the tool's app is asked for too, with the tool's
//! commands as its entry points, so the plugin can name the commands that no
//! journey starts at. [`record`] reads one journey or steps record's text
//! with `board get`, for the page's side panel. The [`run`] module reads
//! one run's evidence and screenshots, and the [`local`] module finds a
//! run's folder on this Mac.
//!
//! Flightdeck stores nothing about a journey, and derives nothing but the
//! list of apps.

use std::fmt;

use crumbkit::{Code, Failure, FieldValue, Recovery};
use crumbkit_process::Cancel;
use serde::{Deserialize, Serialize};

use crate::spawn::{AppName, BoardPath, BoardQuery, EntryPoint, RecordType};
use crate::workflows::{Answer, Board, read};

pub mod boards;
pub mod local;
pub mod run;
mod wire;

#[cfg(unix)]
#[cfg(test)]
mod tests;

pub use self::run::{EvidencePath, JOURNEY_RUN, JourneyRun, ShotName};
pub use self::wire::{AppTree, Journey, Last, Node, Problem};

/// The code of a Board that does not exist or will not start, which the
/// workflows pages share.
pub use crate::workflows::BOARD_NOT_FOUND;

/// The code of a Board call that failed or printed no document, which the
/// workflows pages share.
pub use crate::workflows::BOARD_FAILED;

/// The code of a Board without the journeys plugin.
pub const NO_PLUGIN: Code = Code::from_spelling("flightdeck::journeys::no_plugin");

/// The code of a record path that flightdeck refuses before it runs Board.
pub const RECORD_PATH: Code = Code::from_spelling("flightdeck::journeys::path");

/// The code of a record path that holds nothing.
pub const RECORD_NOT_FOUND: Code = Code::from_spelling("flightdeck::journeys::not_found");

/// The code of an evidence path that flightdeck refuses before it runs
/// Board.
pub const EVIDENCE_PATH: Code = Code::from_spelling("flightdeck::journeys::evidence_path");

/// The code of a screenshot's name that flightdeck refuses before it runs
/// Board.
pub const SHOT_NAME: Code = Code::from_spelling("flightdeck::journeys::shot_name");

/// The code of a screenshot that neither the board nor this Mac holds.
pub const SHOT_NOT_FOUND: Code = Code::from_spelling("flightdeck::journeys::shot_not_found");

/// The code of a board name that no board in the known boards file has.
pub const UNKNOWN_BOARD: Code = Code::from_spelling("flightdeck::journeys::unknown_board");

/// The code of a board name that more than one board in the known boards
/// file has.
pub const AMBIGUOUS_BOARD: Code = Code::from_spelling("flightdeck::journeys::ambiguous_board");

/// The code of a known board whose folder holds no board, as when the drive
/// that holds it is not attached.
pub const NO_BOARD: Code = Code::from_spelling("flightdeck::journeys::no_board");

/// Board's code of a folder that no board holds.
const BOARD_NOT_AT: &str = "board::config::not_found";

/// The schema id of the reply of `GET /api/journeys`.
pub const JOURNEYS: &str = "flightdeck/journeys/v1";

/// The schema id of the reply of `GET /api/journeys/record`.
pub const JOURNEY_RECORD: &str = "flightdeck/journey-record/v1";

/// The folder that holds every app's journeys.
const FOLDER: &str = "/journeys/";

/// The type of a journey record.
const JOURNEY_TYPE: &str = "journeys/journey/v1";

/// Board's codes of a plugin or capability that the board lacks. A Board
/// too old for the plugin answers `board::plugin::not_installed`, so a
/// usage error means the call's arguments are wrong and is shown as a
/// failure.
const NO_PLUGIN_CODES: &[&str] = &[
    "board::plugin::not_installed",
    "board::plugin::no_capability",
];

/// Board's code of a path that holds nothing, as a failure document or as
/// one of a `board get` report's failures.
const PATH_NOT_FOUND: &str = "board::path::not_found";

/// Why the journeys could not be read.
#[derive(Debug, Failure)]
pub enum JourneysError {
    /// Board does not exist or will not start.
    #[failure(
        code = BOARD_NOT_FOUND,
        hint = "install Board, or set FLIGHTDECK_BOARD_PROGRAM to its path",
        field(program = program.as_str()),
    )]
    BoardMissing {
        /// The program that flightdeck tried to start.
        program: String,
    },
    /// The board has no journeys plugin.
    #[failure(
        code = NO_PLUGIN,
        hint = "upgrade Board to a release that has the journeys plugin, and enable it in the board",
        field(board_code = code.as_str()),
    )]
    NoPlugin {
        /// Board's own code, such as `board::plugin::not_installed`.
        code: String,
    },
    /// A Board call failed, outlasted its time or printed no document.
    #[failure(
        code = BOARD_FAILED,
        recovery = Recovery::Retry,
        field(command = *command, board_code = code.as_deref().map_or(FieldValue::Null, FieldValue::from)),
    )]
    BoardFailed {
        /// The Board command that failed, such as `call journeys.tree`.
        command: &'static str,
        /// Board's own code, when it printed a failure document.
        code: Option<String>,
        /// What went wrong, in Board's words when it printed a failure.
        message: String,
    },
    /// The path is not a journey or steps record's path.
    #[failure(
        code = RECORD_PATH,
        hint = "give the path of a record under /journeys/ that ends in .md",
    )]
    Path,
    /// The board holds nothing at the path.
    #[failure(
        code = RECORD_NOT_FOUND,
        hint = "reload the Journeys page, because the record may have moved",
        field(path = path.as_str()),
    )]
    NotFound {
        /// The path that was asked for.
        path: String,
    },
    /// The path is not a steps record's path in a run's evidence.
    #[failure(
        code = EVIDENCE_PATH,
        hint = "give the path of a steps record under /suites/journeys-<app>/evidence/",
    )]
    Evidence,
    /// The name is not one screenshot's file name.
    #[failure(
        code = SHOT_NAME,
        hint = "give one file name that ends in .png, with no folder",
    )]
    ShotName,
    /// No board in the known boards file has the name.
    #[failure(
        code = UNKNOWN_BOARD,
        hint = "reload the Journeys page and pick a board from its list",
    )]
    UnknownBoard,
    /// More than one board in the known boards file has the name.
    #[failure(
        code = AMBIGUOUS_BOARD,
        hint = "rename one of the folders, so that each board in ~/.config/board/config.json has a folder name of its own",
        field(board = board.as_str()),
    )]
    AmbiguousBoard {
        /// The name that more than one board has.
        board: String,
    },
    /// The known board's folder holds no board.
    #[failure(
        code = NO_BOARD,
        hint = "attach the drive that holds the board, or pick another board",
        field(board = board.as_str()),
    )]
    NoBoard {
        /// The board's name.
        board: String,
    },
    /// Neither the board nor the run's folder on this Mac holds the
    /// screenshot.
    #[failure(
        code = SHOT_NOT_FOUND,
        hint = "Board keeps failed steps' screenshots only; the others stay in the run's folder on the Mac that ran it",
        field(file = file.as_str()),
    )]
    ShotNotFound {
        /// The screenshot's file name.
        file: String,
    },
}

impl fmt::Display for JourneysError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BoardMissing { program } => write!(
                f,
                "cannot start {program}: install Board, or set FLIGHTDECK_BOARD_PROGRAM to its path"
            ),
            Self::NoPlugin { code } => write!(
                f,
                "this board has no journeys plugin ({code}): upgrade Board and enable the plugin"
            ),
            Self::BoardFailed {
                command,
                code,
                message,
            } => match code {
                Some(code) => write!(f, "board {command} failed with {code}: {message}"),
                None => write!(f, "board {command} failed: {message}"),
            },
            Self::Path => {
                f.write_str("flightdeck reads only records under /journeys/ whose path ends in .md")
            }
            Self::NotFound { path } => write!(f, "the board holds nothing at {path}"),
            Self::Evidence => f.write_str(
                "flightdeck reads only steps records under /suites/journeys-<app>/evidence/",
            ),
            Self::ShotName => f.write_str(
                "flightdeck serves only one file name that ends in .png, with no folder",
            ),
            Self::UnknownBoard => {
                f.write_str("no board in ~/.config/board/config.json has that name")
            }
            Self::AmbiguousBoard { board } => write!(
                f,
                "more than one board in ~/.config/board/config.json has a folder named {board}: rename one of the folders so that each name is unique"
            ),
            Self::NoBoard { board } => write!(f, "no board is at the folder of the {board} board"),
            Self::ShotNotFound { file } => write!(
                f,
                "neither the board nor this Mac's run folder holds the screenshot {file}"
            ),
        }
    }
}

impl std::error::Error for JourneysError {}

impl JourneysError {
    /// Returns this failure of a call on the board `board`, which the page
    /// picked: a call that failed because the board's folder holds no
    /// board, or is missing, says so.
    #[must_use]
    pub fn on(self, board: &boards::BoardName) -> Self {
        match self {
            Self::BoardFailed { code, .. }
                if board.missing() || code.as_deref() == Some(BOARD_NOT_AT) =>
            {
                Self::NoBoard {
                    board: board.as_str().to_owned(),
                }
            }
            other => other,
        }
    }

    /// Returns the error of `answer` to the Board command `command`.
    fn of(answer: Answer, board: &Board, command: &'static str, path: Option<&str>) -> Self {
        match answer {
            Answer::Missing => Self::BoardMissing {
                program: board.shown(),
            },
            Answer::Failed(error) => match (error.code.as_deref(), path) {
                (Some(code), None) if NO_PLUGIN_CODES.contains(&code) => Self::NoPlugin {
                    code: code.to_owned(),
                },
                (Some(PATH_NOT_FOUND), Some(path)) => Self::NotFound {
                    path: path.to_owned(),
                },
                _ => Self::BoardFailed {
                    command,
                    code: error.code,
                    message: error.message,
                },
            },
        }
    }
}

/// The app of the tool that flightdeck holds, with its commands as the
/// app's entry points.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolEntries {
    app: AppName,
    entries: Vec<EntryPoint>,
}

impl ToolEntries {
    /// Returns the entry points of the tool `name` whose own commands have
    /// the paths `commands`, each the words below the tool's name, such as
    /// `["books", "list"]`. A command path that is no entry point is left
    /// out. Returns `None` when `name` is no app's name.
    #[must_use]
    pub fn new<'a>(name: &str, commands: impl IntoIterator<Item = &'a [String]>) -> Option<Self> {
        let app = AppName::new(name)?;
        let entries = commands
            .into_iter()
            .filter_map(|words| {
                let line = std::iter::once(name)
                    .chain(words.iter().map(String::as_str))
                    .collect::<Vec<_>>()
                    .join(" ");
                EntryPoint::new(&line)
            })
            .collect();
        Some(Self { app, entries })
    }
}

/// The reply of `GET /api/journeys`: the plugin's tree of each app, by
/// app's name.
#[derive(Clone, Debug, Serialize)]
pub struct Journeys {
    /// The schema id, [`JOURNEYS`].
    pub schema: &'static str,
    /// The name of the tool that flightdeck holds, whose app's tree names
    /// the commands with no journey, or null.
    pub tool: Option<String>,
    /// The plugin's tree of each app, by the app's name.
    pub apps: Vec<AppTree>,
}

impl Journeys {
    /// Returns the reply as JSON.
    #[must_use]
    pub fn to_json(&self) -> Vec<u8> {
        // serde_json fails only on a map key that is not a string, and the
        // reply's keys are all strings.
        serde_json::to_vec(self).unwrap_or_default()
    }
}

/// Returns the app of a journey at `path`, `/journeys/<app>/<name>.md`, or
/// `None` for any other path, such as a steps record's or a nested board's.
fn app_of(path: &str) -> Option<AppName> {
    let rest = path.strip_prefix(FOLDER)?;
    let (app, name) = rest.split_once('/')?;
    let stem = name.strip_suffix(".md")?;
    (!stem.is_empty() && !stem.contains('/'))
        .then(|| AppName::new(app))
        .flatten()
}

/// Runs `queries` and returns the document each printed, in order, or the
/// error of the first that failed.
fn each<T: serde::de::DeserializeOwned>(
    board: &Board,
    queries: &[BoardQuery],
    schema: &str,
    command: &'static str,
    path: Option<&str>,
    stop: &Cancel,
) -> Result<Vec<T>, JourneysError> {
    let missing = || JourneysError::BoardMissing {
        program: board.shown(),
    };
    let answers = board
        .run(queries, board.budget(), stop)
        .map_err(|_| missing())?;
    answers
        .into_iter()
        .map(|answer| {
            read::<T>(Some(answer), schema)
                .map_err(|answer| JourneysError::of(answer, board, command, path))
        })
        .collect()
}

/// Returns the apps that have a journey, by name, with the tool's app.
///
/// # Errors
///
/// Returns [`JourneysError::BoardMissing`] when Board will not start, and
/// [`JourneysError::BoardFailed`] when its query fails.
fn apps(
    board: &Board,
    tool: Option<&ToolEntries>,
    stop: &Cancel,
) -> Result<Vec<AppName>, JourneysError> {
    let journey_type = RecordType::new(JOURNEY_TYPE).ok_or(JourneysError::Path)?;
    let mut reports: Vec<wire::Query> = each(
        board,
        &[BoardQuery::OfType(journey_type)],
        wire::QUERY,
        "query",
        None,
        stop,
    )?;
    let report = reports.pop().unwrap_or_default();
    let mut apps: Vec<AppName> = report.paths().filter_map(app_of).collect();
    apps.extend(tool.map(|tool| tool.app.clone()));
    apps.sort();
    apps.dedup();
    Ok(apps)
}

/// Returns the journeys plugin's tree of each app that has a journey, and
/// of the tool's app with its commands as entry points.
///
/// # Errors
///
/// Returns [`JourneysError::BoardMissing`] when Board will not start,
/// [`JourneysError::NoPlugin`] when the board has no journeys plugin, and
/// [`JourneysError::BoardFailed`] when a call fails.
pub fn tree(
    board: &Board,
    tool: Option<&ToolEntries>,
    stop: &Cancel,
) -> Result<Journeys, JourneysError> {
    let queries: Vec<BoardQuery> = apps(board, tool, stop)?
        .into_iter()
        .map(|app| {
            let entries = tool
                .filter(|tool| tool.app == app)
                .map(|tool| tool.entries.clone())
                .unwrap_or_default();
            BoardQuery::JourneysTree { app, entries }
        })
        .collect();
    let calls: Vec<wire::Call<AppTree>> = each(
        board,
        &queries,
        wire::CALL,
        "call journeys.tree",
        None,
        stop,
    )?;
    Ok(Journeys {
        schema: JOURNEYS,
        tool: tool.map(|tool| tool.app.as_str().to_owned()),
        apps: calls.into_iter().map(|call| call.data.output).collect(),
    })
}

/// A journey or steps record's path, `/journeys/<app>/<name>.md` or
/// `/journeys/<app>/steps/<name>.md`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordPath(BoardPath);

impl RecordPath {
    /// Returns the path `text`, or `None` when it is not under `/journeys/`
    /// with segments of an app's name and a `.md` name.
    #[must_use]
    pub fn new(text: &str) -> Option<Self> {
        let rest = text.strip_prefix(FOLDER)?.strip_suffix(".md")?;
        let segments: Vec<&str> = rest.split('/').collect();
        let fits = (2..=3).contains(&segments.len())
            && segments
                .iter()
                .all(|segment| AppName::new(segment).is_some())
            && (segments.len() == 2 || segments.get(1) == Some(&"steps"));
        fits.then(|| BoardPath::new(text).map(Self)).flatten()
    }

    /// Returns the path as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

/// The reply of `GET /api/journeys/record`: one record's text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordText {
    /// The schema id, [`JOURNEY_RECORD`].
    pub schema: String,
    /// The record's path.
    pub path: String,
    /// The whole file: its frontmatter and its Markdown.
    pub text: String,
}

impl RecordText {
    /// Returns the reply as JSON.
    #[must_use]
    pub fn to_json(&self) -> Vec<u8> {
        // serde_json fails only on a map key that is not a string.
        serde_json::to_vec(self).unwrap_or_default()
    }
}

/// Reads the text of the journey or steps record at `path`.
///
/// # Errors
///
/// Returns [`JourneysError::BoardMissing`] when Board will not start,
/// [`JourneysError::NotFound`] when the board holds nothing at the path,
/// and [`JourneysError::BoardFailed`] when the call fails or prints no
/// text.
pub fn record(
    board: &Board,
    path: &RecordPath,
    stop: &Cancel,
) -> Result<RecordText, JourneysError> {
    let mut reports: Vec<wire::Get> = each(
        board,
        &[BoardQuery::Get(path.0.clone())],
        wire::GET,
        "get",
        Some(path.as_str()),
        stop,
    )?;
    let report = reports.pop();
    if report
        .as_ref()
        .is_some_and(|report| report.refused(PATH_NOT_FOUND))
    {
        return Err(JourneysError::NotFound {
            path: path.as_str().to_owned(),
        });
    }
    let text = report
        .and_then(wire::Get::text)
        .ok_or_else(|| JourneysError::BoardFailed {
            command: "get",
            code: None,
            message: "Board printed no text for the record".to_owned(),
        })?;
    Ok(RecordText {
        schema: JOURNEY_RECORD.to_owned(),
        path: path.as_str().to_owned(),
        text,
    })
}
