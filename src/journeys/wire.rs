//! The documents of Board that the journeys page reads: `board query
//! --json` of the journey records, `board get --json` of one record or of
//! a run's evidence files, a run's `steps` record, and the journeys
//! plugin's `tree` output inside a `board/call-report/v2`.
//!
//! The tree's structs follow the plugin's output field for field, and
//! flightdeck sends them on as they are, so the page reads the plugin's
//! shape. No struct denies unknown fields, so a field that the plugin adds
//! later is dropped rather than refused. A node's kind, a journey's surface
//! and changes, and a result's outcome are kept as the words the plugin
//! sent, so a value that a later plugin adds reaches the page, which shows
//! it plainly, instead of making the whole reply unreadable.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The schema id of `board query --json`.
pub(super) const QUERY: &str = "board/query-report/v2";

/// The schema id of `board get --json`.
pub(super) const GET: &str = "board/get-report/v2";

/// The schema id of the report of a plugin's call.
pub(super) const CALL: &str = "board/call-report/v2";

/// The rows of a query, each a list of its columns, the first of which is
/// the record's logical path.
#[derive(Default, Deserialize)]
pub(super) struct Query {
    data: Vec<Vec<Value>>,
}

impl Query {
    /// Returns the logical path of each row.
    pub(super) fn paths(&self) -> impl Iterator<Item = &str> {
        self.data
            .iter()
            .filter_map(|row| row.first().and_then(Value::as_str))
    }
}

/// The files that `board get --json` printed, and each path it refused.
#[derive(Deserialize)]
pub(super) struct Get {
    data: Vec<Got>,
    #[serde(default)]
    failures: Vec<Refused>,
}

/// A path that `board get` refused, by Board's code.
#[derive(Deserialize)]
struct Refused {
    code: Option<String>,
}

/// One file of `board get`.
#[derive(Deserialize)]
struct Got {
    text: Option<String>,
}

impl Get {
    /// Returns the first file's text, or `None` when it has none.
    pub(super) fn text(self) -> Option<String> {
        self.data.into_iter().next().and_then(|got| got.text)
    }

    /// Returns whether Board refused a path with `code`, such as
    /// `board::path::not_found`.
    pub(super) fn refused(&self, code: &str) -> bool {
        self.failures
            .iter()
            .any(|failure| failure.code.as_deref() == Some(code))
    }
}

/// The files that `board get --json` printed for several paths. A path
/// that holds nothing is among the report's failures, which flightdeck
/// reads as the file's absence.
#[derive(Deserialize)]
pub(super) struct Files {
    data: Vec<File>,
}

/// One file of `board get`: its text, or its bytes as base64 when it is
/// not text.
#[derive(Clone, Deserialize)]
pub(super) struct File {
    location: Location,
    pub(super) text: Option<String>,
    pub(super) base64: Option<String>,
}

/// Where a file of `board get` is.
#[derive(Clone, Deserialize)]
struct Location {
    /// The file's logical path, as flightdeck asked for it.
    display: String,
}

impl Files {
    /// Returns each file by its logical path.
    pub(super) fn by_path(self) -> std::collections::HashMap<String, File> {
        self.data
            .into_iter()
            .map(|file| (file.location.display.clone(), file))
            .collect()
    }
}

/// A journey run's `steps` record, as the journeys plugin's `record`
/// writes it: the run's `steps.json` with each command's output replaced
/// by the path of the file that holds it.
#[derive(Deserialize)]
pub(super) struct StepsRecord {
    pub(super) journey: String,
    pub(super) started: Option<String>,
    pub(super) finished: Option<String>,
    /// The values the run kept, such as `subject`, by name.
    #[serde(default)]
    pub(super) vars: std::collections::BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    pub(super) steps: Vec<StepRecord>,
}

/// One step of a steps record.
#[derive(Deserialize)]
pub(super) struct StepRecord {
    pub(super) id: String,
    pub(super) verdict: String,
    pub(super) reason: Option<String>,
    pub(super) cause: Option<String>,
    /// The shared steps record that the step comes from, when it is not the
    /// journey's own.
    pub(super) from: Option<String>,
    #[serde(default)]
    pub(super) checks: Vec<CheckRecord>,
    #[serde(default)]
    pub(super) commands: Vec<CommandRecord>,
}

/// One check of a step. A `shot:` check names its file when the run found
/// it.
#[derive(Deserialize)]
pub(super) struct CheckRecord {
    pub(super) line: String,
    pub(super) ok: Option<bool>,
    pub(super) file: Option<String>,
}

/// One command of a step, with the paths of its output files.
#[derive(Deserialize)]
pub(super) struct CommandRecord {
    pub(super) command: String,
    pub(super) status: Option<i64>,
    pub(super) stdout: Option<String>,
    pub(super) stderr: Option<String>,
    pub(super) truncated: Option<bool>,
}

/// A plugin call's report: the capability's output.
#[derive(Deserialize)]
pub(super) struct Call<T> {
    pub(super) data: CallData<T>,
}

/// The part of a call's report that holds the output.
#[derive(Deserialize)]
pub(super) struct CallData<T> {
    pub(super) output: T,
}

/// The output of `journeys.tree` for one app.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppTree {
    /// The app, the folder's name under `/journeys/`.
    pub app: String,
    /// The app's folder, `/journeys/<app>`.
    pub folder: String,
    /// How many journey records the folder holds.
    pub journeys: usize,
    /// One `entry` node for each distinct entry, by name.
    pub tree: Vec<Node>,
    /// The entry points given that no journey starts at or covers, or null
    /// when flightdeck gave none.
    pub gaps: Option<Vec<String>>,
    /// The journeys or `use:` lines that the plugin could not read.
    pub problems: Vec<Problem>,
}

/// One node of an app's tree.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Node {
    /// What the node stands for: `entry` for an entry point, `steps` for a
    /// shared steps record that journeys include with `use:`, `step` for a
    /// step heading that two or more journeys share at the same place, or
    /// `journey` for one journey record.
    pub kind: String,
    /// The entry's value, a record's file name without `.md`, or a step
    /// heading's slug.
    pub name: String,
    /// The record's path for a steps or journey node, or null.
    pub path: Option<String>,
    /// The record's title, or a step's heading, or null for an entry.
    pub title: Option<String>,
    /// How many journeys are at or below the node.
    pub journeys: usize,
    /// The nodes below, steps first, then steps, then journeys.
    pub children: Vec<Node>,
    /// A journey's facts, on journey nodes only.
    pub journey: Option<Journey>,
}

/// A journey node's facts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Journey {
    /// How it drives the app: `cli`, `web` or `api`.
    pub surface: String,
    /// The most a run changes: `reads`, `writes` or `destroys`.
    pub changes: String,
    /// The newest result for the journey, or null when it never ran.
    pub last: Option<Last>,
}

/// The newest result for a journey.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Last {
    /// The run record's path.
    pub run: String,
    /// What the result says: `pass`, `fail`, `error`, or `skipped`, where a
    /// note that starts `blocked:` says the journey was blocked.
    pub outcome: String,
    /// When the run finished, as RFC 3339, or null when it does not say.
    pub finished: Option<String>,
    /// Why it did not pass, or null.
    pub note: Option<String>,
    /// The path of the journey's `steps.json` in the run's evidence, or
    /// null.
    pub evidence: Option<String>,
}

/// A journey or `use:` line that the plugin could not read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Problem {
    /// The record's path.
    pub path: String,
    /// What is wrong, in the plugin's words.
    pub message: String,
}
