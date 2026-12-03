//! The `flightdeck/compliance/v1` document: one column per repository, one
//! row per rule or suite, and each cell's state, built from the reports and
//! the config.
//!
//! An imposed rule under the config's trial folder is a trial row, as
//! answered on 28 November: it is listed with `trial: true`, and neither
//! the document's counts, a column's counts nor a group's state count it.
//! The document's `trial_counts` holds what the trial rows' cells read
//! instead. With no trial row the document is as it was before trial rows,
//! byte for byte.
//!
//! Rows join on a rule's path and source, and on a suite's path. A rule
//! that a report does not hold reads absent in that column. A column whose
//! report is missing or invalid reads that code in every cell, and the
//! other columns still render.
//!
//! A board source's column is placed on the board, with the board path its
//! report covers, and the pages draw it as the board's own column. When
//! Board refused the newest report, the fetch leaves a record of Board's
//! code beside the last report: the column reads `no_report` with that code
//! and the last report's time, its rules still make rows, and each of its
//! cells reads not readable with `flightdeck::compliance::no_report`. A
//! repository's column and a config read from a file add no field, so their
//! document is as it was before board columns, byte for byte.
//!
//! A fetch record beside a report names the repository's newest run, the
//! run the report came from and the commits since. A report from a run
//! older than the newest one reads `no_report`, with the newest run named:
//! its rules still make rows, and each of its cells reads not readable with
//! the code `flightdeck::compliance::no_report`. A fetch record that found
//! no report leaves a report beside it unread.
//!
//! A rule's `targets`, `judged_by` and `owed_by` come from the first read
//! report by repository name. A superseded report takes no part, and a null
//! decides as a value does. When a later report
//! gives one of them another value, the first still decides, and the
//! document's `warnings` name the rule, the field and both reports. The
//! build still succeeds.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use jiff::Timestamp;
use schemars::JsonSchema;
use serde::Serialize;

use super::config::Config;
use super::drift::Drift;
use super::fetch::record::{FetchedRun, Record};
use super::groups::{self, Group};
use super::joined::{self, JoinedRow};
use super::report::{
    self, OwedBy, Refused, Report, RuleFacts, RuleResult, RuleRow, RuleSource, SourceRun, SuiteRow,
    SuiteRun, Target, Unread, Version,
};
use super::state::{self, CellState};

mod board;

use self::board::place;
pub use self::board::{FetchFailure, Machine, Place};

/// The code of a column whose repository has no report file.
pub const NO_REPORT: &str = "flightdeck::compliance::no_report";

/// The code of a column whose report file is not a report the build reads.
pub const INVALID_REPORT: &str = "flightdeck::compliance::invalid_report";

/// The code of a warning that two reports give one rule different
/// `targets`, `judged_by` or `owed_by`.
pub const REPORTS_DISAGREE: &str = "flightdeck::compliance::reports_disagree";

/// The seconds in a day.
const DAY_S: u64 = 24 * 60 * 60;

/// The compliance of every repository the config names, as the pages draw
/// it.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct ComplianceDocument {
    /// The pages' title, from the config.
    pub title: String,
    /// When the build ran, in UTC.
    pub built_at: String,
    /// When the next build runs, from the config's `[build] every_hours`;
    /// null when the config names no interval.
    pub next_build_at: Option<String>,
    /// The most whole days since a report or a suite's run before it reads
    /// stale.
    pub stale_after_days: u32,
    /// The controls job's run that built the document, from `--build-run`
    /// and `--build-url`; null when neither was given.
    pub build_run: Option<BuildRun>,
    /// The imposed rule set that drift is measured against.
    pub imposed: ImposedSet,
    /// How many rule and suite cells read each state, in every column,
    /// leaving out the trial rows' cells.
    pub counts: StateCounts,
    /// How many of the trial rows' cells read each state, in every column;
    /// absent when no row is in trial.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trial_counts: Option<StateCounts>,
    /// How many repositories' reports read each state.
    pub reports: ReportCounts,
    /// Each repository, in the config's order.
    pub repositories: Vec<RepositoryColumn>,
    /// The board path of the config record the build read, such as
    /// `/projects/flightdeck/compliance/crumbverse.toml`; absent for a
    /// config read from a file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config: Option<String>,
    /// Each rule and suite: measured rules, zero rules, suites and then
    /// written rules, each by path.
    pub rows: Vec<Row>,
    /// Each group of rules and its roll-up, by path.
    pub groups: Vec<Group>,
    /// Each matrix row that stands for several rules, as the config's
    /// `[matrix]` asks: the `one_row` groups in the config's order, then the
    /// written groups by path; absent when the config asks for none. The
    /// members keep their own rows in `rows`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joined: Vec<JoinedRow>,
    /// Each place where two reports disagree about a rule, in the order the
    /// build met them; absent when there is none. A warning leaves the exit
    /// code at 0.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<BuildWarning>,
    /// The files that `--out` wrote, which only the printed document holds;
    /// absent without `--out` and in `compliance.json`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub site: Option<SiteFiles>,
}

