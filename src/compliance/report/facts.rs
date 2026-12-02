//! What a `rules/report/v3` row found: its result, the lists each kind of
//! checker fills, and the counts a group gives each result. The cells and
//! group roll-ups of the document copy these types as they are, except for a
//! pattern's findings, whose text the document keeps only for a rule that
//! quotes `pattern` ([`Finding`]).

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// What a rule found, as `rules/report/v3` lists the values. Board adds
/// values to v3 in place, as it added `lacking`, and its schema asks a reader
/// to read a value it does not know as unknown, so such a value reads as
/// `unknown` and never fails the report.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RuleResult {
    /// A budget within its max, or a pattern, tree, exists or contains rule
    /// that found nothing.
    Within,
    /// A budget over its max, or a tree rule with a doc over its level's
    /// budget or too deep.
    Over,
    /// A version rule with a pin older than its minimum.
    Behind,
    /// A zero rule whose measures are all 0.
    Zero,
    /// A zero rule with a measure not 0.
    NotZero,
    /// A zero rule whose suite has no qualifying run.
    NoRun,
    /// A zero rule whose run is older than its `within_days`.
    Stale,
    /// A zero rule whose run lacks a measure.
    MissingMeasure,
    /// A pattern rule that matched a file.
    Matched,
    /// A tree rule whose only findings are unreached docs or broken links.
    Unlinked,
    /// An exists or contains rule that found no file of its paths.
    Missing,
    /// A contains rule whose files lack an expression.
    Lacking,
    /// A rule the report does not measure.
    Written,
    /// What Board 0.1.6 and earlier gave the repository's own rule; never
    /// written now.
    Unmeasured,
    /// A rule Board cannot read, with its `code`.
    Unreadable,
    /// A value this build does not know, which a later Board added.
    #[serde(other)]
    Unknown,
}

/// How many of a group's member rules found each result, as a report
/// counts them.
#[derive(Clone, Copy, Debug, Default, Serialize, JsonSchema, PartialEq, Eq)]
pub struct ResultCounts {
    /// Rules within.
    pub within: u64,
    /// Rules over.
    pub over: u64,
    /// Version rules with a pin behind.
    pub behind: u64,
    /// Zero rules whose measures are all 0.
    pub zero: u64,
    /// Zero rules with a measure not 0.
    pub not_zero: u64,
    /// Zero rules whose suite has no qualifying run.
    pub no_run: u64,
    /// Zero rules whose run is older than their `within_days`.
    pub stale: u64,
    /// Zero rules whose run lacks a measure.
    pub missing_measure: u64,
    /// Pattern rules that matched a file.
    pub matched: u64,
    /// Tree rules whose only findings are unreached docs or broken links.
    pub unlinked: u64,
    /// Exists and contains rules with no file in the repository.
    pub missing: u64,
    /// Contains rules whose files lack an expression; 0 from a Board on
    /// main before the contains checker.
    pub lacking: u64,
    /// Rules the report does not measure.
    pub written: u64,
    /// Rules found `unmeasured`, which Board no longer writes.
    pub unmeasured: u64,
    /// Rules that cannot be read.
    pub unreadable: u64,
}

/// One file over a per-file budget, or one directory over a per-directory
/// one.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
pub struct FileOver {
    /// The file or directory, from the repository's root.
    pub file: String,
    /// What it uses.
    pub used: u64,
}

/// One version a file pins.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
pub struct Pin {
    /// The file, from the repository's root.
    pub file: String,
    /// The line the pin is on, from 1.
    pub line: u64,
    /// The version pinned.
    pub found: String,
}

/// One match of a pattern rule in a file, as the report gives it.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub(crate) struct Found {
    /// The file, from the repository's root.
    pub(crate) file: String,
    /// The line the match starts on, from 1.
    pub(crate) line: u64,
    /// What matched.
    pub(crate) text: String,
}

/// One match of a pattern rule in a file, as the document gives it.
#[derive(Clone, Debug, Serialize, JsonSchema, PartialEq, Eq)]
pub struct Finding {
    /// The file, from the repository's root.
    pub file: String,
    /// The line the match starts on, from 1.
    pub line: u64,
    /// What matched, for a rule whose checker quotes `pattern`; null for a
    /// rule that quotes `match-only` or names no quote. Board's `match-only`
    /// hides only the expression; Flightdeck drops the matched text too, as
    /// its own policy, so a page shows it only for a `pattern` rule.
    pub text: Option<String>,
}

/// One doc over its tree level's budget.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
pub struct LevelOver {
    /// The doc, from the repository's root.
    pub file: String,
    /// Its level, from 1 for DOCS.md.
    pub level: u64,
    /// What it uses.
    pub used: u64,
    /// Its level's budget.
    pub max: u64,
}

/// One doc deeper than a tree rule's levels list.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
pub struct TooDeep {
    /// The doc, from the repository's root.
    pub file: String,
    /// Its level, from 1 for DOCS.md.
    pub level: u64,
}

/// One relative link whose target is missing.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
pub struct BrokenLink {
    /// The doc that holds the link, from the repository's root.
    pub file: String,
    /// The line the link is on, from 1.
    pub line: u64,
    /// The link's target as the doc writes it.
    pub target: String,
}

/// One expression of a contains rule that its files lack. The report never
/// quotes the expression.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
pub struct Lack {
    /// The expression's line in the pattern file, from 1.
    pub line: u64,
    /// The files that lack it, at most 20, for a rule whose `each` is true;
    /// empty when `each` is false.
    pub files: Vec<String>,
    /// Files left out of `files`.
    pub omitted: u64,
}

