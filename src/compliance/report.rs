//! The reader of Board's `rules/report/v3` documents, which `board rules
//! report` prints in each repository's CI run. v3 gives pattern, tree,
//! exists and contains rules results of their own, with the findings each
//! kind lists ([`facts`]). Until the owner's board runs Board 0.1.10, the
//! first release that writes v3, the reader also reads the
//! `rules/report/v2` that Board 0.1.9 and earlier write ([`v2`]), into the
//! same types with v3's lists empty. A `rules/report/v1` report is refused
//! as [`Unread::Older`], whose message names Board 0.1.10; any other `$type`
//! is an invalid report.
//!
//! The types copy only the fields the build uses. A field of the wrong type
//! fails the report, and [`read`] names the field's path. A rule's `result`
//! that v3 does not list, which a later Board may add in place, reads as
//! unknown and never fails the report. Two lists come from Board's contains
//! checker, a rule's `lacking` and the `lacking` counts, which a Board on
//! main before that checker leaves out; they read as empty and 0.
//!
//! A suite's `groups` and a group's `suites` make the suite a member of
//! each group it names. A v2 report carries both too, and the v2 reader
//! drops them, so its suites join no group, as Flightdeck 0.6 read them.

pub(crate) mod facts;
mod v2;

use std::io::Read as _;
use std::path::Path;

use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

pub use self::facts::{
    BrokenLink, FileOver, Finding, Lack, LevelOver, MeasureValue, Omitted, Pin, ResultCounts,
    RuleFacts, RuleResult, TooDeep, ZeroRead,
};
use self::facts::{CountsRead, Found, OmittedRead};

/// The `$type` a report holds.
pub(crate) const REPORT_TYPE: &str = "rules/report/v3";

/// The `$type` of the reports that Board 0.1.9 and earlier write, which the
/// build reads beside [`REPORT_TYPE`] until the owner's board runs Board
/// 0.1.10.
const V2_TYPE: &str = "rules/report/v2";

/// The `$type`s of the reports that Board 0.1.2 and earlier wrote, which
/// the build refuses as older reports.
const OLDER_TYPES: [&str; 1] = ["rules/report/v1"];

/// The first Board release that writes [`REPORT_TYPE`].
pub(crate) const FIRST_V3_BOARD: &str = "0.1.10";

/// The most bytes of a report that the build reads. A report holds lists
/// cut at 20 items, so a real one is far smaller.
const REPORT_LIMIT: u64 = 16 * 1024 * 1024;

/// One repository's `rules/report/v3` document, or a `rules/report/v2` one
/// read into the same types. The v2 reader reads its own rows as `R` and
/// `G` and then turns them into v3's.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Report<R = RuleRow, G = GroupRow> {
    /// When `board rules report` ran.
    pub(crate) generated: jiff::Timestamp,
    /// The repository the report measured.
    pub(crate) repository: RepositoryRead,
    /// The Board that made the report and the board its rules came from.
    pub(crate) board: BoardRead,
    /// The GitHub Actions run that made the report, or null.
    pub(crate) source_run: Option<SourceRun>,
    /// The imposed rule set.
    pub(crate) imposed: ImposedRead,
    /// Each rule that reaches the repository.
    pub(crate) rules: Vec<R>,
    /// Each group and the state its members roll up to.
    pub(crate) groups: Vec<G>,
    /// Each compliance suite that names the repository.
    pub(crate) suites: Vec<SuiteRow>,
    /// Where the repository's own rules differ from the imposed set.
    pub(crate) drift: DriftRead,
    /// Each refusal and warning met while reading.
    pub(crate) refused: Vec<Refused>,
}

/// The repository a report measured.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct RepositoryRead {
    /// The repository's name in identity form, such as `owner/app`, which
    /// must be the name the config gives the report's path.
    pub(crate) name: String,
    /// The commit the report read, or null.
    pub(crate) commit: Option<String>,
    /// When that commit was made, or null.
    pub(crate) committed: Option<String>,
    /// Whether a tracked file differed from the commit.
    pub(crate) uncommitted: bool,
}

/// The Board that made a report and the board holding its rules.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct BoardRead {
    /// Board's version.
    pub(crate) version: String,
    /// The rules board's origin in identity form, or null.
    pub(crate) rules_from: Option<String>,
    /// The commit HEAD names in the rules board, or null.
    pub(crate) rules_commit: Option<String>,
}

/// The GitHub Actions run that made a report. The document copies it as it
/// is.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
pub struct SourceRun {
    /// The repository whose workflow ran, from `GITHUB_REPOSITORY`.
    pub repository: String,
    /// The run's id, from `GITHUB_RUN_ID`.
    pub run_id: u64,
    /// The run's number in its workflow, from `GITHUB_RUN_NUMBER`.
    pub run_number: u64,
    /// The commit the run checked out, from `GITHUB_SHA`.
    pub commit: String,
}