/// Two reports that give one rule different values of one field.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct BuildWarning {
    /// `flightdeck::compliance::reports_disagree`.
    pub code: String,
    /// The rule's path.
    pub rule: String,
    /// The field the reports disagree on: `targets`, `judged_by` or
    /// `owed_by`.
    pub field: String,
    /// The repositories whose reports disagree: first the one that decides,
    /// first by name, then the other.
    pub reports: Vec<String>,
    /// What happened, for people.
    pub message: String,
}

/// The files that `--out` wrote, as the printed document names them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct SiteFiles {
    /// The path of `compliance.json`.
    pub document: String,
    /// The path of `compliance.html`.
    pub page: String,
    /// How many bytes `compliance.html` holds.
    pub page_bytes: u64,
    /// The codes of the warnings about the page, such as
    /// `flightdeck::compliance::over_flare_cap` for a page over Flare's
    /// 4 MiB cap. A warning leaves the exit code at 0.
    pub warnings: Vec<String>,
}

/// The controls job's run that built the document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct BuildRun {
    /// The run's label for people, such as `Build run #412`; null when
    /// only its address was given.
    pub label: Option<String>,
    /// The run's address; null when only its label was given.
    pub url: Option<String>,
}

/// The imposed rule set, as the config names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ImposedSet {
    /// The set's name for people.
    pub name: String,
    /// The rules board's origin in identity form.
    pub from: String,
    /// The set's root in the rules board.
    pub root: String,
    /// The set's current commit: from `--rules-commit`, or else the
    /// `board.rules_commit` of the newest readable report on the set; null
    /// when the build was not told one and no such report names one.
    pub commit: Option<String>,
    /// Where `commit` came from: `flag` or `newest_report`; null when
    /// `commit` is null.
    pub commit_from: Option<CommitFrom>,
    /// The branch of the set's repository that the build read, from
    /// `--rules-branch`; absent when the build was not told it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
}

/// Where the imposed set's commit came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CommitFrom {
    /// The build was told it with `--rules-commit`.
    Flag,
    /// The newest readable report that read the config's imposed set, by
    /// `generated`, named it; a tie goes to the config's first repository.
    NewestReport,
}

/// How many cells read each state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, JsonSchema)]
pub struct StateCounts {
    /// Cells that read failing.
    pub failing: usize,
    /// Cells that read stale.
    pub stale: usize,
    /// Cells that read not readable.
    pub not_readable: usize,
    /// Cells that read current.
    pub current: usize,
    /// Cells that read written.
    pub written: usize,
    /// Cells that read absent.
    pub absent: usize,
}

impl StateCounts {
    /// Counts one more cell of `state`.
    pub(crate) fn add(&mut self, state: CellState) {
        let count = match state {
            CellState::Failing => &mut self.failing,
            CellState::Stale => &mut self.stale,
            CellState::NotReadable => &mut self.not_readable,
            CellState::Current => &mut self.current,
            CellState::Written => &mut self.written,
            CellState::Absent => &mut self.absent,
        };
        *count += 1;
    }
}

/// How many repositories' reports read each state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ReportCounts {
    /// Reports no older than the window.
    pub current: usize,
    /// Reports older than the window.
    pub stale: usize,
    /// Repositories with no report file.
    pub no_report: usize,
    /// Report files the build cannot read.
    pub invalid_report: usize,
}

/// What a repository's report reads as.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReportState {
    /// The report is no older than the window.
    Current,
    /// The report is older than the window, so its current cells read
    /// stale.
    Stale,
    /// No report file is at the repository's path.
    NoReport,
    /// The report file is not a report the build reads.
    InvalidReport,
}

/// One repository's column.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct RepositoryColumn {
    /// The repository's name, as the config gives it.
    pub name: String,
    /// `board` for a board's own column, whose report `board rules report`
    /// made; absent for a repository.
    #[serde(default, skip_serializing_if = "Place::is_repository")]
    pub place: Place,
    /// The board path the board's report covers, such as `/`; absent for a
    /// repository.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub board_path: Option<String>,
    /// Why the newest board fetch gave no report, when Board refused it;
    /// absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fetch_failure: Option<FetchFailure>,
    /// The kind of machine the board's newest report was read on, when it
    /// is the machine that built the document; absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fetched_here: Option<Machine>,
    /// The heading the pages show it under, from the config.
    pub group: Option<String>,
    /// What the repository's report reads as.
    pub report: ReportState,
    /// `flightdeck::compliance::no_report` or
    /// `flightdeck::compliance::invalid_report`; null when the report was
    /// read.
    pub code: Option<String>,
    /// The path of the field that made the report invalid, such as
    /// `rules[0].result`, or `$type` for a `rules/report/v1` report or one
    /// of another `$type`; null otherwise.
    pub field: Option<String>,
    /// What made the report invalid, which for a `rules/report/v1` report
    /// names its `$type`, the Board that wrote it, the two versions the
    /// build reads, `rules/report/v2` and `rules/report/v3`, and a Board
    /// that writes each; null otherwise.
    pub message: Option<String>,
    /// When the report was made; null without a readable report.
    pub generated: Option<String>,
    /// Whole seconds from the report to the build; null without a
    /// readable report.
    pub age_s: Option<u64>,
    /// The commit the report read; null when it read none.
    pub commit: Option<String>,
    /// When that commit was made; null when unknown.
    pub committed: Option<String>,
    /// Whether a tracked file differed from the commit; null without a
    /// readable report.
    pub uncommitted: Option<bool>,
    /// The Board version that made the report.
    pub board_version: Option<String>,
    /// The rules board's origin the report read.
    pub rules_from: Option<String>,
    /// The rules board's commit the report read.
    pub rules_commit: Option<String>,
    /// The CI run that made the report, copied from the report; null for a
    /// local report.
    pub source_run: Option<SourceRun>,
    /// Where the repository differs from the imposed set; null without a
    /// readable report.
    pub drift: Option<Drift>,
    /// Each refusal and warning the report met, as it lists them.
    pub refused: Vec<Refused>,
    /// How many of the column's rule and suite cells read each state,
    /// leaving out the trial rows' cells.
    pub counts: StateCounts,
    /// The newest finished run of the repository's workflow on its branch,
    /// from the fetch record; absent without one, or when the workflow has
    /// no run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub newest_run: Option<BranchRun>,
    /// The run the report beside the fetch record came from; absent without
    /// a fetch record, or when no run held a report.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub report_run: Option<BranchRun>,
    /// Commits on the branch since the report's commit, from the fetch
    /// record; absent when not counted, and for a column that reads no
    /// report.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commits_since: Option<u64>,
    /// Why a read report's `commits_since` is absent, such as
    /// `flightdeck::compliance::compare_failed`; absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commits_since_code: Option<String>,
    /// The hours between two runs of the repository's job, from its source
    /// in the config; absent when the config names none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub every_hours: Option<u32>,
}

