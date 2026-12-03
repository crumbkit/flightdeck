//! Unit tests of suites in groups: a v3 report's `suites[].groups` makes a
//! suite a member of each group it names, a group's roll-up takes its
//! suites' states, each group cell copies the report's suite counts, and a
//! suite in a `[matrix] one_row` group draws in that group's joined row.

use serde_json::{Value, json};

use super::super::config::{Config, ConfigProblem, ProblemKind};
use super::super::document::{self, Read, Section};
use super::super::joined;
use super::super::report::SuiteCounts;
use super::{API, APP, CONFIG, at_hours, group, missing, read, row, value};
use crate::compliance::ComplianceDocument;
use crate::compliance::report::Report;
use crate::compliance::state::CellState;

/// A group of the two fixture suites.
const AUDITS: &str = "/rules/groups/audits";

/// The rust group, which holds the fixtures' rust rules.
const RUST: &str = "/rules/groups/rust";

/// The suite of owner/app, whose newest run passed.
const APP_SUITE: &str = "/suites/app-rust-standard";

/// The suite of owner/api, whose newest run failed a case.
const API_SUITE: &str = "/suites/api-rust-standard";

/// Returns `text` with its suite in `groups`, and a group row of the audits
/// group whose suite counts are `counts`.
fn in_groups(text: &str, groups: &[&str], counts: Value) -> Value {
    let mut report = value(text);
    report["suites"][0]["groups"] = json!(groups);
    let mut audits = report["groups"][0].clone();
    audits["id"] = json!(AUDITS);
    audits["title"] = json!("Audits");
    audits["suites"] = counts;
    report["groups"].as_array_mut().unwrap().push(audits);
    report
}

/// The fixture reports of owner/app and owner/api with each suite in the
/// audits group: app's passed and api's failed.
fn audited() -> [Value; 2] {
    [
        in_groups(APP, &[AUDITS], json!({"pass": 1, "fail": 0, "no_run": 0})),
        in_groups(API, &[AUDITS], json!({"pass": 0, "fail": 1, "no_run": 0})),
    ]
}

/// The document of the fixture config with `matrix` over `reports`, with no
/// report for owner/ci and owner/gone.
fn document_of(matrix: &str, reports: &[Value; 2]) -> ComplianceDocument {
    let config = Config::parse(&format!("{CONFIG}\n{matrix}")).unwrap();
    let reads = [read(&reports[0]), read(&reports[1]), missing(), missing()].map(Read::from);
    document::build(&config, &reads, &at_hours(1))
}

/// Checks `matrix` against `reports`.
fn checked(matrix: &str, reports: &[Value; 2]) -> Result<(), ConfigProblem> {
    let config = Config::parse(&format!("{CONFIG}\n{matrix}"))?;
    let read: Vec<Report> = reports.iter().map(|report| read(report).unwrap()).collect();
    let reports: Vec<&Report> = read.iter().collect();
    joined::check(&config.matrix, &reports, false)
}

#[test]
fn a_suites_groups_copy_onto_its_row_and_make_it_a_member_of_each() {
    let document = document_of("", &audited());
    assert_eq!(row(&document, APP_SUITE, None).groups, [AUDITS]);
    assert_eq!(group(&document, AUDITS).members, [API_SUITE, APP_SUITE]);
    assert_eq!(group(&document, AUDITS).title, "Audits");
}

#[test]
fn a_group_whose_suite_failed_rolls_up_failing_and_one_whose_suite_passed_reads_current() {
    let document = document_of("", &audited());
    let audits = group(&document, AUDITS);
    assert_eq!(
        audits.cells[0].state,
        CellState::Current,
        "owner/app passed"
    );
    assert_eq!(
        audits.cells[1].state,
        CellState::Failing,
        "owner/api failed"
    );
}

#[test]
fn a_group_whose_suite_has_no_run_rolls_up_stale() {
    let [mut app, api] = audited();
    app["suites"][0]["run"] = Value::Null;
    let document = document_of("", &[app, api]);
    assert_eq!(group(&document, AUDITS).cells[0].state, CellState::Stale);
}

