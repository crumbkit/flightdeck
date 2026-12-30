use std::path::{Path, PathBuf};

use crumbkit_process::Cancel;

use super::{
    Checkouts, Mxv, RouteLink, Routes, UnitState, WorkspaceName, WorkspaceRow, WorkspacesError,
    list, show, wire, workspace_counts, workspace_row,
};
use crate::spawn::Program;

/// Returns the path of the fake mxv in `tests/fixtures/mxv`.
fn fake_mxv() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mxv/mxv")
}

/// Returns the fake mxv with the variable `name` set to `value`.
fn mxv_with(name: &str, value: &str) -> Mxv {
    Mxv::new(Program::new(fake_mxv()).env(name, value))
}

/// Returns the row of the workspace `name`.
fn row<'a>(rows: &'a [WorkspaceRow], name: &str) -> &'a WorkspaceRow {
    rows.iter().find(|row| row.name == name).unwrap()
}

#[test]
fn the_list_joins_each_workspace_with_its_status_and_its_routes() {
    let listed = list(&Mxv::new(Program::new(fake_mxv())), &Cancel::new()).unwrap();

    let names: Vec<&str> = listed.rows.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "broken-status",
            "notes-scratch",
            "reading-list",
            "shelf-import"
        ]
    );
    let reading = row(&listed.rows, "reading-list");
    assert_eq!(reading.branch.as_deref(), Some("reading-list"));
    assert_eq!(
        reading.checkouts,
        Checkouts::new(vec!["reading".to_owned(), "shelf".to_owned()], false)
    );
    assert_eq!(reading.ports.get("web"), Some(&41001));
    assert_eq!(reading.declared, Some(3));
    assert_eq!(reading.running, Some(2));
    assert_eq!(reading.pinned, Some(false));
    assert_eq!(
        reading.routes,
        [RouteLink {
            route: "web".to_owned(),
            url: "https://web.reading-list.mxv.localhost".to_owned(),
            unit: Some("web".to_owned()),
        }]
    );
    assert_eq!(row(&listed.rows, "notes-scratch").pinned, Some(true));
    assert_eq!(listed.summary.routes, Routes::Available);
}

#[test]
fn the_summary_counts_workspaces_with_a_unit_running_and_those_with_units_and_none_running() {
    let listed = list(&Mxv::new(Program::new(fake_mxv())), &Cancel::new()).unwrap();

    assert_eq!(listed.summary.workspaces, 4);
    assert_eq!(listed.summary.running, 1);
    assert_eq!(listed.summary.stopped, 1);
}

#[test]
fn a_status_that_reports_a_broken_manifest_marks_its_own_row_with_mxvs_code_and_no_units() {
    let listed = list(&Mxv::new(Program::new(fake_mxv())), &Cancel::new()).unwrap();

    let broken = row(&listed.rows, "broken-status");
    let failure = broken.status_error.as_ref().unwrap();
    assert_eq!(failure.code.as_deref(), Some("mxv::manifest::invalid"));
    assert_eq!(
        failure.message,
        "the manifest of broken-status names no unit kind"
    );
    assert_eq!(broken.declared, None);
    assert_eq!(broken.running, None);
    assert_eq!(broken.units, None);
    for other in ["notes-scratch", "reading-list", "shelf-import"] {
        assert!(row(&listed.rows, other).status_error.is_none(), "{other}");
    }
}

#[test]
fn a_failed_status_marks_each_row_with_mxvs_code_and_still_lists() {
    let listed = list(&mxv_with("FAKE_MXV_STATUS", "fail"), &Cancel::new()).unwrap();

    for row in &listed.rows {
        let failure = row.status_error.as_ref().unwrap();
        assert_eq!(failure.code.as_deref(), Some("mxv::store::unreadable"));
        assert_eq!(row.pinned, None);
    }
}