/// The imposed rule set a report compared the repository's rules with.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct ImposedRead {
    /// The set's root, such as `/rules`.
    pub(crate) root: String,
}

/// One rule that reaches a repository, as a report holds it.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct RuleRow {
    /// The rule's path.
    pub(crate) id: String,
    /// Whether the rule comes from the imposed set or the repository.
    pub(crate) source: RuleSource,
    /// The paths of the groups the rule is in.
    pub(crate) groups: Vec<String>,
    /// What the files must do, or null when the rule cannot be read.
    pub(crate) requirement: Option<String>,
    /// Why the requirement exists, or null.
    pub(crate) purpose: Option<String>,
    /// `standing` or `obligation`.
    pub(crate) kind: String,
    /// When the rule is shown to an agent.
    pub(crate) show: String,
    /// What a program checks, or null.
    pub(crate) checker: Option<serde_json::Value>,
    /// What the rule found.
    pub(crate) result: RuleResult,
    /// Why the result is `unreadable`, or null.
    pub(crate) code: Option<String>,
    /// The globs of the files the rule applies to, from the repository's
    /// root, such as `**/*.py`, or `None` when the report gives none, as
    /// Board's v3 does not.
    #[serde(default)]
    pub(crate) paths: Option<Vec<String>>,
    /// What the rule applies to.
    pub(crate) targets: Vec<Target>,
    /// The suite whose audit judges the rule, or null when it names none.
    pub(crate) judged_by: Option<String>,
    /// The record that left an obligation owed, or null for a standing rule
    /// or one that names none.
    pub(crate) owed_by: Option<OwedBy>,
    /// What a budget's files use, or null.
    pub(crate) used: Option<u64>,
    /// A budget's max, or null.
    pub(crate) max: Option<u64>,
    /// The files a budget or version rule read.
    pub(crate) files: Vec<String>,
    /// Each file or directory over a budget.
    pub(crate) over: Vec<FileOver>,
    /// Each pin older than a version rule's minimum.
    pub(crate) behind: Vec<Pin>,
    /// Every pin a version rule found.
    pub(crate) pins: Vec<Pin>,
    /// Each match of a pattern rule.
    pub(crate) findings: Vec<Found>,
    /// Each doc a tree rule found over its level's budget.
    pub(crate) over_level: Vec<LevelOver>,
    /// Each doc a tree rule found too deep.
    pub(crate) too_deep: Vec<TooDeep>,
    /// Each doc no chain of links from DOCS.md reaches.
    pub(crate) unreached: Vec<String>,
    /// Each relative link whose target is missing.
    pub(crate) broken_links: Vec<BrokenLink>,
    /// The repository, when an exists or contains rule found no file there.
    pub(crate) missing: Vec<String>,
    /// Each expression of a contains rule that its files lack; empty from a
    /// Board on main before the contains checker.
    #[serde(default)]
    pub(crate) lacking: Vec<Lack>,
    /// How many items each list left out.
    pub(crate) omitted: OmittedRead,
    /// What a zero rule's suite's latest run reported, or null.
    pub(crate) zero: Option<ZeroRead>,
    /// The version of the report the row came from, which decides whether a
    /// pattern rule is measured: v2 measures none.
    #[serde(skip)]
    pub(crate) version: Version,
}

/// The version of the report a row came from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Version {
    /// `rules/report/v2`, from Board 0.1.9 or earlier.
    V2,
    /// `rules/report/v3`.
    #[default]
    V3,
}

impl RuleRow {
    /// Returns the facts a cell copies. A finding keeps its text only when
    /// the rule's checker quotes `pattern`. Board's `match-only` hides only
    /// the expression and still quotes what matched; Flightdeck drops the
    /// matched text too, as its own policy, so the document never holds it.
    pub(crate) fn facts(&self) -> RuleFacts {
        let quotes = self
            .checker
            .as_ref()
            .and_then(|checker| checker.get("quote"))
            .and_then(serde_json::Value::as_str)
            == Some("pattern");
        RuleFacts {
            used: self.used,
            max: self.max,
            files: self.files.clone(),
            over: self.over.clone(),
            behind: self.behind.clone(),
            pins: self.pins.clone(),
            findings: self
                .findings
                .iter()
                .map(|found| Finding {
                    file: found.file.clone(),
                    line: found.line,
                    text: quotes.then(|| found.text.clone()),
                })
                .collect(),
            over_level: self.over_level.clone(),
            too_deep: self.too_deep.clone(),
            unreached: self.unreached.clone(),
            broken_links: self.broken_links.clone(),
            missing: self.missing.clone(),
            lacking: self.lacking.clone(),
            omitted: self.omitted.into(),
            zero: self.zero.clone(),
        }
    }
}