/// One finished run of a repository's workflow on its branch, as the fetch
/// record names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct BranchRun {
    /// The run's id.
    pub run_id: u64,
    /// The run's number in its workflow.
    pub run_number: u64,
    /// The commit the run checked out.
    pub commit: String,
    /// The branch the run ran on.
    pub branch: String,
    /// When the run started, in UTC.
    pub started_at: String,
    /// The run's page on GitHub.
    pub url: String,
    /// Whether the run holds the report's artifact.
    pub uploaded: bool,
    /// Whole seconds from the run's start to the build; null when its time
    /// cannot be read.
    pub age_s: Option<u64>,
}

impl BranchRun {
    /// The run `run` of a fetch record, with its age at `built_at`.
    fn of(run: &FetchedRun, built_at: Timestamp) -> Self {
        Self {
            run_id: run.run_id,
            run_number: run.run_number,
            commit: run.commit.clone(),
            branch: run.branch.clone(),
            started_at: run.started_at.clone(),
            url: run.url.clone(),
            uploaded: run.uploaded,
            age_s: run
                .started_at
                .parse::<Timestamp>()
                .ok()
                .map(|started| seconds_between(started, built_at)),
        }
    }
}

/// Which part of the matrix a row sits in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Section {
    /// A budget or version rule, or a pattern, tree, exists or contains rule
    /// that reaches a file, which a report measures.
    Measured,
    /// A zero rule, read from a suite's newest run.
    Zero,
    /// A compliance suite, from its newest clean full run.
    Suite,
    /// A judged or written rule, a pattern rule that reaches only a body,
    /// or one whose checker a report cannot read, which a report lists and
    /// does not measure.
    Written,
}

/// One rule or suite and its cell in each repository.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct Row {
    /// The rule's or the suite's path.
    pub id: String,
    /// The part of the matrix the row sits in.
    pub section: Section,
    /// `imposed` or `repository`, from the report's `rules[].source`; null
    /// for a suite.
    pub source: Option<RuleSource>,
    /// Whether the row is an imposed rule under the config's trial folder,
    /// which no count holds; absent when it is not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub trial: bool,
    /// What the files must do, from the first report that holds the rule,
    /// taking first the reports on the imposed set's commit; null for a
    /// suite or a rule that cannot be read.
    pub requirement: Option<String>,
    /// Why the requirement exists; null as for `requirement`.
    pub purpose: Option<String>,
    /// `standing` or `obligation`; null for a suite.
    pub kind: Option<String>,
    /// When the rule is shown to an agent; null for a suite.
    pub show: Option<String>,
    /// What a program checks, as the first report that holds the rule
    /// gives it, taking first the reports on the imposed set's commit;
    /// null for a suite or a rule without one.
    pub checker: Option<serde_json::Value>,
    /// The paths of the groups the rule or suite is in, in any report; a
    /// v2 report's suite is in none.
    pub groups: Vec<String>,
    /// How many cases the suite lists, from the first report that holds
    /// it; null for a rule.
    pub cases: Option<u64>,
    /// The globs of the files the rule applies to, such as `**/*.py`, from
    /// the first report that gives them; absent for a suite and for a rule
    /// no report gives them for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paths: Option<Vec<String>>,
    /// What the rule applies to: `file`, `body`, or `unknown` for a value
    /// this build does not know, from the first report by repository name
    /// that gives them; absent for a suite and for a rule no report gives
    /// them for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub targets: Option<Vec<Target>>,
    /// The suite whose audit judges the rule, from the first report by
    /// repository name that names one; absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub judged_by: Option<String>,
    /// The record that left an obligation owed, with a pull request's number
    /// and page, from the first report by repository name that names one;
    /// absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owed_by: Option<OwedBy>,
    /// The row's cell in each repository, in the order of the document's
    /// `repositories`.
    pub cells: Vec<Cell>,
}

