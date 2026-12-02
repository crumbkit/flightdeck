//! Unit tests of the `rules/report/v2` reader, which reads the reports of
//! Board 0.1.9 and earlier until the owner's board runs Board 0.1.10. The
//! v2 reports are those Flightdeck 0.5 read, under
//! `tests/fixtures/compliance/reports-v2/`.

use jiff::{SignedDuration, Timestamp};
use serde_json::json;

use super::{API, APP, built, cell, group, missing, read, row, rule_at, rule_state, value};
use crate::compliance::document::{Inputs, ReportState, Section};
use crate::compliance::report::{ResultCounts, RuleResult, RuleSource, Unread};
use crate::compliance::state::CellState;

/// The v2 report of owner/app.
const APP_V2: &str = include_str!("../../../tests/fixtures/compliance/reports-v2/owner/app.json");

/// The v2 report of owner/api.
const API_V2: &str = include_str!("../../../tests/fixtures/compliance/reports-v2/owner/api.json");

/// The v2 report of owner/ci.
const CI_V2: &str = include_str!("../../../tests/fixtures/compliance/reports-v2/owner/ci.json");

/// The build's inputs one hour after the later of `reports` was made.
fn after(reports: &[&str]) -> Inputs {
    let latest = reports
        .iter()
        .map(|text| {
            value(text)["generated"]
                .as_str()
                .unwrap()
                .parse::<Timestamp>()
                .unwrap()
        })
        .max()
        .unwrap();
    Inputs {
        built_at: latest.checked_add(SignedDuration::from_hours(1)).unwrap(),
        ..Inputs::default()
    }
}

#[test]
fn the_v2_fixtures_are_v2_reports_and_read() {
    for text in [APP_V2, API_V2, CI_V2] {
        assert_eq!(value(text)["$type"], "rules/report/v2");
        assert!(read(&value(text)).is_ok(), "{:?}", read(&value(text)).err());
    }
}

#[test]
fn a_v2_report_builds_a_current_column_with_the_results_it_gives() {
    let document = built(
        [
            read(&value(APP_V2)),
            read(&value(API_V2)),
            read(&value(CI_V2)),
            missing(),
        ],
        &after(&[APP_V2]),
    );
    for column in &document.repositories[..3] {
        assert_eq!(column.report, ReportState::Current, "{}", column.name);
        assert_eq!(column.message, None);
    }
    for (id, repository, state) in [
        ("/rules/rust/file-size", "owner/api", CellState::Failing),
        ("/rules/toolchains/rust", "owner/api", CellState::Failing),
        ("/rules/rust/file-size", "owner/app", CellState::Current),
        ("/rules/toolchains/rust", "owner/ci", CellState::Current),
        ("/rules/payments/v1-signer", "owner/app", CellState::Failing),
        ("/rules/writing/plain", "owner/app", CellState::NotReadable),
        ("/rules/rust/docs", "owner/ci", CellState::Written),
    ] {
        assert_eq!(
            rule_state(&document, id, repository),
            state,
            "{id} in {repository}"
        );
    }
    let behind = cell(
        row(
            &document,
            "/rules/toolchains/rust",
            Some(RuleSource::Imposed),
        ),
        "owner/api",
    );
    assert_eq!(behind.result, Some(RuleResult::Behind));
    let facts = behind.facts.as_ref().unwrap();
    assert_eq!(facts.behind.len(), 1);
    assert_eq!(facts.pins, facts.behind);
    // A v2 report carries none of v3's lists, so they read empty and 0.
    assert!(facts.findings.is_empty() && facts.over_level.is_empty());
    assert!(facts.too_deep.is_empty() && facts.unreached.is_empty());
    assert!(facts.broken_links.is_empty() && facts.missing.is_empty());
    assert!(facts.lacking.is_empty());
    assert_eq!(facts.omitted.findings + facts.omitted.lacking, 0);
}

