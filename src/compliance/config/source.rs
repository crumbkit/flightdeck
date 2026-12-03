//! Where a compliance config comes from: a file, or with `--config
//! board:<path>` a record that [`read_config`] reads with `board get`.

use std::path::{Path, PathBuf};
use std::str::FromStr;

use crumbkit_process::Cancel;
use serde::Deserialize;

use super::super::{BOARD_CONFIG_PREFIX, ComplianceError};
use super::{Config, ConfigProblem, Origin, ProblemKind};
use crate::spawn::{self, BoardAt, BoardLimits, BoardPath, BoardQuery, Exit, Program, Stdout};

/// Where the config comes from: a file, or a record in the board.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfigSource {
    /// A file.
    File(PathBuf),
    /// A record in the board, such as
    /// `/projects/flightdeck/compliance/crumbverse.toml`.
    Board(BoardPath),
}

impl FromStr for ConfigSource {
    type Err = String;

    /// Reads `board:<path>` as a record in the board, whose path starts
    /// with `/`, and anything else as a file. A file whose name starts with
    /// `board:` is named `./board:<name>`.
    fn from_str(text: &str) -> Result<Self, String> {
        match text.strip_prefix(BOARD_CONFIG_PREFIX) {
            Some(path) => BoardPath::new(path).map(Self::Board).ok_or_else(|| {
                format!("{BOARD_CONFIG_PREFIX} names a board path, which starts with /, such as board:/projects/compliance.toml")
            }),
            None => Ok(Self::File(PathBuf::from(text))),
        }
    }
}

/// The Board that a build or a fetch runs, and the board a config record is
/// read from.
#[derive(Clone, Debug)]
pub struct BoardAccess {
    /// Board, or `None` when it cannot be found the same way from every
    /// directory.
    pub program: Option<Program>,
    /// The board a config record is read from.
    pub at: BoardAt,
    /// The directory flightdeck started in, which a config record's paths
    /// are read from; the current directory when `None`.
    pub launch: Option<PathBuf>,
}

impl BoardAccess {
    /// No Board, for a build or a fetch whose config is a file and names no
    /// board source.
    #[must_use]
    pub const fn none() -> Self {
        Self {
            program: None,
            at: BoardAt::Personal,
            launch: None,
        }
    }
}

/// A config the build or the fetch can use, with the directory its paths
/// are read from and the record it came from.
pub(in crate::compliance) struct Loaded {
    pub(in crate::compliance) config: Config,
    /// The directory that `path` sources and `board` directories are read
    /// from.
    pub(in crate::compliance) base: PathBuf,
    /// The board path of the config record; `None` for a file.
    pub(in crate::compliance) record: Option<String>,
}

/// Reads the config that `source` names, through `board` for a record.
///
/// # Errors
///
/// Returns [`ComplianceError::ConfigInvalid`] when the config cannot be
/// read or used, [`ComplianceError::TrialOutsideRoot`] when its trial
/// folder is not under its root, [`ComplianceError::NoConfig`] when the
/// board does not hold the record or Board refuses it, and
/// [`ComplianceError::NoBoard`] when Board does not start.
pub(in crate::compliance) fn read_config(
    source: &ConfigSource,
    board: &BoardAccess,
) -> Result<Loaded, ComplianceError> {
    let (text, base, record) = match source {
        ConfigSource::File(path) => {
            let text =
                std::fs::read_to_string(path).map_err(|error| ComplianceError::ConfigInvalid {
                    line: None,
                    message: format!("the config cannot be read: {error}"),
                })?;
            let base = path.parent().map_or_else(PathBuf::new, Path::to_path_buf);
            (text, base, None)
        }
        ConfigSource::Board(path) => {
            let text = config_record(path, board)?;
            let base = board.launch.clone().unwrap_or_default();
            (text, base, Some(path.as_str().to_owned()))
        }
    };
    let origin = if record.is_some() {
        Origin::Record
    } else {
        Origin::File
    };
    let config = Config::parse_from(&text, origin).map_err(problem_error)?;
    Ok(Loaded {
        config,
        base,
        record,
    })
}

