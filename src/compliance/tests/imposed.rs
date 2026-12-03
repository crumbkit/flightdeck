//! Unit tests of the imposed set's commit: `--rules-commit` names it, and
//! without the flag the newest readable report on the config's imposed set
//! names it, so each report on another commit reads behind.

use serde_json::{Value, json};

use super::super::document::{CommitFrom, Inputs};
use super::{API, APP, at_hours, built, missing, read, value};
use crate::compliance::ComplianceDocument;

/// A rules commit that the fixtures do not read.
fn older() -> String {
    "9a41c07".repeat(5).chars().take(40).collect()
}

/// A second rules commit that the fixtures do not read.
fn newer() -> String {
    "4be19a0".repeat(6).chars().take(40).collect()
}

/// Returns `text` as a report that read the rules commit `commit` and was
/// made `hours` hours after the fixtures.
fn on_commit(text: &str, commit: &str, hours: i64) -> Value {
    let mut report = value(text);
    report["board"]["rules_commit"] = json!(commit);
    let generated: jiff::Timestamp = report["generated"].as_str().unwrap().parse().unwrap();
    let moved = generated
        .checked_add(jiff::SignedDuration::from_hours(hours))
        .unwrap();
    report["generated"] = json!(format!("{moved:.0}"));
    report
}

/// The document of `app` and `api` as owner/app's and owner/api's reports,
/// with no report for owner/ci and owner/gone, built with `inputs`.
fn of_two(app: &Value, api: &Value, inputs: &Inputs) -> ComplianceDocument {
    built([read(app), read(api), missing(), missing()], inputs)
}

/// The drift's `behind` of each of the two columns of `document`.
fn behind(document: &ComplianceDocument) -> [Option<bool>; 2] {
    [0, 1].map(|index| {
        document.repositories[index]
            .drift
            .as_ref()
            .and_then(|drift| drift.behind)
    })
}

#[test]
fn without_rules_commit_the_newest_report_on_the_imposed_set_names_the_commit() {
    let app = on_commit(APP, &older(), 0);
    let api = on_commit(API, &newer(), 2);
    let document = of_two(&app, &api, &at_hours(3));
    assert_eq!(document.imposed.commit, Some(newer()));
    assert_eq!(document.imposed.commit_from, Some(CommitFrom::NewestReport));
    assert_eq!(
        behind(&document),
        [Some(true), Some(false)],
        "the older commit's report reads behind, and its twin on the commit does not"
    );
}

#[test]
fn a_newer_report_of_another_set_does_not_name_the_imposed_commit() {
    let app = on_commit(APP, &older(), 0);
    let mut api = on_commit(API, &newer(), 2);
    api["board"]["rules_from"] = json!("someone/else");
    let document = of_two(&app, &api, &at_hours(3));
    assert_eq!(document.imposed.commit, Some(older()));
    let mut root = on_commit(API, &newer(), 2);
    root["imposed"]["root"] = json!("/rules/imposed");
    let document = of_two(&app, &root, &at_hours(3));
    assert_eq!(document.imposed.commit, Some(older()));
}

#[test]
fn two_reports_made_at_one_time_give_the_commit_of_the_configs_first_repository() {
    let app = on_commit(APP, &older(), 0);
    let api = on_commit(API, &newer(), 0);
    let document = of_two(&app, &api, &at_hours(1));
    assert_eq!(document.imposed.commit, Some(older()));
    assert_eq!(behind(&document), [Some(false), Some(true)]);
}

#[test]
fn rules_commit_names_the_commit_from_the_flag() {
    let app = on_commit(APP, &older(), 0);
    let api = on_commit(API, &newer(), 2);
    let inputs = Inputs {
        rules_commit: Some(older()),
        ..at_hours(3)
    };
    let document = of_two(&app, &api, &inputs);
    assert_eq!(document.imposed.commit, Some(older()));
    assert_eq!(document.imposed.commit_from, Some(CommitFrom::Flag));
    assert_eq!(behind(&document), [Some(false), Some(true)]);
}

#[test]
fn with_no_report_naming_a_rules_commit_the_commit_and_its_source_are_null() {
    let mut app = value(APP);
    app["board"]["rules_commit"] = Value::Null;
    let mut api = value(API);
    api["board"]["rules_commit"] = Value::Null;
    let document = of_two(&app, &api, &at_hours(1));
    assert_eq!(document.imposed.commit, None);
    assert_eq!(document.imposed.commit_from, None);
    assert_eq!(behind(&document), [None, None]);
}

#[test]
fn the_commit_source_is_written_as_flag_newest_report_or_null() {
    let document = of_two(&value(APP), &value(API), &at_hours(1));
    let json = serde_json::to_value(&document.imposed).unwrap();
    assert_eq!(json["commit_from"], "newest_report");
    let flagged = Inputs {
        rules_commit: Some(older()),
        ..at_hours(1)
    };
    let json = serde_json::to_value(&of_two(&value(APP), &value(API), &flagged).imposed).unwrap();
    assert_eq!(json["commit_from"], "flag");
}
