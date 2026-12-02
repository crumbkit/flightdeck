//! The board column: where a column's report comes from, and what the
//! record beside a board's report says of its newest fetch.

use schemars::JsonSchema;
use serde::Serialize;

use super::super::config::Repository;
use super::super::fetch::record::{BoardFetchRecord, Record};
use super::{BranchRun, Inputs, Read, ReportState, RepositoryColumn, utc};

/// Where a column's report comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// A repository, whose CI run or file gives its report.
    #[default]
    Repository,
    /// A board, whose own `board rules report` gives its report.
    Board,
}

impl Place {
    /// Whether the place is a repository, which the document leaves out.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's skip_serializing_if passes a reference"
    )]
    pub(super) fn is_repository(&self) -> bool {
        *self == Self::Repository
    }
}

/// The kind of machine that both read a board's report and built the
/// document, which the page names as "this Mac" or "this machine".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Machine {
    /// A Mac.
    Mac,
    /// Any other machine.
    Other,
}

impl Machine {
    /// The kind of machine this build runs on.
    const fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::Mac
        } else {
            Self::Other
        }
    }
}

/// The newest board fetch of a column, which Board refused.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct FetchFailure {
    /// Board's code, such as `board::query::timeout`, or flightdeck's own,
    /// such as `flightdeck::output::over_budget`.
    pub code: String,
    /// When the refused fetch ran, in UTC.
    pub fetched_at: String,
    /// When the last report, which the fetch kept, was made; null when no
    /// report is kept.
    pub report_generated: Option<String>,
}

/// Places `column` on the board when `repository`'s source is a board, and
/// copies into it what the record beside its report says: Board's refusal
/// of a board's newest report, whether the build's machine read it, or a
/// repository's runs, at the build's time.
pub(super) fn place(
    column: &mut RepositoryColumn,
    repository: &Repository,
    read: &Read,
    inputs: &Inputs,
) {
    let built_at = inputs.built_at;
    if let Some(path) = repository.board_path() {
        column.place = Place::Board;
        column.board_path = Some(path.to_owned());
    }
    match &read.fetch {
        Ok(Some(Record::BoardRefused(record))) => {
            column.fetch_failure = Some(failure_of(record, read));
        }
        Ok(Some(Record::BoardReported(record))) => {
            if record.host.is_some() && record.host == inputs.host {
                column.fetched_here = Some(Machine::current());
            }
        }
        Ok(Some(Record::Runs(record))) => {
            column.newest_run = record
                .newest_run
                .as_ref()
                .map(|run| BranchRun::of(run, built_at));
            column.report_run = record
                .report_run
                .as_ref()
                .map(|run| BranchRun::of(run, built_at));
            if matches!(column.report, ReportState::Current | ReportState::Stale) {
                column.commits_since = record.commits_since;
                column
                    .commits_since_code
                    .clone_from(&record.commits_since_code);
            }
        }
        Ok(None) | Err(_) => {}
    }
}

/// Returns what a column says of a refused board fetch, `record`, with the
/// time of the report `read` kept, when there is one.
fn failure_of(record: &BoardFetchRecord, read: &Read) -> FetchFailure {
    FetchFailure {
        code: record.code.clone().unwrap_or_default(),
        fetched_at: record.fetched_at.clone(),
        report_generated: read
            .report
            .as_ref()
            .ok()
            .map(|report| utc(report.generated)),
    }
}
