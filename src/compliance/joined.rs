//! Joined rows: the matrix rows that stand for several rules at once.
//!
//! A group the config's `[matrix] one_row` names draws its members as one
//! row, and with `written = "per-group"` each group's written rules draw as
//! one row. A joined row's cell in a repository reads the worst state of its
//! members' cells there, in [`state::worst`]'s order, and names the members
//! that reach the repository and the members that decide the state, so the
//! page can show each repository's own values from `rows`.
//!
//! Members are the imposed rows and the suite rows whose `groups` name the
//! group, as for a group's roll-up ([`super::groups`]): a repository's own
//! rules and the trial rows are left out, and each keeps its row of its
//! own. A rule or suite in a `one_row` group draws only in that group's
//! row, so a rule is never also in a written group's row, and the pages
//! draw no row of its own for the suite. A written rule in two groups that
//! are not `one_row` draws in both groups' rows; a written group's row
//! holds no suite.
//!
//! [`check`] refuses a config whose `one_row` names a group that no report
//! carries, or two groups that share a rule or a suite, before anything is
//! built.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::Serialize;

use super::config::{ConfigProblem, Matrix, ProblemKind, Written};
use super::document::{Row, Section};
use super::groups::Group;
use super::report::{Report, RuleSource};
use super::state::{self, CellState};

/// One row of the matrix that stands for several rules.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct JoinedRow {
    /// The group's path, such as `/rules/groups/toolchains`.
    pub group: String,
    /// The group's name for people, or its path when no report names it.
    pub title: String,
    /// How the row joined: `one_row`, because the config names the group in
    /// `[matrix] one_row`, or `written`, for a group's written rules under
    /// `written = "per-group"`.
    pub by: JoinedBy,
    /// The matrix section the row draws in: its first member's section, in
    /// the order measured, zero, suite, written.
    pub section: Section,
    /// The ids of the rules and suites the row stands for, by path.
    pub members: Vec<String>,
    /// The row's cell in each repository, in the order of the document's
    /// `repositories`.
    pub cells: Vec<JoinedCell>,
}

/// How a joined row joined.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum JoinedBy {
    /// The config names the group in `[matrix] one_row`.
    OneRow,
    /// The group's written rules, under `[matrix] written = "per-group"`.
    Written,
}

/// A joined row's cell in one repository.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct JoinedCell {
    /// The repository's name.
    pub repository: String,
    /// The worst state of the members' cells in this repository, or
    /// `absent` when no member reaches it.
    pub state: CellState,
    /// The members whose cell here does not read absent, by path.
    pub reaching: Vec<String>,
    /// The members whose cell here reads `state`, by path, such as the one
    /// member whose result cannot be read; empty when `state` is absent.
    pub deciding: Vec<String>,
}

/// Checks the groups `matrix` names in `one_row` against `reports`, the
/// reports the build read. `unreadable` says a configured repository sent a
/// report the build could not read, such as one older than v3; that report
/// may carry a group, so no group is then refused as unknown.
///
/// # Errors
///
/// Returns a [`ProblemKind::GroupUnknown`] problem at the group's line when
/// no report carries a group `one_row` names and every report that was sent
/// could be read, and a
/// [`ProblemKind::GroupOverlap`] problem at the second group's line when an
/// imposed rule or a suite is in two of them.
pub(crate) fn check(
    matrix: &Matrix,
    reports: &[&Report],
    unreadable: bool,
) -> Result<(), ConfigProblem> {
    let mut carried: BTreeSet<&str> = BTreeSet::new();
    let mut groups_of: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for report in reports {
        carried.extend(report.groups.iter().map(|group| group.id.as_str()));
        for rule in report
            .rules
            .iter()
            .filter(|rule| rule.source == RuleSource::Imposed)
        {
            carried.extend(rule.groups.iter().map(String::as_str));
            groups_of
                .entry(rule.id.as_str())
                .or_default()
                .extend(rule.groups.iter().map(String::as_str));
        }
        for suite in &report.suites {
            carried.extend(suite.groups.iter().map(String::as_str));
            groups_of
                .entry(suite.id.as_str())
                .or_default()
                .extend(suite.groups.iter().map(String::as_str));
        }
    }
    for one in &matrix.one_row {
        if !unreadable && !carried.contains(one.group.as_str()) {
            return Err(ConfigProblem {
                kind: ProblemKind::GroupUnknown,
                line: Some(one.line),
                message: format!(
                    "[matrix] one_row names {}, which no report carries",
                    one.group
                ),
            });
        }
    }
    for (member, groups) in &groups_of {
        let mut named = matrix
            .one_row
            .iter()
            .filter(|one| groups.contains(one.group.as_str()));
        if let (Some(first), Some(second)) = (named.next(), named.next()) {
            return Err(ConfigProblem {
                kind: ProblemKind::GroupOverlap,
                line: Some(second.line),
                message: format!(
                    "{member} is in two one_row groups, {} and {}",
                    first.group, second.group
                ),
            });
        }
    }
    Ok(())
}