#[test]
fn a_group_cell_copies_the_reports_suite_counts() {
    let document = document_of("", &audited());
    let audits = group(&document, AUDITS);
    assert_eq!(
        audits.cells[1].suites,
        Some(SuiteCounts {
            pass: 0,
            fail: 1,
            no_run: 0
        })
    );
    assert_eq!(audits.cells[2].suites, None, "owner/ci sent no report");
}

#[test]
fn a_suite_in_no_group_leaves_each_roll_up_as_its_rules_give_it() {
    let document = document_of("", &[value(APP), value(API)]);
    let rust = group(&document, RUST);
    assert!(rust.members.iter().all(|id| id.starts_with("/rules/")));
    assert!(document.groups.iter().all(|group| group.id != AUDITS));
}

#[test]
fn a_suites_groups_of_the_wrong_type_make_an_invalid_report_at_their_path() {
    let mut app = value(APP);
    app["suites"][0]["groups"] = json!("/rules/groups/audits");
    let document = document_of("", &[app, value(API)]);
    assert_eq!(
        document.repositories[0].field.as_deref(),
        Some("suites[0].groups")
    );
    let mut app = value(APP);
    app["groups"][0]["suites"] = json!(3);
    let document = document_of("", &[app, value(API)]);
    assert_eq!(
        document.repositories[0].field.as_deref(),
        Some("groups[0].suites")
    );
}

#[test]
fn a_suite_in_a_one_row_group_draws_in_that_groups_row_in_the_suites_section() {
    let document = document_of(&format!("[matrix]\none_row = [\"{AUDITS}\"]\n"), &audited());
    let [audits] = document.joined.as_slice() else {
        panic!("one joined row");
    };
    assert_eq!(audits.members, [API_SUITE, APP_SUITE]);
    assert_eq!(audits.section, Section::Suite);
    assert_eq!(audits.cells[0].state, CellState::Current);
    assert_eq!(audits.cells[0].deciding, [APP_SUITE]);
    assert_eq!(audits.cells[1].state, CellState::Failing);
    assert_eq!(audits.cells[1].reaching, [API_SUITE]);
}

#[test]
fn per_group_written_rows_leave_suites_out() {
    let document = document_of("[matrix]\nwritten = \"per-group\"\n", &audited());
    assert!(
        document
            .joined
            .iter()
            .all(|row| row.members.iter().all(|id| id.starts_with("/rules/")))
    );
}

#[test]
fn a_suite_in_two_one_row_groups_is_refused_with_group_overlap_naming_the_suite() {
    let reports = [
        in_groups(
            APP,
            &[AUDITS, RUST],
            json!({"pass": 1, "fail": 0, "no_run": 0}),
        ),
        value(API),
    ];
    let problem = checked(
        &format!("[matrix]\none_row = [\"{AUDITS}\", \"{RUST}\"]\n"),
        &reports,
    )
    .unwrap_err();
    assert_eq!(problem.kind, ProblemKind::GroupOverlap);
    assert_eq!(
        problem.message,
        format!("{APP_SUITE} is in two one_row groups, {AUDITS} and {RUST}")
    );
}

#[test]
fn a_suite_in_one_one_row_group_is_admitted() {
    let reports = [
        in_groups(
            APP,
            &[AUDITS, RUST],
            json!({"pass": 1, "fail": 0, "no_run": 0}),
        ),
        value(API),
    ];
    checked(&format!("[matrix]\none_row = [\"{AUDITS}\"]\n"), &reports).unwrap();
}

#[test]
fn a_group_only_a_suite_names_is_a_known_one_row_group() {
    let mut app = value(APP);
    app["suites"][0]["groups"] = json!([AUDITS]);
    checked(
        &format!("[matrix]\none_row = [\"{AUDITS}\"]\n"),
        &[app, value(API)],
    )
    .unwrap();
}