/// One rule's or suite's cell in one repository.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct Cell {
    /// The repository's name.
    pub repository: String,
    /// What the cell reads.
    pub state: CellState,
    /// Why the cell is not readable: the rule's or the suite's code in the
    /// report, or the column's code; null otherwise.
    pub code: Option<String>,
    /// The rule's `result` as the report gives it; null for a suite or an
    /// absent rule.
    pub result: Option<RuleResult>,
    /// What the rule's checker measured; null for a suite or an absent
    /// rule.
    pub facts: Option<RuleFacts>,
    /// The suite's newest qualifying run as the report gives it, with its
    /// commits since; null for a rule or a suite with no run.
    pub run: Option<SuiteRun>,
    /// Whole seconds from the suite's run to the build; null for a rule or
    /// a suite with no run.
    pub age_s: Option<u64>,
}

impl Cell {
    /// The cell of a row that does not reach `repository`.
    fn absent(repository: &str) -> Self {
        Self::coded(repository, CellState::Absent, None)
    }

    /// A cell of `state` and `code`, with no facts.
    fn coded(repository: &str, state: CellState, code: Option<&str>) -> Self {
        Self {
            repository: repository.to_owned(),
            state,
            code: code.map(str::to_owned),
            result: None,
            facts: None,
            run: None,
            age_s: None,
        }
    }
}

/// What the build is given besides the config and the reports.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Inputs {
    /// When the build runs.
    pub(crate) built_at: Timestamp,
    /// The controls job's run's label, from `--build-run`.
    pub(crate) build_run: Option<String>,
    /// The controls job's run's address, from `--build-url`.
    pub(crate) build_url: Option<String>,
    /// The imposed set's current commit, from `--rules-commit`.
    pub(crate) rules_commit: Option<String>,
    /// The imposed set's branch, from `--rules-branch`.
    pub(crate) rules_branch: Option<String>,
    /// The board path of the config record the build read.
    pub(crate) config: Option<String>,
    /// The digest of the name of the machine the build runs on, which a
    /// board fetch record's digests are compared with.
    pub(crate) host_digest: Option<String>,
}

/// What the build read for one repository: its report, and the fetch
/// record beside it.
#[derive(Clone, Debug)]
pub(crate) struct Read {
    /// The report, or why there is none to read.
    pub(crate) report: Result<Report, Unread>,
    /// The record beside the report, `None` when there is none, or why it
    /// cannot be read.
    pub(crate) fetch: Result<Option<Record>, Unread>,
}

impl From<Result<Report, Unread>> for Read {
    /// A report with no fetch record beside it.
    fn from(report: Result<Report, Unread>) -> Self {
        Self {
            report,
            fetch: Ok(None),
        }
    }
}

/// What a column draws, once its report and fetch record are read together.
#[derive(Clone, Copy, Debug)]
enum Column<'a> {
    /// The report, from the newest run when a fetch record names one.
    Read(&'a Report),
    /// A report from a run older than the newest run, which uploaded none,
    /// or the last report of a board whose newest report Board refused. Its
    /// rules make rows, and its cells read no report.
    Superseded(&'a Report),
    /// No report.
    Missing,
    /// A `rules/report/v1` report, which the column draws as an invalid
    /// report at `$type`.
    Older {
        found: &'a str,
        board_version: Option<&'a str>,
    },
    /// A report or a fetch record the build cannot read.
    Invalid {
        field: Option<&'a str>,
        message: &'a str,
    },
}

impl<'a> Column<'a> {
    /// Reads `read`'s report and fetch record together.
    fn of(read: &'a Read) -> Self {
        let record = match &read.fetch {
            Err(Unread::Invalid { field, message }) => {
                return Self::Invalid {
                    field: field.as_deref(),
                    message,
                };
            }
            // The fetch record's reader never finds an older report.
            Err(Unread::Missing | Unread::Older { .. })
            | Ok(None)
            | Ok(Some(Record::BoardReported(_))) => None,
            Ok(Some(Record::Runs(record))) => Some(record),
            Ok(Some(Record::BoardRefused(_))) => {
                // A refused board keeps its last report, which draws as
                // superseded; with none to read, the report decides below.
                if let Ok(report) = &read.report {
                    return Self::Superseded(report);
                }
                None
            }
        };
        let report = match &read.report {
            Ok(report) => report,
            Err(Unread::Missing) => return Self::Missing,
            Err(Unread::Older {
                found,
                board_version,
            }) => {
                return Self::Older {
                    found,
                    board_version: board_version.as_deref(),
                };
            }
            Err(Unread::Invalid { field, message }) => {
                return Self::Invalid {
                    field: field.as_deref(),
                    message,
                };
            }
        };
        let Some(record) = record else {
            return Self::Read(report);
        };
        let Some(report_run) = &record.report_run else {
            // The fetch found no report and removes the old one after it
            // writes the record, so a report still here is that old one.
            return Self::Missing;
        };
        if let Some(own) = &report.source_run
            && own.run_id != report_run.run_id
        {
            return Self::Invalid {
                field: Some("report_run.run_id"),
                message: "the fetch record names another run than the report beside it came from; fetch again",
            };
        }
        match &record.newest_run {
            Some(newest) if newest.run_id != report_run.run_id => Self::Superseded(report),
            _ => Self::Read(report),
        }
    }

    /// The report whose cells say something.
    const fn readable(self) -> Option<&'a Report> {
        match self {
            Self::Read(report) => Some(report),
            Self::Superseded(_) | Self::Missing | Self::Older { .. } | Self::Invalid { .. } => None,
        }
    }
}