/// Returns the row that `workspace_row` makes of a listed workspace named
/// `name` whose `mxv status` reports `units`, a JSON array of mxv's rows.
fn row_with_units(name: &str, units: &str) -> WorkspaceRow {
    let listed: wire::ListRow = serde_json::from_str(&format!(r#"{{"name":"{name}"}}"#)).unwrap();
    let status: wire::Status =
        serde_json::from_str(&format!(r#"{{"data":{units},"summary":{{}}}}"#)).unwrap();
    workspace_row(listed, Ok(status), &[])
}

#[test]
fn a_broken_manifest_still_shows_the_units_that_mxv_lists_from_its_run_records() {
    let listed: wire::ListRow = serde_json::from_str(r#"{"name":"triage"}"#).unwrap();
    let status: wire::Status = serde_json::from_str(
        r#"{"data":[{"name":"api","kind":"process","state":"running"}],
            "summary":{"manifest_error":"mxv.toml does not parse",
                       "manifest_error_code":"mxv::manifest::invalid"}}"#,
    )
    .unwrap();

    let joined = workspace_row(listed, Ok(status), &[]);

    assert_eq!(joined.status_error, None);
    assert_eq!(joined.declared, Some(1));
    assert_eq!(joined.running, Some(1));
    assert_eq!(workspace_counts(&[joined]), (1, 0));
}

#[test]
fn a_unit_that_exited_keeps_its_exit_code_even_when_it_is_0() {
    let joined = row_with_units(
        "provisioned",
        r#"[{"name":"web","kind":"process","state":"running"},
            {"name":"mxv-provision","kind":"process","state":"exited","code":0}]"#,
    );

    assert_eq!(
        joined.units.unwrap(),
        [
            UnitState {
                name: "web".to_owned(),
                state: "running".to_owned(),
                code: None,
            },
            UnitState {
                name: "mxv-provision".to_owned(),
                state: "exited".to_owned(),
                code: Some(0),
            },
        ]
    );
    assert_eq!(joined.running, Some(1));
}

#[test]
fn a_workspace_whose_units_are_starting_counts_as_running_and_never_as_stopped() {
    let rows = [
        row_with_units(
            "starting",
            r#"[{"name":"api","kind":"process","state":"starting"},
                {"name":"web","kind":"process","state":"starting"}]"#,
        ),
        row_with_units(
            "changing",
            r#"[{"name":"db","kind":"container","state":"restarting"},
                {"name":"web","kind":"process","state":"stopping"}]"#,
        ),
        row_with_units(
            "stopped",
            r#"[{"name":"api","kind":"process","state":"stopped"},
                {"name":"once","kind":"process","state":"exited","code":0}]"#,
        ),
    ];

    assert_eq!(rows[0].running, Some(0));
    assert_eq!(workspace_counts(&rows), (2, 1));
}

#[test]
fn an_mxv_without_proxy_status_leaves_routes_unavailable_and_still_lists() {
    let listed = list(&mxv_with("FAKE_MXV_PROXY", "refuse"), &Cancel::new()).unwrap();

    assert_eq!(
        listed.summary.routes,
        Routes::Unavailable {
            reason: "this mxv has no proxy status command".to_owned()
        }
    );
    assert!(listed.rows.iter().all(|row| row.routes.is_empty()));
    assert_eq!(row(&listed.rows, "reading-list").running, Some(2));
}

#[test]
fn a_failed_list_reports_mxvs_own_code() {
    let error = list(&mxv_with("FAKE_MXV_LIST", "fail"), &Cancel::new()).unwrap_err();

    let WorkspacesError::MxvFailed { command, code, .. } = &error else {
        panic!("{error:?}");
    };
    assert_eq!(*command, "list");
    assert_eq!(code.as_deref(), Some("mxv::store::unreadable"));
}

#[test]
fn a_missing_mxv_is_reported_as_missing() {
    let error = list(&Mxv::new(Program::new("/no/such/mxv")), &Cancel::new()).unwrap_err();

    assert!(
        matches!(&error, WorkspacesError::MxvMissing { program } if program == "mxv"),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "cannot start mxv: install mxv, or set FLIGHTDECK_MXV to its path"
    );
}

#[test]
fn show_leaves_out_a_route_that_the_proxy_does_not_serve_even_when_it_names_a_unit() {
    let name = WorkspaceName::new("reading-list").unwrap();

    let shown = show(&Mxv::new(Program::new(fake_mxv())), &name, &Cancel::new()).unwrap();

    let api = shown.units.iter().find(|unit| unit.name == "api").unwrap();
    assert!(api.routes.is_empty(), "{:?}", api.routes);
}

