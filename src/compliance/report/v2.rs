//! The reader of Board's `rules/report/v2`, which Board 0.1.9 and earlier
//! write. The owner's board writes v2 until it runs Board 0.1.10, so the
//! build reads v2 beside v3 until then, and the obligation
//! `v2-reader-removed-after-board-0-1-10` owes this module's removal.
//!
//! A v2 report holds every top-level field as v3 does. Its rows lack v3's
//! pattern, tree, exists and contains lists, and its groups' counts lack
//! v3's `matched`, `unlinked`, `missing` and `lacking`. [`into_v3`] turns a
//! v2 report into v3's types with those lists empty and those counts 0, and
//! marks each row [`Version::V2`], so a v2 report reads and draws as
//! Flightdeck 0.5 drew it. A field that v2's schema requires is required
//! here too, and a field of the wrong type is named by its path. A field v2
//! does not have reads as Flightdeck 0.5 read it: it is left out. A result
//! only v3 lists reads as unknown.

use serde::Deserialize;

use super::facts::{CountsRead, FileOver, OmittedRead, Pin, RuleResult, ZeroRead};
use super::{GroupRow, OwedBy, Report, RuleRow, RuleSource, SuiteRow, Target, Version};

/// One rule that reaches a repository, as a v2 report holds it. v2's
/// schema requires every field, null or not, so each `Option` is read with
/// `Option::deserialize`, which serde does not let a missing field skip.
/// v2 has no `paths`, which the v3 row holds as `None` for it.
#[derive(Clone, Debug, Deserialize)]
pub(super) struct RuleRowV2 {
    id: String,
    source: RuleSource,
    groups: Vec<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    requirement: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    purpose: Option<String>,
    kind: String,
    show: String,
    #[serde(deserialize_with = "Option::deserialize")]
    checker: Option<serde_json::Value>,
    result: RuleResult,
    #[serde(deserialize_with = "Option::deserialize")]
    code: Option<String>,
    targets: Vec<Target>,
    #[serde(deserialize_with = "Option::deserialize")]
    judged_by: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    owed_by: Option<OwedBy>,
    #[serde(deserialize_with = "Option::deserialize")]
    used: Option<u64>,
    #[serde(deserialize_with = "Option::deserialize")]
    max: Option<u64>,
    files: Vec<String>,
    over: Vec<FileOver>,
    behind: Vec<Pin>,
    pins: Vec<Pin>,
    omitted: OmittedV2,
    #[serde(deserialize_with = "Option::deserialize")]
    zero: Option<ZeroRead>,
}

/// How many items each list of a v2 row left out.
#[derive(Clone, Copy, Debug, Deserialize)]
struct OmittedV2 {
    files: u64,
    over: u64,
    behind: u64,
    pins: u64,
}

/// One group, as a v2 report rolls it up.
#[derive(Clone, Debug, Deserialize)]
pub(super) struct GroupRowV2 {
    id: String,
    title: String,
    counts: CountsV2,
}

/// How many of a group's members found each result, as a v2 report counts
/// them.
#[derive(Clone, Copy, Debug, Deserialize)]
struct CountsV2 {
    within: u64,
    over: u64,
    behind: u64,
    zero: u64,
    not_zero: u64,
    no_run: u64,
    stale: u64,
    missing_measure: u64,
    written: u64,
    unmeasured: u64,
    unreadable: u64,
}

/// Returns `report` in v3's types, with v3's lists empty and its counts 0.
pub(super) fn into_v3(report: Report<RuleRowV2, GroupRowV2>) -> Report {
    Report {
        generated: report.generated,
        repository: report.repository,
        board: report.board,
        source_run: report.source_run,
        imposed: report.imposed,
        rules: report.rules.into_iter().map(rule).collect(),
        groups: report.groups.into_iter().map(group).collect(),
        suites: report
            .suites
            .into_iter()
            .map(|suite| SuiteRow {
                groups: Vec::new(),
                ..suite
            })
            .collect(),
        drift: report.drift,
        refused: report.refused,
    }
}

/// Returns the v3 row of the v2 row `row`.
fn rule(row: RuleRowV2) -> RuleRow {
    RuleRow {
        id: row.id,
        source: row.source,
        groups: row.groups,
        requirement: row.requirement,
        purpose: row.purpose,
        kind: row.kind,
        show: row.show,
        checker: row.checker,
        result: v2_result(row.result),
        code: row.code,
        paths: None,
        targets: row.targets,
        judged_by: row.judged_by,
        owed_by: row.owed_by,
        used: row.used,
        max: row.max,
        files: row.files,
        over: row.over,
        behind: row.behind,
        pins: row.pins,
        findings: Vec::new(),
        over_level: Vec::new(),
        too_deep: Vec::new(),
        unreached: Vec::new(),
        broken_links: Vec::new(),
        missing: Vec::new(),
        lacking: Vec::new(),
        omitted: OmittedRead {
            files: row.omitted.files,
            over: row.omitted.over,
            behind: row.omitted.behind,
            pins: row.omitted.pins,
            findings: 0,
            over_level: 0,
            too_deep: 0,
            unreached: 0,
            broken_links: 0,
            lacking: 0,
        },
        zero: row.zero,
        version: Version::V2,
    }
}

/// Returns `result` as a v2 row gives it. A result that only v3 lists, such
/// as `matched`, is not one v2 writes, so it reads as unknown and the cell
/// reads not readable, as Flightdeck 0.5 read a result outside v2's list.
const fn v2_result(result: RuleResult) -> RuleResult {
    match result {
        RuleResult::Matched | RuleResult::Unlinked | RuleResult::Missing | RuleResult::Lacking => {
            RuleResult::Unknown
        }
        other => other,
    }
}

/// Returns the v3 group of the v2 group `row`.
fn group(row: GroupRowV2) -> GroupRow {
    let counts = row.counts;
    GroupRow {
        id: row.id,
        title: row.title,
        counts: CountsRead {
            within: counts.within,
            over: counts.over,
            behind: counts.behind,
            zero: counts.zero,
            not_zero: counts.not_zero,
            no_run: counts.no_run,
            stale: counts.stale,
            missing_measure: counts.missing_measure,
            matched: 0,
            unlinked: 0,
            missing: 0,
            lacking: 0,
            written: counts.written,
            unmeasured: counts.unmeasured,
            unreadable: counts.unreadable,
        },
        suites: None,
    }
}