/// Whole seconds from `earlier` to `later`, 0 when `earlier` is later.
fn seconds_between(earlier: Timestamp, later: Timestamp) -> u64 {
    u64::try_from(later.as_second().saturating_sub(earlier.as_second())).unwrap_or(0)
}

/// Writes `at` as RFC 3339 text in UTC, to the second.
fn utc(at: Timestamp) -> String {
    format!("{at:.0}")
}

/// The key that rows join on: the path, and the source of a rule, which a
/// suite has none of. The section is no part of it, because two reports may
/// give one rule different checkers, such as a report that read an older
/// commit of the imposed set.
type RowKey = (String, Option<RuleSource>);

/// Returns the section of a rule whose checker is `checker`, which applies
/// to `targets`, from a report of `version`. A pattern rule that reaches no
/// file, only a body such as a pull request's, is one the report lists as
/// written. A v2 report measures no pattern rule and holds no tree, exists
/// or contains rule, so each of its rules but a budget, version or zero
/// rule is written, as Flightdeck 0.5 drew it.
fn section_of(
    checker: Option<&serde_json::Value>,
    targets: &[Target],
    version: Version,
) -> Section {
    match checker
        .and_then(|checker| checker.get("check"))
        .and_then(serde_json::Value::as_str)
    {
        Some("budget" | "version") => Section::Measured,
        Some("pattern" | "tree" | "exists" | "contains")
            if version == Version::V3 && targets.contains(&Target::File) =>
        {
            Section::Measured
        }
        Some("zero") => Section::Zero,
        _ => Section::Written,
    }
}

/// Returns a row for each rule and suite of `reports`, which come in the
/// order whose first report that holds a rule describes its row, each with
/// whether the columns draw its cells; a superseded report's are not.
fn rows_of<'a>(reports: impl Iterator<Item = (&'a Report, bool)>) -> BTreeMap<RowKey, Row> {
    let mut rows: BTreeMap<RowKey, Row> = BTreeMap::new();
    // The rows a v2 rule made Written that a v3 report would measure, whose
    // section a later v3 report that measures the rule decides.
    let mut v2_written: BTreeSet<RowKey> = BTreeSet::new();
    for (report, drawn) in reports {
        for rule in &report.rules {
            let key = (rule.id.clone(), Some(rule.source));
            let measured_by_v3 =
                section_of(rule.checker.as_ref(), &rule.targets, Version::V3) == Section::Measured;
            if !rows.contains_key(&key) && rule.version == Version::V2 && measured_by_v3 {
                v2_written.insert(key.clone());
            }
            // A v2 report measures no pattern, tree, exists or contains rule,
            // so a v3 report that measures one puts its row with the
            // measured rules, whichever column comes first. A superseded
            // report draws no cell, so it moves no row.
            if drawn
                && rule.version == Version::V3
                && measured_by_v3
                && v2_written.remove(&key)
                && let Some(row) = rows.get_mut(&key)
            {
                row.section = Section::Measured;
            }
            let row = rows.entry(key).or_insert_with(|| empty_rule_row(rule));
            if row.paths.is_none() {
                row.paths.clone_from(&rule.paths);
            }
            for group in &rule.groups {
                if !row.groups.contains(group) {
                    row.groups.push(group.clone());
                }
            }
        }
        for suite in &report.suites {
            let row = rows
                .entry((suite.id.clone(), None))
                .or_insert_with(|| empty_suite_row(suite));
            for group in &suite.groups {
                if !row.groups.contains(group) {
                    row.groups.push(group.clone());
                }
            }
        }
    }
    rows
}