/// How many items each list of a rule's facts left out past the first 20.
#[derive(Clone, Copy, Debug, Serialize, JsonSchema, PartialEq, Eq)]
pub struct Omitted {
    /// Files left out of `files`.
    pub files: u64,
    /// Files left out of `over`.
    pub over: u64,
    /// Pins left out of `behind`.
    pub behind: u64,
    /// Pins left out of `pins`.
    pub pins: u64,
    /// Matches left out of `findings`.
    pub findings: u64,
    /// Docs left out of `over_level`.
    pub over_level: u64,
    /// Docs left out of `too_deep`.
    pub too_deep: u64,
    /// Docs left out of `unreached`.
    pub unreached: u64,
    /// Links left out of `broken_links`.
    pub broken_links: u64,
    /// Expressions left out of `lacking`; 0 from a Board on main before the
    /// contains checker.
    pub lacking: u64,
}

/// [`ResultCounts`] as a report holds them, where `lacking` may be absent.
// The document's types publish `lacking` as required, so the default that
// a Board on main before the contains checker needs lives here alone.
#[derive(Clone, Copy, Debug, Deserialize)]
pub(crate) struct CountsRead {
    pub(super) within: u64,
    pub(super) over: u64,
    pub(super) behind: u64,
    pub(super) zero: u64,
    pub(super) not_zero: u64,
    pub(super) no_run: u64,
    pub(super) stale: u64,
    pub(super) missing_measure: u64,
    pub(super) matched: u64,
    pub(super) unlinked: u64,
    pub(super) missing: u64,
    #[serde(default)]
    pub(super) lacking: u64,
    pub(super) written: u64,
    pub(super) unmeasured: u64,
    pub(super) unreadable: u64,
}

impl From<CountsRead> for ResultCounts {
    fn from(read: CountsRead) -> Self {
        Self {
            within: read.within,
            over: read.over,
            behind: read.behind,
            zero: read.zero,
            not_zero: read.not_zero,
            no_run: read.no_run,
            stale: read.stale,
            missing_measure: read.missing_measure,
            matched: read.matched,
            unlinked: read.unlinked,
            missing: read.missing,
            lacking: read.lacking,
            written: read.written,
            unmeasured: read.unmeasured,
            unreadable: read.unreadable,
        }
    }
}

/// [`Omitted`] as a report holds it, where `lacking` may be absent.
#[derive(Clone, Copy, Debug, Deserialize)]
pub(crate) struct OmittedRead {
    pub(super) files: u64,
    pub(super) over: u64,
    pub(super) behind: u64,
    pub(super) pins: u64,
    pub(super) findings: u64,
    pub(super) over_level: u64,
    pub(super) too_deep: u64,
    pub(super) unreached: u64,
    pub(super) broken_links: u64,
    #[serde(default)]
    pub(super) lacking: u64,
}

impl From<OmittedRead> for Omitted {
    fn from(read: OmittedRead) -> Self {
        Self {
            files: read.files,
            over: read.over,
            behind: read.behind,
            pins: read.pins,
            findings: read.findings,
            over_level: read.over_level,
            too_deep: read.too_deep,
            unreached: read.unreached,
            broken_links: read.broken_links,
            lacking: read.lacking,
        }
    }
}

/// What a zero rule's suite's latest run reported.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema, PartialEq)]
pub struct ZeroRead {
    /// The suite, by its logical path.
    pub suite: String,
    /// The run, by its logical path, or null when none qualifies.
    pub run: Option<String>,
    /// Whole seconds from the run's finish to the report, or null.
    pub age_s: Option<u64>,
    /// Each measure the rule names and the value the run recorded, or
    /// null when it recorded none.
    pub measures: BTreeMap<String, Option<MeasureValue>>,
}

/// One value a run recorded for a measure: a number, a label or a flag.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema, PartialEq)]
#[serde(untagged)]
pub enum MeasureValue {
    /// A number, such as a count.
    Number(f64),
    /// A label.
    Label(String),
    /// A flag.
    Flag(bool),
}

/// The facts a rule's checker measured, which a cell copies.
#[derive(Clone, Debug, Serialize, JsonSchema, PartialEq)]
pub struct RuleFacts {
    /// What a budget's files use, or null for any other rule.
    pub used: Option<u64>,
    /// A budget's max, or null for any other rule.
    pub max: Option<u64>,
    /// The files a budget or version rule read, at most 20.
    pub files: Vec<String>,
    /// Each file over a per-file budget, or directory over a per-directory
    /// one, at most 20.
    pub over: Vec<FileOver>,
    /// Each pin older than a version rule's minimum, at most 20.
    pub behind: Vec<Pin>,
    /// Every pin a version rule found, older or not, at most 20.
    pub pins: Vec<Pin>,
    /// Each match of a pattern rule, at most 20, with its text only for a
    /// rule that quotes `pattern`.
    pub findings: Vec<Finding>,
    /// Each doc a tree rule found over its level's budget, at most 20.
    pub over_level: Vec<LevelOver>,
    /// Each doc a tree rule found deeper than its levels list, at most 20.
    pub too_deep: Vec<TooDeep>,
    /// Each doc of a tree rule with `links` that no chain of links from
    /// DOCS.md reaches, at most 20.
    pub unreached: Vec<String>,
    /// Each relative link of a tree rule with `links` whose target is
    /// missing, at most 20.
    pub broken_links: Vec<BrokenLink>,
    /// The repository, by its name, when an exists or contains rule found no
    /// file of its paths there; empty otherwise.
    pub missing: Vec<String>,
    /// Each expression of a contains rule that its files lack, at most 20.
    pub lacking: Vec<Lack>,
    /// How many items each list above left out.
    pub omitted: Omitted,
    /// What a zero rule's suite's latest run reported, or null.
    pub zero: Option<ZeroRead>,
}
