//! The documents of Board that the journeys page reads: `board query
//! --json` of the journey records, `board get --json` of one record, and the
//! journeys plugin's `tree` output inside a `board/call-report/v2`.
//!
//! The tree's structs follow the plugin's output field for field, and
//! flightdeck sends them on as they are, so the page reads the plugin's
//! shape. No struct denies unknown fields, so a field that the plugin adds
//! later is dropped rather than refused.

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

/// The files that `board get --json` printed.
#[derive(Deserialize)]
pub(super) struct Get {
    data: Vec<Got>,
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

/// What a node of the tree stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeKind {
    /// An entry point: a command or a route.
    Entry,
    /// A shared steps record that journeys include with `use:`.
    Steps,
    /// A step heading that two or more journeys share at the same place.
    Step,
    /// One journey record.
    Journey,
}

/// One node of an app's tree.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Node {
    /// What the node stands for.
    pub kind: NodeKind,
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

/// How a journey drives its app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Surface {
    /// Commands in a shell.
    Cli,
    /// A browser.
    Web,
    /// HTTP requests.
    Api,
}

/// The most that a run of a journey changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Changes {
    /// It changes nothing.
    Reads,
    /// It creates or edits data that its After section removes.
    Writes,
    /// It removes something it did not create.
    Destroys,
}

/// A journey node's facts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Journey {
    /// How it drives the app.
    pub surface: Surface,
    /// The most a run changes.
    pub changes: Changes,
    /// The newest result for the journey, or null when it never ran.
    pub last: Option<Last>,
}

/// What a run's result says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    /// Every step passed.
    Pass,
    /// A step failed.
    Fail,
    /// The run could not finish the journey.
    Error,
    /// The journey did not run; a note that starts `blocked:` says it was
    /// blocked.
    Skipped,
}

/// The newest result for a journey.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Last {
    /// The run record's path.
    pub run: String,
    /// What the result says.
    pub outcome: Outcome,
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