/// Builds the document from `config`, what the build read for each of its
/// repositories in the same order, and `inputs`.
pub(crate) fn build(config: &Config, reads: &[Read], inputs: &Inputs) -> ComplianceDocument {
    let window_s = u64::from(config.stale_after_days).saturating_mul(DAY_S);
    let names: Vec<String> = config
        .repositories
        .iter()
        .map(|repository| repository.name.to_string())
        .collect();
    let columns: Vec<Column<'_>> = reads.iter().map(Column::of).collect();
    let readable: Vec<Option<&Report>> = columns.iter().map(|column| column.readable()).collect();
    let (rules_commit, commit_from) = imposed_commit(config, &readable, inputs);
    // The inputs with the imposed set's commit, whether the flag or the
    // newest report named it.
    let resolved = Inputs {
        rules_commit: rules_commit.clone(),
        ..inputs.clone()
    };
    // A row describes its rule as the first report that holds it gives it,
    // so the reports on the current commit of the imposed set come first,
    // and a superseded report comes last.
    let on_commit = |report: &&Report| {
        rules_commit.is_some() && report.board.rules_commit.as_deref() == rules_commit.as_deref()
    };
    let (current, others): (Vec<&Report>, Vec<&Report>) =
        readable.iter().flatten().copied().partition(on_commit);
    let superseded = columns.iter().filter_map(|column| match column {
        Column::Superseded(report) => Some(*report),
        _ => None,
    });
    // Only the reports whose cells the columns draw describe a rule's
    // targets, judged_by and owed_by; a superseded report takes no part.
    let mut by_name: Vec<&Report> = readable.iter().flatten().copied().collect();
    by_name.sort_by_key(|report| report.repository.name.to_ascii_lowercase());
    let mut rows = rows_of(
        current
            .into_iter()
            .chain(others)
            .map(|report| (report, true))
            .chain(superseded.map(|report| (report, false))),
    );
    let warnings = described(&mut rows, &by_name);
    let mut rows: Vec<Row> = rows.into_values().collect();
    for row in &mut rows {
        row.trial = config.imposed.in_trial(&row.id, row.source);
    }
    rows.sort_by(|a, b| (a.section, &a.id, &a.source).cmp(&(b.section, &b.id, &b.source)));
    for row in &mut rows {
        row.groups.sort();
        row.cells = names
            .iter()
            .zip(&columns)
            .map(|(name, column)| cell_of(row, name, *column, inputs.built_at, window_s))
            .collect();
    }
    let groups = groups::roll_up(&names, &readable, &rows);
    let joined = joined::join(&config.matrix, &names, &groups, &rows);
    let mut counts = StateCounts::default();
    let mut trial_counts = rows.iter().any(|row| row.trial).then(StateCounts::default);
    let mut report_counts = ReportCounts::default();
    let repositories = config
        .repositories
        .iter()
        .zip(columns.iter().zip(reads))
        .enumerate()
        .map(|(index, (repository, (column, read)))| {
            let mut column_counts = StateCounts::default();
            for row in &rows {
                let Some(cell) = row.cells.get(index) else {
                    continue;
                };
                match (&mut trial_counts, row.trial) {
                    (Some(trial), true) => trial.add(cell.state),
                    _ => {
                        column_counts.add(cell.state);
                        counts.add(cell.state);
                    }
                }
            }
            let mut column = column_of(
                repository.name.to_string(),
                repository.group.clone(),
                *column,
                config,
                &resolved,
                window_s,
                column_counts,
            );
            column.every_hours = repository.every_hours;
            place(&mut column, repository, read, inputs);
            match column.report {
                ReportState::Current => report_counts.current += 1,
                ReportState::Stale => report_counts.stale += 1,
                ReportState::NoReport => report_counts.no_report += 1,
                ReportState::InvalidReport => report_counts.invalid_report += 1,
            }
            column
        })
        .collect();
    let next_build_at = config.every_hours.and_then(|hours| {
        inputs
            .built_at
            .checked_add(jiff::SignedDuration::from_hours(i64::from(hours)))
            .ok()
            .map(utc)
    });
    let build_run = (inputs.build_run.is_some() || inputs.build_url.is_some()).then(|| BuildRun {
        label: inputs.build_run.clone(),
        url: inputs.build_url.clone(),
    });
    ComplianceDocument {
        title: config.title.clone(),
        built_at: utc(inputs.built_at),
        next_build_at,
        stale_after_days: config.stale_after_days,
        build_run,
        imposed: ImposedSet {
            name: config.imposed.name.clone(),
            from: config.imposed.from.clone(),
            root: config.imposed.root.clone(),
            commit: rules_commit,
            commit_from,
            branch: inputs.rules_branch.clone(),
        },
        counts,
        trial_counts,
        reports: report_counts,
        repositories,
        config: inputs.config.clone(),
        rows,
        groups,
        joined,
        warnings,
        site: None,
    }
}

/// Returns the imposed set's current commit and where it came from:
/// `--rules-commit` when the build was told it, or else the
/// `board.rules_commit` of the newest of `readable` by `generated` that read
/// the config's imposed set, the same `rules_from` and root, and names a
/// commit. `readable` is in the config's order, and a tie goes to the first.
fn imposed_commit(
    config: &Config,
    readable: &[Option<&Report>],
    inputs: &Inputs,
) -> (Option<String>, Option<CommitFrom>) {
    if let Some(commit) = &inputs.rules_commit {
        return (Some(commit.clone()), Some(CommitFrom::Flag));
    }
    let mut newest: Option<(Timestamp, &str)> = None;
    for report in readable.iter().flatten() {
        let on_set = report.board.rules_from.as_deref() == Some(config.imposed.from.as_str())
            && report.imposed.root == config.imposed.root;
        let Some(commit) = report.board.rules_commit.as_deref() else {
            continue;
        };
        if on_set && newest.is_none_or(|(generated, _)| report.generated > generated) {
            newest = Some((report.generated, commit));
        }
    }
    newest.map_or((None, None), |(_, commit)| {
        (Some(commit.to_owned()), Some(CommitFrom::NewestReport))
    })
}

/// Which report decided each of a row's `targets`, `judged_by` and
/// `owed_by`.
#[derive(Default)]
struct DescribedBy<'a> {
    targets: Option<&'a str>,
    judged_by: Option<&'a str>,
    owed_by: Option<&'a str>,
}

