//! Unit tests of the `rules/report/v3` reader: the results, findings and
//! counts it adds, and the older and other reports it refuses. The
//! `rules/report/v2` reader beside it is tested in `v2.rs`.

use serde_json::{Value, json};

use super::{API, APP, CI, at_hours, built, cell, fixtures, missing, read, row, rule_at, value};
use crate::compliance::document::{Cell, ComplianceDocument, INVALID_REPORT, ReportState, Section};
use crate::compliance::report::{RuleResult, RuleSource, Unread};
use crate::compliance::state::{self, CellState};

/// The cell of the imposed rule `id` in `repository`.
fn imposed_cell<'a>(document: &'a ComplianceDocument, id: &str, repository: &str) -> &'a Cell {
    cell(row(document, id, Some(RuleSource::Imposed)), repository)
}

/// The cell of the imposed rule `id` in `repository`, as `compliance.json`
/// holds it.
fn cell_json(document: &ComplianceDocument, id: &str, repository: &str) -> Value {
    serde_json::to_value(imposed_cell(document, id, repository)).unwrap()
}

/// Returns whether `unread` is an invalid report at `field` whose message
/// holds `words`.
fn invalid_at(unread: &Unread, field: &str, words: &str) -> bool {
    matches!(unread, Unread::Invalid { field: Some(at), message } if at == field && message.contains(words))
}

#[test]
fn a_v3_report_reads_and_each_new_result_maps_to_its_state() {
    for (result, expected) in [
        ("matched", CellState::Failing),
        ("missing", CellState::Failing),
        ("unlinked", CellState::Failing),
        ("lacking", CellState::Failing),
        ("over", CellState::Failing),
        ("within", CellState::Current),
    ] {
        let read: RuleResult = serde_json::from_value(json!(result)).unwrap();
        assert_eq!(state::of_result(read), expected, "{result}");
    }
    let document = fixtures();
    for (id, repository, result, expected) in [
        (
            "/rules/rust/no-serve-all",
            "owner/api",
            "matched",
            CellState::Failing,
        ),
        (
            "/rules/rust/no-serve-all",
            "owner/app",
            "within",
            CellState::Current,
        ),
        (
            "/rules/privacy/owner-name",
            "owner/api",
            "matched",
            CellState::Failing,
        ),
        (
            "/rules/docs/reference",
            "owner/app",
            "within",
            CellState::Current,
        ),
        (
            "/rules/docs/reference",
            "owner/api",
            "missing",
            CellState::Failing,
        ),
        (
            "/rules/docs/reference",
            "owner/ci",
            "missing",
            CellState::Failing,
        ),
        (
            "/rules/docs/tree",
            "owner/app",
            "within",
            CellState::Current,
        ),
        ("/rules/docs/tree", "owner/api", "over", CellState::Failing),
        (
            "/rules/docs/tree",
            "owner/ci",
            "unlinked",
            CellState::Failing,
        ),
    ] {
        let json = cell_json(&document, id, repository);
        assert_eq!(json["result"], json!(result), "{id} in {repository}");
        assert_eq!(
            imposed_cell(&document, id, repository).state,
            expected,
            "{id} in {repository}"
        );
    }
}

#[test]
fn pattern_tree_and_exists_rules_sit_with_the_measured_rules() {
    let document = fixtures();
    for id in [
        "/rules/rust/no-serve-all",
        "/rules/privacy/owner-name",
        "/rules/docs/reference",
        "/rules/docs/tree",
    ] {
        assert_eq!(
            row(&document, id, Some(RuleSource::Imposed)).section,
            Section::Measured,
            "{id}"
        );
    }
}

