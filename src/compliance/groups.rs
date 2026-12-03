//! The groups of rules, such as `rust` and `server`, and the state each
//! rolls up to in each repository.
//!
//! A group's members are the imposed rows whose `groups` name it, which
//! the build has merged from every report's rules, so a rule such as
//! `rust-server` counts in both `rust` and `server`, and the suite rows
//! whose `groups` name it, from each v3 report's `suites[].groups`. A
//! failing suite run turns its group failing, and a suite with no run turns
//! it stale. A repository's own
//! rules are left out, even its copy of an imposed rule, which Board never
//! measures: drift sits beside a state and never changes one. The build
//! recomputes each roll-up from the cells, worst first, because a
//! cell turns stale only at the build's time. It keeps the counts each
//! report gave the group.
//!
//! A trial member stays in `members` and takes no part in the state, so a
//! cell whose reaching members are all in trial reads absent. A group with
//! a trial member gives each of its cells `trial_counts`, the states of its
//! trial members' cells there.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Serialize;

use super::document::{Row, Section, StateCounts};
use super::report::{Report, ResultCounts, RuleSource, SuiteCounts};
use super::state::{self, CellState};

/// One group of rules and its roll-up in each repository.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Group {
    /// The group's path, such as `/rules/groups/rust`.
    pub id: String,
    /// The group's name for people, or its path when no report names it.
    pub title: String,
    /// The ids of the imposed rules and the suites in the group, by path.
    pub members: Vec<String>,
    /// The group's roll-up in each repository, in the order of the
    /// document's `repositories`.
    pub cells: Vec<GroupCell>,
}

/// One group's roll-up in one repository.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct GroupCell {
    /// The repository's name.
    pub repository: String,
    /// The worst state of the members' cells in this repository, leaving
    /// out the members in trial, or `absent` when no other member reaches
    /// it.
    pub state: CellState,
    /// How many of the group's members found each result, as the
    /// repository's report counted them; null when the report holds no
    /// such group.
    pub counts: Option<ResultCounts>,
    /// How many of the group's member suites passed, failed and had no run,
    /// as the repository's report counted them; null when the report holds
    /// no such group or is a v2 report.
    pub suites: Option<SuiteCounts>,
    /// How many of the group's trial members' cells in this repository read
    /// each state; absent when no member of the group is in trial.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trial_counts: Option<StateCounts>,
}

/// Returns each group that `reports` name, by path, with its roll-up over
/// the cells of `rows` in each of `repositories`. `reports` holds the
/// readable report of each repository, or `None`, in the same order.
pub(crate) fn roll_up(
    repositories: &[String],
    reports: &[Option<&Report>],
    rows: &[Row],
) -> Vec<Group> {
    let mut titles: BTreeMap<&str, &str> = BTreeMap::new();
    // Each group's imposed rows and suite rows by path. Rows are keyed by
    // path and source, so a path has one imposed row, and a suite's path
    // is never a rule's.
    let mut members: BTreeMap<&str, BTreeMap<&str, &Row>> = BTreeMap::new();
    for report in reports.iter().flatten() {
        for group in &report.groups {
            titles.entry(&group.id).or_insert(&group.title);
            members.entry(&group.id).or_default();
        }
    }
    for row in rows
        .iter()
        .filter(|row| row.source == Some(RuleSource::Imposed) || row.section == Section::Suite)
    {
        for group in &row.groups {
            members.entry(group).or_default().insert(&row.id, row);
        }
    }
    members
        .into_iter()
        .map(|(id, rules)| {
            let cells = repositories
                .iter()
                .zip(reports)
                .enumerate()
                .map(|(column, (repository, report))| {
                    let states = rules
                        .values()
                        .filter(|row| !row.trial)
                        .filter_map(|row| row.cells.get(column))
                        .map(|cell| cell.state);
                    let trial_counts = rules.values().any(|row| row.trial).then(|| {
                        let mut counts = StateCounts::default();
                        for cell in rules
                            .values()
                            .filter(|row| row.trial)
                            .filter_map(|row| row.cells.get(column))
                        {
                            counts.add(cell.state);
                        }
                        counts
                    });
                    let row =
                        report.and_then(|report| report.groups.iter().find(|group| group.id == id));
                    GroupCell {
                        repository: repository.clone(),
                        state: state::worst(states),
                        trial_counts,
                        counts: row.map(|group| group.counts.into()),
                        suites: row.and_then(|group| group.suites),
                    }
                })
                .collect();
            Group {
                id: id.to_owned(),
                title: titles.get(id).map_or(id, |title| *title).to_owned(),
                members: rules.into_keys().map(str::to_owned).collect(),
                cells,
            }
        })
        .collect()
}
