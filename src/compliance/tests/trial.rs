//! Unit tests of trial rows: an imposed rule under the config's trial
//! folder is listed and left out of every count and roll-up.

use serde_json::{Value, json};

use super::super::config::{Config, ProblemKind};
use super::super::document::StateCounts;
use super::{API, APP, CI, CONFIG, at_hours, built, cell, group, missing, read, row, value};
use crate::compliance::report::RuleSource;
use crate::compliance::state::CellState;
use crate::compliance::{ComplianceDocument, GroupCell};

/// The group that only trial rules are in.
const GOALS: &str = "/rules/groups/goals";

/// Returns `text`'s report with a trial copy of each of its imposed rules
/// named in `ids`, at `/rules/imposed/trial/<last segment>`, in its own
/// groups and in [`GOALS`].
fn with_trial(text: &str, ids: &[&str]) -> Value {
    let mut report = value(text);
    let rules = report["rules"].as_array_mut().unwrap();
    let copies: Vec<Value> = rules
        .iter()
        .filter(|rule| rule["source"] == "imposed" && ids.contains(&rule["id"].as_str().unwrap()))
        .map(|rule| {
            let mut copy = rule.clone();
            let last = rule["id"].as_str().unwrap().rsplit('/').next().unwrap();
            copy["id"] = json!(format!("/rules/imposed/trial/{last}"));
            copy["groups"].as_array_mut().unwrap().push(json!(GOALS));
            copy
        })
        .collect();
    rules.extend(copies);
    report
}

/// The trial rules each fixture report gains: owner/api's failing file size
/// and zero rule, and owner/ci's current toolchain pin.
const TRIAL: &[&str] = &[
    "/rules/rust/file-size",
    "/rules/payments/v1-signer",
    "/rules/toolchains/rust",
];

/// The fixtures' document with [`TRIAL`]'s trial copies in each report, one
/// hour after the reports were made.
fn with_trial_rows() -> ComplianceDocument {
    built(
        [
            read(&with_trial(APP, TRIAL)),
            read(&with_trial(API, TRIAL)),
            read(&with_trial(CI, TRIAL)),
            missing(),
        ],
        &at_hours(1),
    )
}

/// The fixtures' document with no trial row.
fn without_trial_rows() -> ComplianceDocument {
    built(
        [
            read(&value(APP)),
            read(&value(API)),
            read(&value(CI)),
            missing(),
        ],
        &at_hours(1),
    )
}

/// The cell of `id` in `group` for `repository`.
fn group_cell<'a>(document: &'a ComplianceDocument, id: &str, repository: &str) -> &'a GroupCell {
    group(document, id)
        .cells
        .iter()
        .find(|cell| cell.repository == repository)
        .unwrap()
}

#[test]
fn an_imposed_rule_under_the_trial_folder_is_a_trial_row_and_a_repositorys_own_rule_there_is_not() {
    let mut app = with_trial(APP, &["/rules/rust/file-size"]);
    let mut own = app["rules"][0].clone();
    own["id"] = json!("/rules/imposed/trial/own");
    own["source"] = json!("repository");
    app["rules"].as_array_mut().unwrap().push(own);
    let document = built([read(&app), missing(), missing(), missing()], &at_hours(1));
    assert!(
        row(
            &document,
            "/rules/imposed/trial/file-size",
            Some(RuleSource::Imposed)
        )
        .trial
    );
    assert!(
        !row(
            &document,
            "/rules/imposed/trial/own",
            Some(RuleSource::Repository)
        )
        .trial
    );
    assert!(
        !row(
            &document,
            "/rules/rust/file-size",
            Some(RuleSource::Imposed)
        )
        .trial
    );
}