#[test]
fn a_v3_report_beside_a_v2_one_builds_as_the_v3_reader_reads_it() {
    let document = built(
        [
            read(&value(APP_V2)),
            read(&value(API)),
            read(&value(CI_V2)),
            missing(),
        ],
        &after(&[APP_V2, API]),
    );
    for column in &document.repositories[..3] {
        assert_eq!(column.report, ReportState::Current, "{}", column.name);
    }
    // owner/api's v3 rules read as the v3 reader reads them.
    assert_eq!(
        rule_state(&document, "/rules/rust/no-serve-all", "owner/api"),
        CellState::Failing
    );
    assert_eq!(
        row(
            &document,
            "/rules/rust/no-serve-all",
            Some(RuleSource::Imposed)
        )
        .section,
        Section::Measured
    );
    assert_eq!(
        rule_state(&document, "/rules/rust/file-size", "owner/api"),
        CellState::Failing
    );
    // owner/app's and owner/ci's v2 rules read as their v2 reports give them.
    assert_eq!(
        rule_state(&document, "/rules/rust/file-size", "owner/app"),
        CellState::Current
    );
    assert_eq!(
        rule_state(&document, "/rules/payments/v1-signer", "owner/ci"),
        CellState::Failing
    );
}

#[test]
fn a_v2_pattern_rule_that_reaches_a_file_stays_with_the_written_rules() {
    let mut app = value(APP_V2);
    let at = rule_at(&app, "/rules/privacy/customer-names");
    app["rules"][at]["targets"] = json!(["file"]);
    let document = built(
        [read(&app), missing(), missing(), missing()],
        &after(&[APP_V2]),
    );
    assert_eq!(
        row(
            &document,
            "/rules/privacy/customer-names",
            Some(RuleSource::Imposed)
        )
        .section,
        Section::Written
    );
}

#[test]
fn a_v3_pattern_rule_that_reaches_a_file_sits_with_the_measured_rules() {
    let mut app = value(APP);
    let at = rule_at(&app, "/rules/privacy/customer-names");
    app["rules"][at]["targets"] = json!(["file"]);
    let document = built(
        [read(&app), missing(), missing(), missing()],
        &after(&[APP]),
    );
    assert_eq!(
        row(
            &document,
            "/rules/privacy/customer-names",
            Some(RuleSource::Imposed)
        )
        .section,
        Section::Measured
    );
}

#[test]
fn a_v2_groups_counts_read_with_0_for_the_results_v2_does_not_give() {
    let document = built(
        [
            read(&value(APP_V2)),
            read(&value(API_V2)),
            missing(),
            missing(),
        ],
        &after(&[APP_V2]),
    );
    let rust = group(&document, "/rules/groups/rust");
    let api = rust
        .cells
        .iter()
        .find(|cell| cell.repository == "owner/api")
        .unwrap();
    assert_eq!(
        api.counts,
        Some(ResultCounts {
            over: 1,
            behind: 1,
            written: 2,
            ..ResultCounts::default()
        })
    );
}

/// Returns whether `unread` is an invalid report at `field`.
fn invalid_at(unread: &Unread, field: &str) -> bool {
    matches!(unread, Unread::Invalid { field: Some(at), .. } if at == field)
}

#[test]
fn a_v2_field_of_the_wrong_type_is_an_invalid_report_at_its_path() {
    let api = value(API_V2);
    let size = rule_at(&api, "/rules/rust/file-size");
    let version = rule_at(&api, "/rules/toolchains/rust");
    for (field, change) in [
        (format!("rules[{size}].result"), json!(3)),
        (format!("rules[{version}].pins"), json!("1.90.0")),
        (format!("rules[{size}].omitted.pins"), json!("none")),
        ("groups[0].counts.over".to_owned(), json!("one")),
    ] {
        let mut report = api.clone();
        let pointer = format!(
            "/{}",
            field.replace('[', "/").replace("].", "/").replace('.', "/")
        );
        *report.pointer_mut(&pointer).unwrap() = change;
        let unread = read(&report).unwrap_err();
        assert!(invalid_at(&unread, &field), "{field}: {unread:?}");
    }
}

#[test]
fn a_v2_report_without_a_field_v2_requires_is_an_invalid_report() {
    let mut api = value(API_V2);
    let version = rule_at(&api, "/rules/toolchains/rust");
    api["rules"][version]
        .as_object_mut()
        .unwrap()
        .remove("pins");
    assert!(matches!(read(&api), Err(Unread::Invalid { .. })));
}