/// Returns the joined rows of `rows` that `matrix` asks for: each `one_row`
/// group in the config's order, then, under `per-group`, each group's
/// written rules by the group's path. `groups` gives each group's title, and
/// `repositories` the columns' names.
pub(crate) fn join(
    matrix: &Matrix,
    repositories: &[String],
    groups: &[Group],
    rows: &[Row],
) -> Vec<JoinedRow> {
    let counted: Vec<&Row> = rows
        .iter()
        .filter(|row| {
            (row.source == Some(RuleSource::Imposed) || row.section == Section::Suite) && !row.trial
        })
        .collect();
    let members_of = |group: &str| -> Vec<&Row> {
        counted
            .iter()
            .copied()
            .filter(|row| row.groups.iter().any(|each| each == group))
            .collect()
    };
    let title_of = |group: &str| {
        groups
            .iter()
            .find(|each| each.id == group)
            .map_or_else(|| group.to_owned(), |each| each.title.clone())
    };
    let mut joined = Vec::new();
    let mut in_one_row: BTreeSet<&str> = BTreeSet::new();
    for one in &matrix.one_row {
        let members = members_of(&one.group);
        in_one_row.extend(members.iter().map(|row| row.id.as_str()));
        if let Some(row) = joined_row(
            &one.group,
            title_of(&one.group),
            JoinedBy::OneRow,
            &members,
            repositories,
        ) {
            joined.push(row);
        }
    }
    if matrix.written == Written::PerGroup {
        let named: BTreeSet<&str> = matrix
            .one_row
            .iter()
            .map(|one| one.group.as_str())
            .collect();
        let written: BTreeSet<&str> = counted
            .iter()
            .filter(|row| row.section == Section::Written)
            .flat_map(|row| row.groups.iter().map(String::as_str))
            .filter(|group| !named.contains(group))
            .collect();
        for group in written {
            let members: Vec<&Row> = members_of(group)
                .into_iter()
                .filter(|row| {
                    row.section == Section::Written && !in_one_row.contains(row.id.as_str())
                })
                .collect();
            if let Some(row) = joined_row(
                group,
                title_of(group),
                JoinedBy::Written,
                &members,
                repositories,
            ) {
                joined.push(row);
            }
        }
    }
    joined
}

/// Returns the joined row of `group` over `members`, sorted by path as
/// `rows` are, or `None` when it has no member.
fn joined_row(
    group: &str,
    title: String,
    by: JoinedBy,
    members: &[&Row],
    repositories: &[String],
) -> Option<JoinedRow> {
    let section = members.iter().map(|row| row.section).min()?;
    let mut members = members.to_vec();
    members.sort_by(|a, b| a.id.cmp(&b.id));
    members.dedup_by(|a, b| a.id == b.id);
    let cells = repositories
        .iter()
        .enumerate()
        .map(|(column, repository)| {
            let states: Vec<(&str, CellState)> = members
                .iter()
                .filter_map(|row| {
                    row.cells
                        .get(column)
                        .map(|cell| (row.id.as_str(), cell.state))
                })
                .collect();
            let worst = state::worst(states.iter().map(|(_, state)| *state));
            let ids = |keep: &dyn Fn(CellState) -> bool| {
                states
                    .iter()
                    .filter(|(_, state)| keep(*state))
                    .map(|(id, _)| (*id).to_owned())
                    .collect::<Vec<_>>()
            };
            JoinedCell {
                repository: repository.clone(),
                state: worst,
                reaching: ids(&|state| state != CellState::Absent),
                deciding: if worst == CellState::Absent {
                    Vec::new()
                } else {
                    ids(&|state| state == worst)
                },
            }
        })
        .collect();
    Some(JoinedRow {
        group: group.to_owned(),
        title,
        by,
        section,
        members: members.iter().map(|row| row.id.clone()).collect(),
        cells,
    })
}