#[test]
fn a_pattern_rule_that_reaches_only_a_body_stays_with_the_written_rules() {
    let document = fixtures();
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
fn a_tree_rules_and_an_exists_rules_findings_copy_into_their_cells() {
    let document = fixtures();
    let api = cell_json(&document, "/rules/docs/tree", "owner/api");
    assert_eq!(
        api["facts"]["over_level"],
        json!([{"file": "/docs/big.md", "level": 2, "used": 22, "max": 20}])
    );
    assert_eq!(
        api["facts"]["too_deep"],
        json!([{"file": "/docs/a/b/c/deep.md", "level": 5}])
    );
    let ci = cell_json(&document, "/rules/docs/tree", "owner/ci");
    assert_eq!(ci["facts"]["unreached"], json!(["/docs/orphan.md"]));
    let reference = cell_json(&document, "/rules/docs/reference", "owner/ci");
    assert_eq!(reference["facts"]["missing"], json!(["owner/ci"]));
}

#[test]
fn a_lacking_contains_rule_reads_failing_and_copies_what_its_files_lack() {
    let mut app = value(APP);
    let at = rule_at(&app, "/rules/docs/reference");
    let rule = &mut app["rules"][at];
    rule["checker"] = json!({"check": "contains", "file": "/patterns/sections.txt", "each": true});
    rule["result"] = json!("lacking");
    rule["lacking"] = json!([{"line": 2, "files": ["/docs/commands.md"], "omitted": 0}]);
    let document = built([read(&app), missing(), missing(), missing()], &at_hours(1));
    assert_eq!(
        imposed_cell(&document, "/rules/docs/reference", "owner/app").state,
        CellState::Failing
    );
    assert_eq!(
        cell_json(&document, "/rules/docs/reference", "owner/app")["facts"]["lacking"],
        json!([{"line": 2, "files": ["/docs/commands.md"], "omitted": 0}])
    );
}

#[test]
fn a_report_from_a_board_before_lacking_reads_with_nothing_lacking() {
    let mut app = value(APP);
    for rule in app["rules"].as_array_mut().unwrap() {
        let rule = rule.as_object_mut().unwrap();
        rule.remove("lacking");
        rule["omitted"].as_object_mut().unwrap().remove("lacking");
    }
    let document = built([read(&app), missing(), missing(), missing()], &at_hours(1));
    assert_eq!(
        cell_json(&document, "/rules/docs/reference", "owner/app")["facts"]["lacking"],
        json!([])
    );
}

#[test]
fn a_v1_report_is_an_older_report_that_names_both_versions_and_board_0_1_10() {
    for (kind, version) in [("rules/report/v1", "0.1.2")] {
        let mut app = value(APP);
        app["$type"] = json!(kind);
        app["board"]["version"] = json!(version);
        let unread = read(&app).unwrap_err();
        assert_eq!(
            unread,
            Unread::Older {
                found: kind.to_owned(),
                board_version: Some(version.to_owned()),
            }
        );
        let document = built(
            [Err(unread), read(&value(API)), missing(), missing()],
            &at_hours(1),
        );
        let column = &document.repositories[0];
        assert_eq!(column.report, ReportState::InvalidReport);
        assert_eq!(column.code.as_deref(), Some(INVALID_REPORT));
        assert_eq!(column.field.as_deref(), Some("$type"));
        let message = column.message.as_deref().unwrap();
        for words in [
            kind,
            &format!("Board {version}"),
            "Board 0.1.10",
            "rules/report/v2 or rules/report/v3",
            "run a Board that writes rules/report/v2 or rules/report/v3",
        ] {
            assert!(message.contains(words), "{message}");
        }
        assert_eq!(document.repositories[1].report, ReportState::Current);
    }
}

#[test]
fn an_older_report_that_names_no_board_version_is_still_an_older_report() {
    let mut app = value(APP);
    app["$type"] = json!("rules/report/v1");
    app.as_object_mut().unwrap().remove("board");
    assert_eq!(
        read(&app).unwrap_err(),
        Unread::Older {
            found: "rules/report/v1".to_owned(),
            board_version: None,
        }
    );
}

#[test]
fn a_v3_report_is_not_an_older_report() {
    for text in [APP, API, CI] {
        assert_eq!(value(text)["$type"], "rules/report/v3");
        assert!(read(&value(text)).is_ok());
    }
}

#[test]
fn another_type_is_an_invalid_report_that_names_both_versions_flightdeck_reads() {
    for kind in [json!("rules/report/v4"), json!("rules/check/v1"), json!(3)] {
        let mut app = value(APP);
        app["$type"] = kind.clone();
        let unread = read(&app).unwrap_err();
        assert!(
            invalid_at(
                &unread,
                "$type",
                "flightdeck reads rules/report/v2 or rules/report/v3"
            ),
            "{kind}: {unread:?}"
        );
    }
    let mut app = value(APP);
    app.as_object_mut().unwrap().remove("$type");
    let unread = read(&app).unwrap_err();
    assert!(invalid_at(&unread, "$type", "missing"), "{unread:?}");
}

#[test]
fn a_v3_field_of_the_wrong_type_is_an_invalid_report_at_its_path() {
    let api = value(API);
    let pattern = rule_at(&api, "/rules/rust/no-serve-all");
    let tree = rule_at(&api, "/rules/docs/tree");
    let reference = rule_at(&api, "/rules/docs/reference");
    let rust = api["groups"]
        .as_array()
        .unwrap()
        .iter()
        .position(|group| group["id"] == "/rules/groups/rust")
        .unwrap();
    for (pointer, wrong, field) in [
        (
            format!("/rules/{pattern}/findings/0/line"),
            json!("one"),
            format!("rules[{pattern}].findings[0].line"),
        ),
        (
            format!("/rules/{tree}/over_level/0/level"),
            json!("two"),
            format!("rules[{tree}].over_level[0].level"),
        ),
        (
            format!("/rules/{tree}/too_deep/0/file"),
            json!(5),
            format!("rules[{tree}].too_deep[0].file"),
        ),
        (
            format!("/rules/{tree}/unreached"),
            json!("/docs/big.md"),
            format!("rules[{tree}].unreached"),
        ),
        (
            format!("/rules/{reference}/missing/0"),
            json!(1),
            format!("rules[{reference}].missing[0]"),
        ),
        (
            format!("/rules/{tree}/omitted/too_deep"),
            json!("0"),
            format!("rules[{tree}].omitted.too_deep"),
        ),
        (
            format!("/groups/{rust}/counts/matched"),
            json!("1"),
            format!("groups[{rust}].counts.matched"),
        ),
    ] {
        let mut changed = api.clone();
        *changed.pointer_mut(&pointer).unwrap() = wrong;
        let unread = read(&changed).unwrap_err();
        assert!(
            matches!(&unread, Unread::Invalid { field: Some(at), .. } if *at == field),
            "{field}: {unread:?}"
        );
    }
}

#[test]
fn a_well_typed_v3_report_reads() {
    for text in [APP, API, CI] {
        let report = read(&value(text)).unwrap();
        assert!(!report.rules.is_empty());
    }
}

#[test]
fn a_result_a_later_board_adds_reads_not_readable_and_the_report_still_reads() {
    let mut app = value(APP);
    let at = rule_at(&app, "/rules/rust/file-size");
    app["rules"][at]["result"] = json!("sideways");
    let document = built([read(&app), missing(), missing(), missing()], &at_hours(1));
    assert_eq!(document.repositories[0].report, ReportState::Current);
    assert_eq!(
        imposed_cell(&document, "/rules/rust/file-size", "owner/app").state,
        CellState::NotReadable
    );
    assert_eq!(
        cell_json(&document, "/rules/rust/file-size", "owner/app")["result"],
        json!("unknown")
    );
}

#[test]
fn a_matched_match_only_pattern_shows_file_and_line_only() {
    let document = fixtures();
    let json = cell_json(&document, "/rules/privacy/owner-name", "owner/api");
    assert_eq!(
        json["facts"]["findings"],
        json!([
            {"file": "/src/main.rs", "line": 1, "text": null},
            {"file": "/src/main.rs", "line": 1, "text": null}
        ])
    );
}

#[test]
fn a_matched_pattern_that_quotes_pattern_shows_its_text() {
    let document = fixtures();
    let json = cell_json(&document, "/rules/rust/no-serve-all", "owner/api");
    assert_eq!(
        json["facts"]["findings"],
        json!([{"file": "/src/main.rs", "line": 1, "text": "serve_every_route"}])
    );
}

#[test]
fn a_groups_counts_name_matched_missing_and_unlinked_rules() {
    let document = fixtures();
    let rust = document
        .groups
        .iter()
        .find(|group| group.id == "/rules/groups/rust")
        .unwrap();
    let api = rust
        .cells
        .iter()
        .find(|cell| cell.repository == "owner/api")
        .unwrap();
    let counts = serde_json::to_value(api.counts).unwrap();
    assert_eq!(counts["matched"], json!(1));
    assert_eq!(counts["missing"], json!(0));
    assert_eq!(counts["unlinked"], json!(0));
    assert_eq!(counts["lacking"], json!(0));
}