#[test]
fn trial_rows_leave_every_count_and_roll_up_as_without_them_and_trial_counts_hold_their_cells() {
    let with = with_trial_rows();
    let without = without_trial_rows();
    assert_eq!(with.counts, without.counts);
    for (column, before) in with.repositories.iter().zip(&without.repositories) {
        assert_eq!(column.counts, before.counts, "{}", column.name);
    }
    for before in &without.groups {
        let after = group(&with, &before.id);
        let states = |cells: &[GroupCell]| cells.iter().map(|cell| cell.state).collect::<Vec<_>>();
        assert_eq!(states(&after.cells), states(&before.cells), "{}", before.id);
    }
    let mut expected = StateCounts::default();
    for cell in with
        .rows
        .iter()
        .filter(|row| row.trial)
        .flat_map(|row| &row.cells)
    {
        expected.add(cell.state);
    }
    assert_eq!(with.trial_counts, Some(expected));
    assert!(expected.failing > 0, "{expected:?}");
    assert_eq!(without.trial_counts, None);
}

#[test]
fn a_group_whose_reaching_members_are_all_in_trial_reads_absent_with_their_trial_counts() {
    let document = with_trial_rows();
    let api = group_cell(&document, GOALS, "owner/api");
    assert_eq!(api.state, CellState::Absent);
    let trial = api.trial_counts.unwrap();
    assert_eq!(trial.failing, 3, "{trial:?}");
    // The rust group holds counted members and one trial member, whose
    // failing cell in owner/api is counted only in its trial counts.
    let rust = group_cell(&document, "/rules/groups/rust", "owner/api");
    assert_eq!(rust.state, CellState::Failing);
    assert_eq!(rust.trial_counts.unwrap().failing, 2);
    let state = cell(
        row(
            &document,
            "/rules/imposed/trial/file-size",
            Some(RuleSource::Imposed),
        ),
        "owner/api",
    )
    .state;
    assert_eq!(state, CellState::Failing);
}

#[test]
fn a_group_with_no_trial_member_has_no_trial_counts() {
    let document = without_trial_rows();
    assert!(
        group(&document, "/rules/groups/rust")
            .cells
            .iter()
            .all(|cell| cell.trial_counts.is_none())
    );
}

#[test]
fn a_config_without_trial_uses_the_imposed_trial_folder_under_its_root() {
    assert_eq!(
        Config::parse(CONFIG).unwrap().imposed.trial,
        "/rules/imposed/trial"
    );
    let text = CONFIG.replace(
        "from = \"owner/controls\"\n",
        "from = \"owner/controls\"\nroot = \"/controls/\"\n",
    );
    assert_eq!(
        Config::parse(&text).unwrap().imposed.trial,
        "/controls/imposed/trial"
    );
}

#[test]
fn a_trial_folder_under_the_root_is_read_without_its_trailing_slash() {
    let text = CONFIG.replace(
        "from = \"owner/controls\"\n",
        "from = \"owner/controls\"\ntrial = \"/rules/trial/\"\n",
    );
    assert_eq!(Config::parse(&text).unwrap().imposed.trial, "/rules/trial");
}

#[test]
fn a_trial_folder_outside_the_root_is_refused_at_its_line() {
    for folder in ["/trial", "/rules", "/rulesx/trial", "/rules/../trial"] {
        let text = CONFIG.replace(
            "from = \"owner/controls\"\n",
            &format!("from = \"owner/controls\"\ntrial = \"{folder}\"\n"),
        );
        let line = text
            .lines()
            .position(|line| line.starts_with("trial = "))
            .unwrap()
            + 1;
        let problem = Config::parse(&text).unwrap_err();
        assert_eq!(problem.kind, ProblemKind::TrialOutsideRoot, "{folder}");
        assert_eq!(problem.line, Some(line), "{folder}: {}", problem.message);
    }
}

#[test]
fn the_summary_leaves_a_trial_rules_drift_out_of_a_repositorys_drift_count() {
    let mut api = with_trial(API, TRIAL);
    api["drift"]["not_reached"]
        .as_array_mut()
        .unwrap()
        .push(json!("/rules/imposed/trial/file-size"));
    let document = built(
        [
            read(&with_trial(APP, TRIAL)),
            read(&api),
            read(&with_trial(CI, TRIAL)),
            missing(),
        ],
        &at_hours(1),
    );
    let summary = document.to_string();
    let line = summary
        .lines()
        .find(|line| line.starts_with("owner/api "))
        .unwrap();
    assert!(line.ends_with("  2 drift"), "{line}");
}