/// Sets each row's `targets`, `judged_by` and `owed_by` from the first of
/// `by_name`, the read reports sorted by repository name, and returns a
/// warning for each later report that holds another value. A null decides
/// as a value does.
fn described(rows: &mut BTreeMap<RowKey, Row>, by_name: &[&Report]) -> Vec<BuildWarning> {
    /// Keeps `value` from `name` in `slot` when no report decided yet, and
    /// returns the repository that decided when `value` differs from what it
    /// kept.
    fn first<'a, T: PartialEq + Clone>(
        slot: &mut Option<T>,
        from: &mut Option<&'a str>,
        value: Option<&T>,
        name: &'a str,
    ) -> Option<&'a str> {
        match *from {
            Some(decided) => (slot.as_ref() != value).then_some(decided),
            None => {
                *slot = value.cloned();
                *from = Some(name);
                None
            }
        }
    }
    let mut sources: BTreeMap<RowKey, DescribedBy<'_>> = BTreeMap::new();
    let mut warnings = Vec::new();
    for report in by_name {
        let name = report.repository.name.as_str();
        for rule in &report.rules {
            let key = (rule.id.clone(), Some(rule.source));
            let Some(row) = rows.get_mut(&key) else {
                continue;
            };
            let from = sources.entry(key).or_default();
            let disagreements = [
                (
                    "targets",
                    first(
                        &mut row.targets,
                        &mut from.targets,
                        Some(&rule.targets),
                        name,
                    ),
                ),
                (
                    "judged_by",
                    first(
                        &mut row.judged_by,
                        &mut from.judged_by,
                        rule.judged_by.as_ref(),
                        name,
                    ),
                ),
                (
                    "owed_by",
                    first(
                        &mut row.owed_by,
                        &mut from.owed_by,
                        rule.owed_by.as_ref(),
                        name,
                    ),
                ),
            ];
            for (field, decided) in disagreements {
                let Some(decided) = decided else { continue };
                warnings.push(BuildWarning {
                    code: REPORTS_DISAGREE.to_owned(),
                    rule: rule.id.clone(),
                    field: field.to_owned(),
                    reports: vec![decided.to_owned(), name.to_owned()],
                    message: format!(
                        "the reports of {decided} and {name} give the rule {} different {field}; {decided}'s, first by repository name, decides",
                        rule.id
                    ),
                });
            }
        }
    }
    warnings
}

/// A rule's row with the first report's description of it and no cells.
fn empty_rule_row(rule: &RuleRow) -> Row {
    Row {
        id: rule.id.clone(),
        section: section_of(rule.checker.as_ref(), &rule.targets, rule.version),
        source: Some(rule.source),
        trial: false,
        requirement: rule.requirement.clone(),
        purpose: rule.purpose.clone(),
        kind: Some(rule.kind.clone()),
        show: Some(rule.show.clone()),
        checker: rule.checker.clone(),
        groups: Vec::new(),
        cases: None,
        paths: None,
        targets: None,
        judged_by: None,
        owed_by: None,
        cells: Vec::new(),
    }
}

/// A suite's row with the first report's case count and no cells.
fn empty_suite_row(suite: &SuiteRow) -> Row {
    Row {
        id: suite.id.clone(),
        section: Section::Suite,
        source: None,
        trial: false,
        requirement: None,
        purpose: None,
        kind: None,
        show: None,
        checker: None,
        groups: Vec::new(),
        cases: suite.cases,
        paths: None,
        targets: None,
        judged_by: None,
        owed_by: None,
        cells: Vec::new(),
    }
}

/// Returns whether `report` holds the rule or suite of `row`.
fn holds(report: &Report, row: &Row) -> bool {
    if row.section == Section::Suite {
        report.suites.iter().any(|suite| suite.id == row.id)
    } else {
        report
            .rules
            .iter()
            .any(|rule| rule.id == row.id && Some(rule.source) == row.source)
    }
}

/// Returns `row`'s cell in the column of `repository`, which draws
/// `column`, at `built_at` with a window of `window_s` seconds.
fn cell_of(
    row: &Row,
    repository: &str,
    column: Column<'_>,
    built_at: Timestamp,
    window_s: u64,
) -> Cell {
    let report = match column {
        Column::Read(report) => report,
        Column::Superseded(report) if holds(report, row) => {
            return Cell::coded(repository, CellState::NotReadable, Some(NO_REPORT));
        }
        Column::Superseded(_) => return Cell::absent(repository),
        Column::Missing => {
            return Cell::coded(repository, CellState::NotReadable, Some(NO_REPORT));
        }
        Column::Older { .. } | Column::Invalid { .. } => {
            return Cell::coded(repository, CellState::NotReadable, Some(INVALID_REPORT));
        }
    };
    let stale_report = seconds_between(report.generated, built_at) > window_s;
    if row.section == Section::Suite {
        let Some(suite) = report.suites.iter().find(|suite| suite.id == row.id) else {
            return Cell::absent(repository);
        };
        let age_s = suite.run.as_ref().and_then(|run| {
            run.finished
                .as_deref()
                .and_then(|finished| finished.parse::<Timestamp>().ok())
                .map(|finished| seconds_between(finished, built_at))
        });
        Cell {
            repository: repository.to_owned(),
            state: state::of_suite(suite.run.as_ref(), suite.code.as_deref(), age_s, window_s),
            code: suite.code.clone(),
            result: None,
            facts: None,
            run: suite.run.clone(),
            age_s,
        }
    } else {
        let Some(rule) = report
            .rules
            .iter()
            .find(|rule| rule.id == row.id && Some(rule.source) == row.source)
        else {
            return Cell::absent(repository);
        };
        let found = state::of_result(rule.result);
        Cell {
            repository: repository.to_owned(),
            state: if stale_report {
                state::in_stale_report(found)
            } else {
                found
            },
            code: rule.code.clone(),
            result: Some(rule.result),
            facts: Some(rule.facts()),
            run: None,
            age_s: None,
        }
    }
}