/// Where a rule comes from. Board's schema allows only these two values,
/// so a report with another is invalid at that rule's `source`.
#[derive(
    Clone, Copy, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq, PartialOrd, Ord,
)]
#[serde(rename_all = "snake_case")]
pub enum RuleSource {
    /// A rule of the imposed set.
    Imposed,
    /// A rule of the repository's own.
    Repository,
}

/// What a rule applies to. Board's schema allows `file` and `body`; the
/// reader reads any other text as `unknown`, so a value a later Board adds
/// never fails the report.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    /// The rule reaches a file of the repository.
    File,
    /// A boundary checks the rule in text such as a pull request body.
    Body,
    /// A value this build does not know.
    #[serde(other)]
    Unknown,
}

/// The record that left an obligation owed, as a report names it.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
pub struct OwedBy {
    /// The record's path.
    #[serde(rename = "ref")]
    pub reference: String,
    /// The record's type, such as `github/pull/v1`; null when Board found
    /// no record there.
    #[serde(rename = "type")]
    pub kind: Option<String>,
    /// A pull request's number; null for any other record.
    pub number: Option<u64>,
    /// A pull request's page; null for any other record.
    pub url: Option<String>,
}

/// One group, as a report rolls it up.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct GroupRow {
    /// The group's path.
    pub(crate) id: String,
    /// The group's name for people.
    pub(crate) title: String,
    /// How many of the group's members found each result.
    pub(crate) counts: CountsRead,
    /// How many of the group's member suites had each outcome in their
    /// newest qualifying run; `None` for a v2 report, whose suites join no
    /// group.
    pub(crate) suites: Option<SuiteCounts>,
}

/// How many of a group's member suites had each outcome in their newest
/// qualifying run, as a report counts them. A group cell copies it as it is.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
pub struct SuiteCounts {
    /// Suites whose newest run passed.
    pub pass: u64,
    /// Suites whose newest run failed.
    pub fail: u64,
    /// Suites with no qualifying run, or whose `runs.latest` refused.
    pub no_run: u64,
}

/// One compliance suite that names the repository.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct SuiteRow {
    /// The suite, by its logical path.
    pub(crate) id: String,
    /// How many cases the suite lists, or null.
    pub(crate) cases: Option<u64>,
    /// The newest qualifying run, or null.
    pub(crate) run: Option<SuiteRun>,
    /// Why `runs.latest` refused, or null.
    pub(crate) code: Option<String>,
    /// The paths of the groups whose member patterns match the suite, as
    /// Board sorts them; empty for a v2 report's suite, which joins no
    /// group.
    pub(crate) groups: Vec<String>,
}

/// A suite's newest qualifying run. A cell copies it as it is.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
pub struct SuiteRun {
    /// The run, by its logical path.
    pub id: String,
    /// When the run finished, or started when it records no finish; null
    /// when it records neither as a time.
    pub finished: Option<String>,
    /// The commit the run's `versions` name, or null.
    pub commit: Option<String>,
    /// `pass` or `fail`, or a later outcome.
    pub outcome: String,
    /// Each case that failed or erred.
    pub failed: Vec<FailedCase>,
    /// Commits on the repository since the run's commit, or null when Board
    /// could not count them.
    pub commits_since: Option<u64>,
    /// Why `commits_since` is null, or null when it was counted.
    pub commits_since_code: Option<String>,
}

/// One case that failed or erred.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
pub struct FailedCase {
    /// The case's id.
    pub case: String,
    /// The run's note on the case, or null.
    pub note: Option<String>,
}

/// Where a repository's own rules differ from the imposed set.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct DriftRead {
    /// The repository's own rules with no imposed rule of the same path.
    pub(crate) extra: Vec<String>,
    /// The imposed rules the repository also holds with different fields.
    pub(crate) differs: Vec<Differs>,
    /// The imposed rules that reach no file in the repository.
    pub(crate) not_reached: Vec<String>,
}

/// One imposed rule that the repository holds with different fields.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
pub struct Differs {
    /// The imposed rule's path.
    pub id: String,
    /// The fields whose values differ.
    pub fields: Vec<String>,
}

/// One refusal or warning a report met.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
pub struct Refused {
    /// Board's or the plugin's code.
    pub code: String,
    /// The rules or groups it concerns, by path.
    pub rules: Vec<String>,
    /// What happened, for people.
    pub message: String,
    /// `warning` when every row stays as it is but for a field the entry
    /// names, or `refusal`. It is read as text, so a value a later Board
    /// adds still reads.
    pub severity: String,
}

