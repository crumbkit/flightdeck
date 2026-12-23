//! One journey run's evidence, for the Journeys page's transcript and
//! filmstrip.
//!
//! [`run`] reads the run's `steps` record with one `board get`, then every
//! command's output with one more, and finds the run's folder on this Mac
//! with [`super::local::find`]. It returns one `flightdeck/journey-run/v1`
//! document: each step's verdict, checks and commands with their output as
//! text, and each `shot:` screenshot with where its picture comes from.
//! [`shot`] returns one screenshot's bytes: from the board when the board
//! holds it, as it does for a failed step, or else from the run's folder.
//!
//! Each path is checked before Board runs: an [`EvidencePath`] is a steps
//! record under `/suites/journeys-<app>/evidence/`, and a [`ShotName`] is
//! one file name that ends in `.png`. The page never sends a folder.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use crumbkit_process::Cancel;
use serde::{Deserialize, Serialize};

use super::local::{self, RunFolder};
use super::{JourneysError, each, wire};
use crate::spawn::{AppName, BoardPath, BoardQuery};
use crate::workflows::Board;

/// The schema id of the reply of `GET /api/journeys/run`.
pub const JOURNEY_RUN: &str = "flightdeck/journey-run/v1";

/// The most characters of an evidence path or a screenshot's name.
const NAME_LIMIT: usize = 512;

/// The path of one journey's `steps` record in a run's evidence,
/// `/suites/journeys-<app>/evidence/<run>/<case>/steps`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvidencePath {
    path: BoardPath,
    folder: String,
}

impl EvidencePath {
    /// Returns the path `text`, or `None` when it is not a steps record's
    /// path under an app's evidence folder, or holds a `.` or `..` segment.
    #[must_use]
    pub fn new(text: &str) -> Option<Self> {
        if text.len() > NAME_LIMIT {
            return None;
        }
        let rest = text.strip_prefix("/suites/journeys-")?;
        let (app, rest) = rest.split_once('/')?;
        AppName::new(app)?;
        let (run, case) = rest
            .strip_prefix("evidence/")?
            .strip_suffix("/steps")?
            .split_once('/')?;
        if ![run, case].iter().all(|segment| plain(segment)) {
            return None;
        }
        let path = BoardPath::new(text)?;
        let folder = text.strip_suffix("/steps")?.to_owned();
        Some(Self { path, folder })
    }

    /// Returns the path as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.path.as_str()
    }

    /// Returns the board path of a file in the same folder as the steps
    /// record.
    fn beside(&self, name: &ShotName) -> Option<BoardPath> {
        BoardPath::new(&format!("{}/{}", self.folder, name.as_str()))
    }
}

/// Returns whether `segment` is one plain path segment: letters, digits,
/// `-`, `_` and `.`, and neither `.` nor `..`.
fn plain(segment: &str) -> bool {
    !segment.is_empty()
        && segment != "."
        && segment != ".."
        && segment
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}

/// The file name of one `shot:` screenshot, such as `queue-before.png`: one
/// plain segment that ends in `.png` and does not start with `.`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ShotName(String);

impl ShotName {
    /// Returns the name `text`, or `None` when it is a path, starts with
    /// `.`, or does not end in `.png`.
    #[must_use]
    pub fn new(text: &str) -> Option<Self> {
        (text.len() <= NAME_LIMIT
            && plain(text)
            && !text.starts_with('.')
            && text.len() > ".png".len()
            && text.ends_with(".png"))
        .then(|| Self(text.to_owned()))
    }

