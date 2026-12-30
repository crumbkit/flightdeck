//! The types of `flightdeck workspaces list`: one row per workspace, the
//! header's counts, and the listing and JSON that the command and the
//! page's route print.

use std::collections::BTreeMap;
use std::fmt;

use crumbkit::{Listing, Page, Row, Shown};
use schemars::JsonSchema;
use serde::{Serialize, Serializer};

use super::{MxvError, WORKSPACES_LIST, schema_id};
use crate::screen::{self, PAGE};

/// One route that the proxy serves for a workspace.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct RouteLink {
    /// The route's name in the workspace's manifest.
    pub route: String,
    /// The URL that serves the route.
    pub url: String,
    /// The unit that listens on the route's port, or null when none does.
    pub unit: Option<String>,
}

/// One unit's name, state and exit code.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct UnitState {
    /// The unit's name in the manifest.
    pub name: String,
    /// The unit's state as `mxv status` reports it, such as `running`.
    pub state: String,
    /// The exit code of an exited unit, left out when mxv reports none. A
    /// unit that exited with 0 finished; mxv counts any other exit as a
    /// problem.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<i64>,
}

/// Whether the proxy's routes could be read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum Routes {
    /// `mxv proxy status` answered, so each workspace's routes are known.
    Available,
    /// `mxv proxy status` failed, so no workspace shows a route.
    Unavailable {
        /// Why the routes could not be read.
        reason: String,
    },
}

/// One local workspace, as the Workspaces page draws its card.
#[derive(Clone, Debug, Serialize, JsonSchema)]
pub struct WorkspaceRow {
    /// The workspace's name.
    pub name: String,
    /// The branch that the workspace's checkouts were created on, or null
    /// when mxv cannot read the workspace's record.
    pub branch: Option<String>,
    /// The folder of each checkout, which is its repository's name.
    #[serde(serialize_with = "checkouts_or_none")]
    pub checkouts: Vec<String>,
    /// The host port that the workspace holds for each named port.
    pub ports: BTreeMap<String, u16>,
    /// Why mxv cannot read the workspace's record, or null when it can.
    pub problem: Option<String>,
    /// Each route that the proxy serves for the workspace.
    pub routes: Vec<RouteLink>,
    /// The number of units that the workspace's manifest declares, or null
    /// when `mxv status` failed or the manifest is broken and mxv lists no
    /// unit.
    pub declared: Option<usize>,
    /// The number of units that are running, or null when `mxv status`
    /// failed or the manifest is broken and mxv lists no unit. A unit that is starting, stopping
    /// or restarting is not counted.
    pub running: Option<usize>,
    /// Whether `mxv reclaim` leaves the workspace running, or null when
    /// `mxv status` failed.
    pub pinned: Option<bool>,
    /// Each unit with its state, or null when `mxv status` failed or the
    /// manifest is broken and mxv lists no unit.
    pub units: Option<Vec<UnitState>>,
    /// Why `mxv status` failed for this workspace, or why mxv cannot use
    /// its manifest when it lists no unit, or null when it answered with
    /// the units.
    pub status_error: Option<MxvError>,
}

/// The checkouts of a workspace that has none, which read `none` in text
/// and stay an empty array in JSON.
struct NoCheckouts;

impl fmt::Display for NoCheckouts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("none")
    }
}

impl Shown for NoCheckouts {
    fn json<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(std::iter::empty::<&str>())
    }
}

/// Serializes `checkouts` as an array, except that an empty one reads
/// `none` in a text cell. crumbkit's table leaves out a column whose cells
/// are all empty, so the text would otherwise not say that no workspace has
/// a checkout.
fn checkouts_or_none<S: Serializer>(
    checkouts: &[String],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    if checkouts.is_empty() {
        crumbkit::shown::serialize(&NoCheckouts, serializer)
    } else {
        checkouts.serialize(serializer)
    }
}

impl WorkspaceRow {
    /// Whether mxv cannot read the workspace's record or status, or a unit
    /// exited without code 0, as the page draws a failed unit.
    pub(super) fn holds_problem(&self) -> bool {
        self.problem.is_some()
            || self.status_error.is_some()
            || self
                .units
                .iter()
                .flatten()
                .any(|unit| unit.state == "exited" && unit.code != Some(0))
    }
}

impl Row for WorkspaceRow {
    const COLUMNS: &'static [&'static str] = &["name", "branch", "running", "declared", "pinned"];
    const LONG_COLUMNS: &'static [&'static str] = &["checkouts", "problem"];
    // A person copies the name into `flightdeck workspaces show`.
    const UNCUT_COLUMNS: &'static [&'static str] = &["name"];
}

/// What the Workspaces page's header says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ListSummary {
    /// The target that the workspaces belong to: `local`, this machine.
    pub target: &'static str,
    /// The number of workspaces.
    pub workspaces: usize,
    /// The number of workspaces with at least one unit running, starting,
    /// stopping or restarting.
    pub running: usize,
    /// The number of workspaces that declare units and have none running,
    /// starting, stopping or restarting.
    pub stopped: usize,
    /// Whether the proxy's routes could be read.
    pub routes: Routes,
}

impl fmt::Display for ListSummary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: {} running, {} stopped",
            self.target, self.running, self.stopped
        )?;
        if let Routes::Unavailable { reason } = &self.routes {
            write!(f, "\nroutes unavailable: {reason}")?;
        }
        Ok(())
    }
}

/// The document of the Workspaces page: one row per workspace and the
/// counts of its header.
#[derive(Clone, Debug)]
pub struct WorkspacesList {
    /// One row per workspace, in the order mxv lists them.
    pub rows: Vec<WorkspaceRow>,
    /// The header's counts and the state of the routes.
    pub summary: ListSummary,
}

impl WorkspacesList {
    /// Returns the list as the listing that `flightdeck workspaces list`
    /// prints with `page`, in JSON when `json` is true. Text without
    /// `--limit` or `--all` fits one screen, the workspaces with a problem
    /// first.
    #[must_use]
    pub fn listing(self, page: &Page<PAGE>, json: bool) -> Listing<WorkspaceRow, ListSummary> {
        screen::shown(self.rows, page, json, WorkspaceRow::holds_problem)
            .described("workspaces")
            .singular("workspace")
            .summary(self.summary)
    }

    /// Returns the list as the JSON that `flightdeck workspaces list
    /// --json --full` prints, which the page's route sends.
    #[must_use]
    pub fn to_json(&self) -> Vec<u8> {
        /// The listing's document with every field.
        #[derive(Serialize)]
        struct Whole<'a> {
            schema: String,
            data: &'a [WorkspaceRow],
            total: usize,
            truncated: bool,
            summary: &'a ListSummary,
        }
        // serde_json fails only on a map key that is not a string, and the
        // document's keys are all strings.
        serde_json::to_vec(&Whole {
            schema: schema_id(WORKSPACES_LIST.component(), WORKSPACES_LIST.name()),
            data: &self.rows,
            total: self.rows.len(),
            truncated: false,
            summary: &self.summary,
        })
        .unwrap_or_default()
    }
}