/// Why a repository's column has no report to draw.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Unread {
    /// No file is at the report's path.
    Missing,
    /// The file is a `rules/report/v1` report, which Board 0.1.2 and
    /// earlier wrote.
    Older {
        /// The report's `$type`, such as `rules/report/v2`.
        found: String,
        /// The Board version that wrote it, or `None` when the report names
        /// none.
        board_version: Option<String>,
    },
    /// The file is there and is not a report this build reads.
    Invalid {
        /// The path of the field that is wrong, such as `rules[0].result`,
        /// or `None` when the file is not JSON or cannot be read.
        field: Option<String>,
        /// What is wrong.
        message: String,
    },
}

/// Reads the report of the repository `expected` at `path`.
///
/// # Errors
///
/// Returns [`Unread::Missing`] when no file is at `path`,
/// [`Unread::Older`] when the file is a `rules/report/v1` report, and [`Unread::Invalid`] when the file cannot be
/// read, is larger than the build reads, is not JSON, holds another
/// `$type`, holds a field of the wrong type, or names another repository
/// than `expected`.
pub(crate) fn read(path: &Path, expected: &str) -> Result<Report, Unread> {
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Err(Unread::Missing),
        Err(error) => {
            return Err(Unread::Invalid {
                field: None,
                message: format!("the report cannot be read: {error}"),
            });
        }
    };
    let mut bytes = Vec::new();
    file.take(REPORT_LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| Unread::Invalid {
            field: None,
            message: format!("the report cannot be read: {error}"),
        })?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > REPORT_LIMIT {
        return Err(Unread::Invalid {
            field: None,
            message: format!("the report is larger than {REPORT_LIMIT} bytes"),
        });
    }
    let report = parse(&bytes)?;
    named(report, expected)
}

/// Returns `report` when its `repository.name` is `expected`, which
/// GitHub compares without regard to case.
///
/// # Errors
///
/// Returns [`Unread::Invalid`] at `repository.name` when the report names
/// another repository, such as a report copied to the wrong path.
pub(crate) fn named(report: Report, expected: &str) -> Result<Report, Unread> {
    if report.repository.name.eq_ignore_ascii_case(expected) {
        Ok(report)
    } else {
        Err(Unread::Invalid {
            field: Some("repository.name".to_owned()),
            message: format!(
                "the report is of {}, and its path is that of {expected}",
                report.repository.name
            ),
        })
    }
}

/// Reads a report from `bytes`.
///
/// # Errors
///
/// Returns [`Unread::Invalid`] as [`read`] does.
pub(crate) fn parse(bytes: &[u8]) -> Result<Report, Unread> {
    /// The fields read first, so another document's type is named before
    /// its other fields are, and an older report names its Board.
    #[derive(Deserialize)]
    struct Head {
        #[serde(rename = "$type")]
        kind: Option<serde_json::Value>,
        board: Option<serde_json::Value>,
    }
    let head: Head = serde_json::from_slice(bytes).map_err(|error| Unread::Invalid {
        field: None,
        message: format!("the report is not a JSON object: {error}"),
    })?;
    match head.kind.as_ref().and_then(serde_json::Value::as_str) {
        Some(REPORT_TYPE) => body(bytes),
        Some(V2_TYPE) => body(bytes).map(v2::into_v3),
        Some(kind) if OLDER_TYPES.contains(&kind) => Err(Unread::Older {
            found: kind.to_owned(),
            board_version: head
                .board
                .as_ref()
                .and_then(|board| board.get("version"))
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned),
        }),
        _ => Err(Unread::Invalid {
            field: Some("$type".to_owned()),
            message: format!(
                "$type is {}, and flightdeck reads {V2_TYPE} or {REPORT_TYPE}",
                head.kind
                    .map_or_else(|| "missing".to_owned(), |kind| kind.to_string())
            ),
        }),
    }
}

/// Reads the whole report from `bytes` as `T`, naming the path of a field
/// of the wrong type.
fn body<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, Unread> {
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    serde_path_to_error::deserialize(&mut deserializer).map_err(|error| {
        let field = error.path().to_string();
        Unread::Invalid {
            message: error.into_inner().to_string(),
            field: Some(field),
        }
    })
}

/// Returns the message of a column whose report is `found` from Board
/// `board_version`, which names the versions the build reads, a Board that
/// writes each, and asks for a Board that writes one of them.
pub(crate) fn older_message(found: &str, board_version: Option<&str>) -> String {
    let from = board_version.map_or_else(
        || "a Board that names no version".to_owned(),
        |version| format!("Board {version}"),
    );
    format!(
        "the report is {found} from {from}, and flightdeck reads {V2_TYPE} or {REPORT_TYPE}; Board 0.1.9 writes {V2_TYPE}, and Board {FIRST_V3_BOARD} is the first release to write {REPORT_TYPE}; run a Board that writes {V2_TYPE} or {REPORT_TYPE} where the report is made"
    )
}