    /// Returns the name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The reply of `GET /api/journeys/run`: one journey's run, step by step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JourneyRun {
    /// The schema id, [`JOURNEY_RUN`].
    pub schema: String,
    /// The steps record's path.
    pub evidence: String,
    /// The journey's path, as the run names it.
    pub journey: String,
    /// When the run started, as RFC 3339, or null.
    pub started: Option<String>,
    /// When the run finished, as RFC 3339, or null.
    pub finished: Option<String>,
    /// The run folder on this Mac that the pictures of passing steps come
    /// from, or null when this Mac holds none.
    pub folder: Option<String>,
    /// The bytes the board holds of the run: every command's output and
    /// each failed step's screenshot.
    pub committed: u64,
    /// The bytes of the files in the run's folder on this Mac, or null
    /// when this Mac holds no folder of the run.
    pub kept_here: Option<u64>,
    /// The values the run kept, such as `subject`, by name, each as text.
    /// A step's heading names one as `{subject}`.
    pub vars: BTreeMap<String, String>,
    /// The steps, in the order the run took them.
    pub steps: Vec<RunStep>,
}

impl JourneyRun {
    /// Returns the reply as JSON.
    #[must_use]
    pub fn to_json(&self) -> Vec<u8> {
        // serde_json fails only on a map key that is not a string.
        serde_json::to_vec(self).unwrap_or_default()
    }
}

/// One step of a run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunStep {
    /// The step's id, its heading as a slug, or `before` or `after`.
    pub id: String,
    /// `pass`, `fail`, `blocked`, `skipped` or `unjudged` today.
    pub verdict: String,
    /// Why the step was blocked, or null.
    pub reason: Option<String>,
    /// Who was at fault for a failed step: `product`, `journey` or
    /// `environment`, or null.
    pub cause: Option<String>,
    /// The shared steps record that the step comes from, or null for the
    /// journey's own step.
    pub source: Option<String>,
    /// Each check and whether it held: true, false, or null when no one
    /// judged it.
    pub checks: Vec<RunCheck>,
    /// Each command with its exit status and output.
    pub commands: Vec<RunCommand>,
    /// Each `shot:` screenshot, with where its picture comes from.
    pub shots: Vec<Shot>,
}

/// One check of a step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunCheck {
    /// The check's line, such as `1: ? 0` or `see: button "Sign in"`.
    pub line: String,
    /// Whether it held, or null when no one judged it.
    pub ok: Option<bool>,
}

/// One command of a step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunCommand {
    /// The command line as it ran.
    pub command: String,
    /// Its exit status, or null when it did not end.
    pub status: Option<i64>,
    /// Whether its output was cut at the runner's limit.
    pub truncated: bool,
    /// Its standard output.
    pub stdout: Output,
    /// Its standard error.
    pub stderr: Output,
}

/// One stream of a command.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Output {
    /// The text, with control characters other than newlines and tabs
    /// removed, or null when the stream was empty or the board lacks it.
    pub text: Option<String>,
    /// Whether the run names a file that the board does not hold.
    pub missing: bool,
}

/// One `shot:` screenshot of a step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shot {
    /// The screenshot's file name, such as `queue-before.png`.
    pub file: String,
    /// Where its picture comes from: `board` or `this-mac`, or null when
    /// there is none.
    pub from: Option<String>,
    /// Why there is no picture: `not-taken` when the run found no file,
    /// `no-folder` when this Mac holds no folder of the run, and
    /// `not-in-folder` when the folder lacks the file. Null with a picture.
    pub why: Option<String>,
}

/// Returns `text` without its control characters, other than newlines and
/// tabs.
fn printable(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect()
}

/// Reads the run's steps record and returns it parsed.
fn steps_record(
    board: &Board,
    evidence: &EvidencePath,
    stop: &Cancel,
) -> Result<wire::StepsRecord, JourneysError> {
    let mut reports: Vec<wire::Files> = each(
        board,
        &[BoardQuery::Files(vec![evidence.path.clone()])],
        wire::GET,
        "get",
        None,
        stop,
    )?;
    let files = reports.pop().map(wire::Files::by_path).unwrap_or_default();
    let text = files
        .get(evidence.as_str())
        .and_then(|file| file.text.clone())
        .ok_or_else(|| JourneysError::NotFound {
            path: evidence.as_str().to_owned(),
        })?;
    serde_json::from_str(&text).map_err(|_| JourneysError::BoardFailed {
        command: "get",
        code: None,
        message: format!("{} is not a journey run's steps record", evidence.as_str()),
    })
}