/// Returns the column of the repository `name`, under `group`, which draws
/// `report`, with `counts` its cells' counts. Its drift reads behind when
/// its report read another commit than `inputs.rules_commit`, the imposed
/// set's.
fn column_of(
    name: String,
    group: Option<String>,
    report: Column<'_>,
    config: &Config,
    inputs: &Inputs,
    window_s: u64,
    counts: StateCounts,
) -> RepositoryColumn {
    let mut column = RepositoryColumn {
        name,
        place: Place::Repository,
        board_path: None,
        fetch_failure: None,
        fetched_here: None,
        group,
        report: ReportState::NoReport,
        code: None,
        field: None,
        message: None,
        generated: None,
        age_s: None,
        commit: None,
        committed: None,
        uncommitted: None,
        board_version: None,
        rules_from: None,
        rules_commit: None,
        source_run: None,
        drift: None,
        refused: Vec::new(),
        counts,
        newest_run: None,
        report_run: None,
        commits_since: None,
        commits_since_code: None,
        every_hours: None,
    };
    match report {
        Column::Missing | Column::Superseded(_) => {
            column.code = Some(NO_REPORT.to_owned());
        }
        Column::Older {
            found,
            board_version,
        } => {
            column.report = ReportState::InvalidReport;
            column.code = Some(INVALID_REPORT.to_owned());
            column.field = Some("$type".to_owned());
            column.message = Some(report::older_message(found, board_version));
        }
        Column::Invalid { field, message } => {
            column.report = ReportState::InvalidReport;
            column.code = Some(INVALID_REPORT.to_owned());
            column.field = field.map(str::to_owned);
            column.message = Some(message.to_owned());
        }
        Column::Read(report) => {
            let age_s = seconds_between(report.generated, inputs.built_at);
            column.report = if age_s > window_s {
                ReportState::Stale
            } else {
                ReportState::Current
            };
            column.generated = Some(utc(report.generated));
            column.age_s = Some(age_s);
            column.commit.clone_from(&report.repository.commit);
            column.committed.clone_from(&report.repository.committed);
            column.uncommitted = Some(report.repository.uncommitted);
            column.board_version = Some(report.board.version.clone());
            column.rules_from.clone_from(&report.board.rules_from);
            column.rules_commit.clone_from(&report.board.rules_commit);
            column.source_run.clone_from(&report.source_run);
            column.drift = Some(Drift::of(
                report,
                &config.imposed,
                inputs.rules_commit.as_deref(),
            ));
            column.refused.clone_from(&report.refused);
        }
    }
    column
}

impl fmt::Display for ComplianceDocument {
    /// Prints a heading line and one line per repository: its name, its
    /// report's time, and how many of its cells fail and are stale and how
    /// many differences from the imposed set it holds, leaving out a trial
    /// rule's difference as every count does.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "{}, built {}: {} failing, {} stale, {} of {} {} without a report",
            self.title,
            self.built_at,
            self.counts.failing,
            self.counts.stale,
            self.reports.no_report + self.reports.invalid_report,
            self.repositories.len(),
            board::places_word(&self.repositories),
        )?;
        let width = self
            .repositories
            .iter()
            .map(|column| column.name.len())
            .max()
            .unwrap_or(0);
        let trial: BTreeSet<&str> = self
            .rows
            .iter()
            .filter(|row| row.trial)
            .map(|row| row.id.as_str())
            .collect();
        for column in &self.repositories {
            let name = &column.name;
            match column.report {
                ReportState::NoReport => writeln!(f, "{name:width$}  no report")?,
                ReportState::InvalidReport => writeln!(
                    f,
                    "{name:width$}  invalid report{}",
                    column
                        .field
                        .as_ref()
                        .map_or_else(String::new, |field| format!(" at {field}"))
                )?,
                ReportState::Current | ReportState::Stale => {
                    let stale = if column.report == ReportState::Stale {
                        " (stale)"
                    } else {
                        ""
                    };
                    writeln!(
                        f,
                        "{name:width$}  report {}{stale}  {} failing  {} stale  {} drift",
                        column.generated.as_deref().unwrap_or("unknown"),
                        column.counts.failing,
                        column.counts.stale,
                        column
                            .drift
                            .as_ref()
                            .map_or(0, |drift| drift.count_outside(|id| trial.contains(id))),
                    )?;
                }
            }
        }
        Ok(())
    }
}