#[test]
fn show_gives_each_checkout_and_each_unit_with_its_route() {
    let name = WorkspaceName::new("reading-list").unwrap();

    let shown = show(&Mxv::new(Program::new(fake_mxv())), &name, &Cancel::new()).unwrap();

    assert_eq!(shown.name, "reading-list");
    assert!(!shown.pinned);
    let reading = &shown.checkouts[0];
    assert_eq!(reading.folder, "reading");
    assert_eq!(reading.branch.as_deref(), Some("reading-list"));
    assert_eq!(reading.changes, Some(2));
    let units: Vec<(&str, &str, Option<bool>)> = shown
        .units
        .iter()
        .map(|unit| (unit.name.as_str(), unit.state.as_str(), unit.ready))
        .collect();
    assert_eq!(
        units,
        [
            ("api", "running", Some(true)),
            ("web", "running", Some(false)),
            ("cache", "exited", None)
        ]
    );
    assert_eq!(
        shown.units[1].routes,
        ["https://web.reading-list.mxv.localhost"]
    );
    assert_eq!(
        shown.units[1].ports,
        ["READING_WEB_PORT=41001", "READING_API_PORT=41002"]
    );
    assert_eq!(shown.units[2].code, Some(137));
    assert!(shown.units[0].routes.is_empty());
}

#[test]
fn show_of_a_name_that_mxv_does_not_know_is_not_found() {
    let name = WorkspaceName::new("no-such-workspace").unwrap();

    let error = show(&Mxv::new(Program::new(fake_mxv())), &name, &Cancel::new()).unwrap_err();

    assert!(
        matches!(&error, WorkspacesError::NotFound { name } if name == "no-such-workspace"),
        "{error:?}"
    );
}

#[test]
fn neither_document_holds_an_absolute_path_a_log_or_sandbox_text() {
    let mxv = Mxv::new(Program::new(fake_mxv()));
    let listed = list(&mxv, &Cancel::new()).unwrap();
    let name = WorkspaceName::new("reading-list").unwrap();
    let shown = show(&mxv, &name, &Cancel::new()).unwrap();

    for text in [
        String::from_utf8(listed.to_json()).unwrap(),
        String::from_utf8(shown.to_json()).unwrap(),
    ] {
        assert!(!text.contains("/home/"), "{text}");
        assert!(!text.contains(".log"), "{text}");
        assert!(!text.contains("seatbelt"), "{text}");
        assert!(!text.contains("mirror"), "{text}");
    }
}

#[test]
fn a_unit_name_with_a_line_feed_prints_as_its_escape_in_the_text_of_a_workspace() {
    let name = WorkspaceName::new("reading-list").unwrap();
    let mut shown = show(&Mxv::new(Program::new(fake_mxv())), &name, &Cancel::new()).unwrap();
    shown.units[0].name = "api\nweb".to_owned();

    let text = shown.to_string();

    assert!(text.contains("\napi\\nweb (process): running\n"), "{text}");
}

#[test]
fn a_workspace_holds_a_problem_when_mxv_cannot_read_it_or_a_unit_exited_without_0() {
    let failed = r#"[{"name":"web","kind":"process","state":"exited","code":1}]"#;
    let signalled = r#"[{"name":"web","kind":"process","state":"exited"}]"#;
    let finished = r#"[{"name":"web","kind":"process","state":"exited","code":0}]"#;
    let stopped = r#"[{"name":"web","kind":"process","state":"stopped"}]"#;
    let listed: wire::ListRow = serde_json::from_str(r#"{"name":"lost"}"#).unwrap();
    let unread = super::MxvError {
        code: None,
        message: "mxv status failed".to_owned(),
    };

    assert!(row_with_units("failed", failed).holds_problem());
    assert!(row_with_units("signalled", signalled).holds_problem());
    assert!(workspace_row(listed, Err(unread), &[]).holds_problem());
    assert!(!row_with_units("finished", finished).holds_problem());
    assert!(!row_with_units("stopped", stopped).holds_problem());
}