/// Returns the run folder on this Mac of `record`, when `runs` names the
/// folder of journey runs.
fn folder_of(record: &wire::StepsRecord, runs: Option<&Path>) -> Option<RunFolder> {
    local::find(runs?, &record.journey, record.started.as_deref()?)
}

/// Reads the run whose steps record is at `evidence`, with the pictures of
/// passing steps from the run folder under `runs`.
///
/// # Errors
///
/// Returns [`JourneysError::BoardMissing`] when Board will not start,
/// [`JourneysError::NotFound`] when the board holds no steps record there,
/// and [`JourneysError::BoardFailed`] when a call fails or the record is no
/// run's.
pub fn run(
    board: &Board,
    evidence: &EvidencePath,
    runs: Option<&Path>,
    stop: &Cancel,
) -> Result<JourneyRun, JourneysError> {
    let record = steps_record(board, evidence, stop)?;
    let folder = folder_of(&record, runs);
    let shots: Vec<Vec<Shot>> = record
        .steps
        .iter()
        .map(|step| shots_of(step, folder.as_ref()))
        .collect();
    // The board holds a failed step's screenshot beside the steps record,
    // so the same call reads it, to count its bytes.
    let committed_shots: Vec<BoardPath> = shots
        .iter()
        .flatten()
        .filter(|shot| shot.from.as_deref() == Some("board"))
        .filter_map(|shot| ShotName::new(&shot.file))
        .filter_map(|name| evidence.beside(&name))
        .collect();
    let outputs: Vec<BoardPath> = record
        .steps
        .iter()
        .flat_map(|step| &step.commands)
        .flat_map(|command| [&command.stdout, &command.stderr])
        .filter_map(|path| path.as_deref())
        .filter(|path| path.starts_with(&format!("{}/", evidence.folder)))
        .filter_map(BoardPath::new)
        .chain(committed_shots.iter().cloned())
        .collect();
    let files = if outputs.is_empty() {
        HashMap::new()
    } else {
        let mut reports: Vec<wire::Files> = each(
            board,
            &[BoardQuery::Files(outputs)],
            wire::GET,
            "get",
            None,
            stop,
        )?;
        reports.pop().map(wire::Files::by_path).unwrap_or_default()
    };
    let mut committed: u64 = committed_shots
        .iter()
        .filter_map(|path| files.get(path.as_str()))
        .filter_map(|file| file.base64.as_deref())
        .filter_map(decode_base64)
        .map(|bytes| bytes.len() as u64)
        .sum();
    let mut output = |path: &Option<String>| match path {
        None => Output {
            text: None,
            missing: false,
        },
        Some(path) => match files.get(path.as_str()).and_then(|file| file.text.as_ref()) {
            Some(text) => {
                committed += text.len() as u64;
                Output {
                    text: Some(printable(text)),
                    missing: false,
                }
            }
            None => Output {
                text: None,
                missing: true,
            },
        },
    };
    let steps: Vec<RunStep> = record
        .steps
        .iter()
        .zip(shots)
        .map(|(step, shots)| RunStep {
            id: step.id.clone(),
            verdict: step.verdict.clone(),
            reason: step.reason.clone(),
            cause: step.cause.clone(),
            source: step.from.clone(),
            checks: step
                .checks
                .iter()
                .map(|check| RunCheck {
                    line: printable(&check.line),
                    ok: check.ok,
                })
                .collect(),
            commands: step
                .commands
                .iter()
                .map(|command| RunCommand {
                    command: printable(&command.command),
                    status: command.status,
                    truncated: command.truncated.unwrap_or(false),
                    stdout: output(&command.stdout),
                    stderr: output(&command.stderr),
                })
                .collect(),
            shots,
        })
        .collect();
    Ok(JourneyRun {
        schema: JOURNEY_RUN.to_owned(),
        evidence: evidence.as_str().to_owned(),
        journey: record.journey.clone(),
        started: record.started.clone(),
        finished: record.finished.clone(),
        kept_here: folder.as_ref().map(RunFolder::bytes),
        folder: folder.map(|folder| folder.path().display().to_string()),
        committed,
        vars: record
            .vars
            .iter()
            .map(|(key, value)| {
                let text = value
                    .as_str()
                    .map_or_else(|| value.to_string(), str::to_owned);
                (printable(key), printable(&text))
            })
            .collect(),
        steps,
    })
}

