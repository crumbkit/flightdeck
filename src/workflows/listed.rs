//! The types of `flightdeck workflows list`: one row per graph, the rail's
//! counts, and the listing and JSON that the command and the page's route
//! print.

use std::fmt;

use crumbkit::{Listing, Page, Row};
use schemars::JsonSchema;
use serde::Serialize;

use crate::screen::{self, PAGE};

/// Whether Flightdeck draws a graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum GraphStatus {
    /// The record passes its schema and the check, so the page draws it.
    Ok,
    /// Board marks the record degraded, or flightdeck cannot read it, so
    /// the page draws no graph and shows the code.
    Degraded,
    /// The check finds problems, so the page lists them and draws no graph.
    Problems,
}

impl fmt::Display for GraphStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Ok => "ok",
            Self::Degraded => "degraded",
            Self::Problems => "problems",
        })
    }
}

/// One graph, as the Workflows rail and switch name it.
#[derive(Clone, Debug, Serialize, JsonSchema)]
pub struct GraphRow {
    /// The graph's slug, the last part of its path.
    pub slug: String,
    /// The graph's title, or null when flightdeck cannot read the record.
    pub title: Option<String>,
    /// The path of the record or file the graph reads, or null.
    pub subject: Option<String>,
    /// When the reading was written, or null.
    pub made: Option<String>,
    /// The number of nodes, or null.
    pub nodes: Option<usize>,
    /// Whether Flightdeck draws the graph.
    pub status: GraphStatus,
    /// Board's code, or flightdeck's, of a degraded record, or null.
    pub code: Option<String>,
    /// The number of problems that the check finds.
    pub problems: usize,
}

impl GraphRow {
    /// Whether the page draws no graph for the row, because Board marks
    /// it degraded or the check finds problems.
    pub(super) fn holds_problem(&self) -> bool {
        self.status != GraphStatus::Ok
    }
}

impl Row for GraphRow {
    const COLUMNS: &'static [&'static str] = &["slug", "title", "nodes", "status", "problems"];
    const LONG_COLUMNS: &'static [&'static str] = &["subject", "made", "code"];
    // A person copies the slug into `flightdeck workflows show`.
    const UNCUT_COLUMNS: &'static [&'static str] = &["slug"];
}

/// What the Workflows rail entry says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ListSummary {
    /// The number of graphs.
    pub graphs: usize,
    /// The number of graphs that Flightdeck draws.
    pub drawn: usize,
}

impl fmt::Display for ListSummary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} graphs, {} drawn", self.graphs, self.drawn)
    }
}

/// The document of the Workflows rail and switch.
#[derive(Clone, Debug)]
pub struct WorkflowsList {
    /// One row per graph, in the order of their paths.
    pub rows: Vec<GraphRow>,
    /// The counts.
    pub summary: ListSummary,
}

impl WorkflowsList {
    /// Returns the list as the listing that `flightdeck workflows list`
    /// prints with `page`, in JSON when `json` is true. Text without
    /// `--limit` or `--all` fits one screen, the graphs that Flightdeck
    /// does not draw first.
    #[must_use]
    pub fn listing(self, page: &Page<PAGE>, json: bool) -> Listing<GraphRow, ListSummary> {
        screen::shown(self.rows, page, json, GraphRow::holds_problem)
            .described("graphs")
            .singular("graph")
            .summary(self.summary)
    }

    /// Returns the list as the JSON that `flightdeck workflows list --json
    /// --full` prints, which the page's route sends.
    #[must_use]
    pub fn to_json(&self) -> Vec<u8> {
        /// The listing's document with every field.
        #[derive(Serialize)]
        struct Whole<'a> {
            schema: &'static str,
            data: &'a [GraphRow],
            total: usize,
            truncated: bool,
            summary: &'a ListSummary,
        }
        // serde_json fails only on a map key that is not a string, and the
        // document's keys are all strings.
        serde_json::to_vec(&Whole {
            schema: "flightdeck/workflows-list/v1",
            data: &self.rows,
            total: self.rows.len(),
            truncated: false,
            summary: &self.summary,
        })
        .unwrap_or_default()
    }
}
