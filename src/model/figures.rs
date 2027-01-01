//! What each command costs the agents that call it, computed from the tool's
//! `usage.jsonl` log.

use std::collections::HashMap;

use serde::Serialize;
use serde::de::DeserializeOwned;

use super::command::CommandPath;
use super::day::Day;
use super::documents::{Listing, is_document};
use crate::spawn::OwnRuns;

/// Reads `stdout` as the listing whose id ends with `/<name>/v1`.
pub(super) fn read_listing<T: DeserializeOwned>(stdout: &[u8], name: &str) -> Option<Listing<T>> {
    let listing: Listing<T> = serde_json::from_slice(stdout).ok()?;
    is_document(listing.schema(), name).then_some(listing)
}

/// The words of the command that prints the figures (retained for checking
/// legacy built-in groupings).
pub(super) const FIGURES_COMMAND: [&str; 3] = ["self", "figures", "list"];

/// The commands that legacy loaders ran as the person.
const LOADER_QUERIES: [&str; 3] = ["self figures list", "self usage", "self runs list"];

/// The largest count that the page reads exactly, 2^53 - 1, JavaScript's
/// `Number.MAX_SAFE_INTEGER`.
const MOST_SAFE: u64 = 9_007_199_254_740_991;

/// Returns true when the page reads `count` exactly.
pub(super) const fn is_safe(count: u64) -> bool {
    count <= MOST_SAFE
}

/// The figures of one command's runs. Each figure is `None` when the tool
/// does not report it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Figures {
    runs: u64,
    help_pages: Option<u64>,
    help_before: Option<u64>,
    refused: Option<u64>,
    failed: Option<u64>,
    p50_ms: Option<u64>,
    p95_ms: Option<u64>,
    p50_out_bytes: Option<u64>,
    p95_out_bytes: Option<u64>,
}

impl Figures {
    #[expect(
        clippy::too_many_arguments,
        reason = "constructs Figures directly from aggregated usage.jsonl counts"
    )]
    pub(super) const fn from_parts(
        runs: u64,
        help_pages: Option<u64>,
        help_before: Option<u64>,
        refused: Option<u64>,
        failed: Option<u64>,
        p50_ms: Option<u64>,
        p95_ms: Option<u64>,
        p50_out_bytes: Option<u64>,
        p95_out_bytes: Option<u64>,
    ) -> Self {
        Self {
            runs,
            help_pages,
            help_before,
            refused,
            failed,
            p50_ms,
            p95_ms,
            p50_out_bytes,
            p95_out_bytes,
        }
    }

    #[must_use]
    pub const fn runs(&self) -> u64 {
        self.runs
    }

    #[must_use]
    pub const fn help_pages(&self) -> Option<u64> {
        self.help_pages
    }

    #[must_use]
    pub const fn help_before(&self) -> Option<u64> {
        self.help_before
    }

    #[must_use]
    pub const fn refused(&self) -> Option<u64> {
        self.refused
    }

    #[must_use]
    pub const fn failed(&self) -> Option<u64> {
        self.failed
    }

    #[must_use]
    pub const fn p50_ms(&self) -> Option<u64> {
        self.p50_ms
    }

    #[must_use]
    pub const fn p95_ms(&self) -> Option<u64> {
        self.p95_ms
    }

    #[must_use]
    pub const fn p50_out_bytes(&self) -> Option<u64> {
        self.p50_out_bytes
    }

    #[must_use]
    pub const fn p95_out_bytes(&self) -> Option<u64> {
        self.p95_out_bytes
    }
}

/// What a usage finding is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingKind {
    RetryAfterFailure,
    IdenticalRepeat,
    SlowCommand,
    HelpLoop,
    UsageError,
    HeavyOutput,
    Other,
}

/// One usage finding about a command.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Finding {
    kind: FindingKind,
    runs: u64,
    code: Option<String>,
    p95_ms: Option<u64>,
    p95_out_bytes: Option<u64>,
}

impl Finding {
    pub(super) const fn from_parts(
        kind: FindingKind,
        runs: u64,
        code: Option<String>,
        p95_ms: Option<u64>,
        p95_out_bytes: Option<u64>,
    ) -> Self {
        Self {
            kind,
            runs,
            code,
            p95_ms,
            p95_out_bytes,
        }
    }

    #[must_use]
    pub const fn kind(&self) -> FindingKind {
        self.kind
    }

    #[must_use]
    pub const fn runs(&self) -> u64 {
        self.runs
    }

    #[must_use]
    pub fn code(&self) -> Option<&str> {
        self.code.as_deref()
    }

    #[must_use]
    pub const fn p95_ms(&self) -> Option<u64> {
        self.p95_ms
    }

    #[must_use]
    pub const fn p95_out_bytes(&self) -> Option<u64> {
        self.p95_out_bytes
    }
}

/// What a command costs the agents that call it: its figures and findings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Cost {
    figures: Figures,
    findings: Option<Vec<Finding>>,
}

impl Cost {
    #[must_use]
    pub const fn figures(&self) -> &Figures {
        &self.figures
    }

    #[must_use]
    pub fn findings(&self) -> Option<&[Finding]> {
        self.findings.as_deref()
    }
}

/// The figures of each command, by its path, and the day they start.
#[derive(Debug, Default)]
pub(super) struct FiguresList {
    by_command: HashMap<String, Figures>,
    since: Option<Day>,
}

impl FiguresList {
    pub(super) const fn from_parts(
        by_command: HashMap<String, Figures>,
        since: Option<Day>,
    ) -> Self {
        Self { by_command, since }
    }

    pub(super) const fn since(&self) -> Option<Day> {
        self.since
    }

    pub(super) fn cost(&self, path: &CommandPath, usage: Option<&Usage>) -> Option<Cost> {
        let path = path.to_string();
        let figures = self.by_command.get(&path)?.clone();
        Some(Cost {
            figures,
            findings: usage.map(|usage| usage.about(&path)),
        })
    }
}

/// The usage findings by command path.
#[derive(Debug, Default)]
pub(super) struct Usage {
    by_command: HashMap<String, Vec<Finding>>,
}

impl Usage {
    pub(super) const fn from_parts(by_command: HashMap<String, Vec<Finding>>) -> Self {
        Self { by_command }
    }

    fn about(&self, path: &str) -> Vec<Finding> {
        self.by_command.get(path).cloned().unwrap_or_default()
    }
}

pub(super) fn tool_prefix(tool: &str) -> String {
    format!("{tool}::")
}

pub(super) fn without_tool(code: String, prefix: &str) -> String {
    match code.strip_prefix(prefix) {
        Some(rest) => rest.to_owned(),
        None => code,
    }
}

const BUILT_IN_GROUPS: [&str; 4] = ["commands", "schemas", "self", "aliases"];

pub(super) fn is_built_in(path: &CommandPath) -> bool {
    path.words()
        .first()
        .is_some_and(|word| BUILT_IN_GROUPS.contains(&word.as_str()))
}

pub(super) fn is_loader_query(command: &str) -> bool {
    LOADER_QUERIES.contains(&command)
}

pub(super) fn counts(command: &str, own: OwnRuns) -> bool {
    own == OwnRuns::Excluded || !is_loader_query(command)
}