/// Returns the screenshots of `step`: a failed step's from the board, and
/// any other's from the run's folder on this Mac.
fn shots_of(step: &wire::StepRecord, folder: Option<&RunFolder>) -> Vec<Shot> {
    step.checks
        .iter()
        .filter_map(|check| {
            let name = check.line.strip_prefix("shot: ")?;
            let file = check.file.clone().unwrap_or_else(|| format!("{name}.png"));
            let shot = |from: Option<&str>, why: Option<&str>| Shot {
                file: file.clone(),
                from: from.map(str::to_owned),
                why: why.map(str::to_owned),
            };
            if check.file.is_none() {
                return Some(shot(None, Some("not-taken")));
            }
            if step.verdict == "fail" {
                return Some(shot(Some("board"), None));
            }
            Some(match (folder, ShotName::new(&file)) {
                (None, _) => shot(None, Some("no-folder")),
                (Some(folder), Some(name)) if folder.has(&name) => shot(Some("this-mac"), None),
                (Some(_), _) => shot(None, Some("not-in-folder")),
            })
        })
        .collect()
}

/// Returns the bytes of the screenshot `name` of the run at `evidence`:
/// the board's copy when it holds one, or else the run folder's under
/// `runs`.
///
/// # Errors
///
/// Returns [`JourneysError::BoardMissing`] when Board will not start,
/// [`JourneysError::ShotNotFound`] when neither holds the picture, and
/// [`JourneysError::BoardFailed`] when a call fails.
pub fn shot(
    board: &Board,
    evidence: &EvidencePath,
    name: &ShotName,
    runs: Option<&Path>,
    stop: &Cancel,
) -> Result<Vec<u8>, JourneysError> {
    let beside = evidence.beside(name).ok_or(JourneysError::ShotName)?;
    let mut reports: Vec<wire::Files> = each(
        board,
        &[BoardQuery::Files(vec![
            beside.clone(),
            evidence.path.clone(),
        ])],
        wire::GET,
        "get",
        None,
        stop,
    )?;
    let files = reports.pop().map(wire::Files::by_path).unwrap_or_default();
    if let Some(bytes) = files
        .get(beside.as_str())
        .and_then(|file| file.base64.as_deref())
        .and_then(decode_base64)
    {
        return Ok(bytes);
    }
    let record: Option<wire::StepsRecord> = files
        .get(evidence.as_str())
        .and_then(|file| file.text.as_deref())
        .and_then(|text| serde_json::from_str(text).ok());
    record
        .as_ref()
        .and_then(|record| folder_of(record, runs))
        .and_then(|folder| folder.picture(name))
        .ok_or_else(|| JourneysError::ShotNotFound {
            file: name.as_str().to_owned(),
        })
}

/// Returns the bytes of standard base64 `text`, with or without padding,
/// or `None` when it is not base64.
fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let value = |byte: u8| match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    };
    let digits: Vec<u8> = text
        .trim_end_matches('=')
        .bytes()
        .filter(|byte| !byte.is_ascii_whitespace())
        .map(value)
        .collect::<Option<_>>()?;
    if digits.len() % 4 == 1 {
        return None;
    }
    let mut bytes = Vec::with_capacity(digits.len() * 3 / 4);
    for chunk in digits.chunks(4) {
        let mut word: u32 = 0;
        for (n, digit) in chunk.iter().enumerate() {
            word |= u32::from(*digit) << (18 - 6 * n);
        }
        let [_, a, b, c] = word.to_be_bytes();
        bytes.extend([a, b, c].into_iter().take(chunk.len() - 1));
    }
    Some(bytes)
}

#[cfg(unix)]
#[cfg(test)]
mod tests;