/// Returns the failure of a config's `problem`.
pub(in crate::compliance) fn problem_error(problem: ConfigProblem) -> ComplianceError {
    let ConfigProblem {
        kind,
        line,
        message,
    } = problem;
    match kind {
        ProblemKind::Invalid => ComplianceError::ConfigInvalid { line, message },
        ProblemKind::TrialOutsideRoot => ComplianceError::TrialOutsideRoot { line, message },
        ProblemKind::GroupUnknown => ComplianceError::GroupUnknown { line, message },
        ProblemKind::GroupOverlap => ComplianceError::GroupOverlap { line, message },
    }
}

/// What `board get --json` prints: each record's text, and each failure.
#[derive(Deserialize)]
struct GetReport {
    schema: String,
    #[serde(default)]
    data: Vec<GotRecord>,
    #[serde(default)]
    failures: Vec<GetFailure>,
}

/// One record that `board get` read.
#[derive(Deserialize)]
struct GotRecord {
    text: Option<String>,
}

/// One path that `board get` could not read.
#[derive(Deserialize)]
struct GetFailure {
    code: String,
    message: String,
}

/// The schema id of what `board get --json` prints.
const GET_REPORT: &str = "board/get-report/v2";

/// Reads the text of the config record at `path` with `board get`.
fn config_record(path: &BoardPath, board: &BoardAccess) -> Result<String, ComplianceError> {
    let shown = match &board.at {
        BoardAt::Personal => "the personal board".to_owned(),
        BoardAt::Directory(directory) => format!("the board at {}", directory.display()),
    };
    let no_config =
        |code: Option<String>, message: String| ComplianceError::NoConfig { code, message };
    let program = board.program.as_ref().ok_or_else(|| ComplianceError::NoBoard {
        message: "PATH holds a relative directory, so board cannot be found the same way from every directory".to_owned(),
    })?;
    let results = spawn::run_board(
        program,
        &board.at,
        &[BoardQuery::Get(path.clone())],
        BoardLimits::new().start(),
        &Cancel::new(),
    );
    let finished = match results.into_iter().next() {
        Some(Ok(finished)) => finished,
        Some(Err(spawn::SpawnError::Start(error))) => {
            return Err(ComplianceError::NoBoard {
                message: error.to_string(),
            });
        }
        Some(Err(spawn::SpawnError::Run(error))) => {
            return Err(no_config(
                None,
                format!(
                    "flightdeck could not follow board get {} to its end: {error}",
                    path.as_str()
                ),
            ));
        }
        None => return Err(no_config(None, "board get did not run".to_owned())),
    };
    let bytes = match (finished.exit(), finished.stdout()) {
        (Exit::TimedOut, _) => {
            return Err(no_config(
                None,
                format!(
                    "board get {} did not answer within {} seconds",
                    path.as_str(),
                    spawn::BOARD_TIME_LIMIT.as_secs()
                ),
            ));
        }
        (_, Stdout::OverLimit) => {
            return Err(no_config(
                None,
                format!(
                    "board get {} printed more than flightdeck reads",
                    path.as_str()
                ),
            ));
        }
        (_, Stdout::Whole(bytes)) => bytes,
    };
    let report = serde_json::from_slice::<GetReport>(bytes)
        .ok()
        .filter(|report| report.schema == GET_REPORT);
    let Some(report) = report else {
        return Err(no_config(
            None,
            format!(
                "board get {} printed no {GET_REPORT} document, so {} is not read",
                path.as_str(),
                path.as_str()
            ),
        ));
    };
    if let Some(failure) = report.failures.into_iter().next() {
        let message = if failure.code == "board::path::not_found" {
            format!("{} is not in {shown}", path.as_str())
        } else {
            format!(
                "Board refused to read {} in {shown}: {}",
                path.as_str(),
                failure.message
            )
        };
        return Err(no_config(Some(failure.code), message));
    }
    report
        .data
        .into_iter()
        .next()
        .and_then(|record| record.text)
        .ok_or_else(|| {
            no_config(
                None,
                format!(
                    "{} in {shown} holds no text that flightdeck reads",
                    path.as_str()
                ),
            )
        })
}
