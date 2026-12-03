//! `flightdeck compliance build` through the binary, against the config in
//! `tests/fixtures/compliance/` and the reports that the pinned Board
//! printed beside it (`tests/fixtures/board/make-reports.sh`).
//!
//! The document the fixtures build is `tests/fixtures/compliance/
//! compliance.json`, the sample that the pages and the headless packages
//! read, and the text summary is `tests/golden/compliance/summary.txt`.
//! The `rules/report/v2` reports that Board 0.1.7 printed are kept under
//! `tests/fixtures/compliance/reports-v2/`, and are read until the owner's
//! board runs Board 0.1.10. The document they build is
//! `tests/golden/compliance/v2.json`, and `v2-0.5.json` beside it is the
//! document Flightdeck 0.5 built from them.
//! `SNAPSHOTS=overwrite cargo test` rewrites the goldens, and never
//! `v2-0.5.json`. The contract test needs
//! the Board that `scripts/install-test-tools.sh` installs.
//!
//! `tests/fixtures/board/rules-report-v3-lacking.schema.json` is Board's
//! v3 schema with the contains checker's `lacking` result, copied from
//! crumbkit/board#486 at 9ca5b2cc. Board's main does not yet print it, so
//! the pinned Board installs the copy without it. A report with a lacking
//! contains rule is checked against it.

#![cfg(test)]
#![expect(
    clippy::disallowed_methods,
    reason = "the test starts the flightdeck binary and the pinned board"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::Value;

/// Returns the path of `relative` in the repository.
fn here(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

/// The fixture config.
fn config() -> PathBuf {
    here("tests/fixtures/compliance/compliance.toml")
}

/// The fixture reports directory.
fn reports() -> PathBuf {
    here("tests/fixtures/compliance/reports")
}

/// Reads the JSON file at `path`.
fn json_file(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// One hour after the reports in `reports` were made, so every report reads
/// current and owner/app's suite run is within the window.
fn built_at_of(reports: &Path) -> String {
    let report = json_file(&reports.join("owner/app.json"));
    let generated: jiff::Timestamp = report["generated"].as_str().unwrap().parse().unwrap();
    let at = generated
        .checked_add(jiff::SignedDuration::from_hours(1))
        .unwrap();
    format!("{at:.0}")
}

/// Runs flightdeck with `args` and a cleared environment.
fn flightdeck(args: &[&str]) -> Output {
    let state = tempfile::tempdir().unwrap();
    Command::new(env!("CARGO_BIN_EXE_flightdeck"))
        .args(args)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("XDG_STATE_HOME", state.path())
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// Runs `flightdeck compliance build` over the fixtures with `extra`.
fn build(extra: &[&str]) -> Output {
    build_of(&reports(), extra)
}

/// Runs `flightdeck compliance build` over the fixture config and the
/// reports in `reports`, one hour after they were made, with `extra`.
fn build_of(reports: &Path, extra: &[&str]) -> Output {
    let config = config();
    let at = built_at_of(reports);
    let mut args = vec![
        "compliance",
        "build",
        "--config",
        config.to_str().unwrap(),
        "--reports",
        reports.to_str().unwrap(),
        "--built-at",
        &at,
        "--build-run",
        "Build run #412",
    ];
    args.extend(extra);
    flightdeck(&args)
}

/// Compares `actual` with the file at `relative`, or rewrites it when
/// `SNAPSHOTS=overwrite` is set.
fn golden(relative: &str, actual: &[u8]) {
    let path = here(relative);
    if std::env::var_os("SNAPSHOTS").is_some_and(|value| value == "overwrite") {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let expected = std::fs::read(&path).unwrap_or_default();
    assert_eq!(
        String::from_utf8_lossy(actual),
        String::from_utf8_lossy(&expected),
        "{} differs; run SNAPSHOTS=overwrite cargo test to rewrite it",
        path.display()
    );
}

/// Fails with the standard error unless `output` exited with `code`.
fn assert_exit(output: &Output, code: i32) {
    assert_eq!(
        output.status.code(),
        Some(code),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Fails the test with every place where `document` breaks `schema`.
fn assert_valid(schema: &Value, document: &Value) {
    let validator = jsonschema::validator_for(schema).unwrap();
    let problems: Vec<String> = validator
        .iter_errors(document)
        .map(|error| format!("{error} at {}", error.instance_path()))
        .collect();
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn compliance_build_prints_a_line_per_repository_with_its_report_time_and_counts() {
    let output = build(&[]);
    assert_exit(&output, 0);
    golden("tests/golden/compliance/summary.txt", &output.stdout);
}

#[test]
fn compliance_build_json_prints_the_sample_document_that_matches_its_published_schema() {
    let output = build(&["--json"]);
    assert_exit(&output, 0);
    golden("tests/fixtures/compliance/compliance.json", &output.stdout);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(document["schema"], "flightdeck/compliance/v1");
    assert_valid(
        &json_file(&here("tests/golden/schemas/flightdeck-compliance-v1.json")),
        &document,
    );
}

/// Copies the fixture reports of `names` into a new directory, with
/// `change` applied to owner/api's.
fn copied(names: &[&str], change: impl Fn(&mut Value)) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let owner = dir.path().join("owner");
    std::fs::create_dir(&owner).unwrap();
    for name in names {
        let mut report = json_file(&reports().join(format!("owner/{name}.json")));
        if *name == "api" {
            change(&mut report);
        }
        std::fs::write(
            owner.join(format!("{name}.json")),
            serde_json::to_vec(&report).unwrap(),
        )
        .unwrap();
    }
    dir
}

/// Gives `/rules/rust/server` in `report` the targets `targets`.
fn server_targets(report: &mut Value, targets: &Value) {
    for rule in report["rules"].as_array_mut().unwrap() {
        if rule["id"] == "/rules/rust/server" {
            rule["targets"] = targets.clone();
        }
    }
}

#[test]
fn two_reports_that_give_a_rule_different_targets_print_one_warning_and_still_build() {
    let dir = copied(&["app", "api"], |report| {
        server_targets(report, &serde_json::json!(["body"]));
    });
    let output = build_of(dir.path(), &[]);
    assert_exit(&output, 0);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let warnings: Vec<&str> = stderr
        .lines()
        .filter(|line| line.starts_with("Warning"))
        .collect();
    assert_eq!(
        warnings,
        [
            "Warning flightdeck::compliance::reports_disagree: the reports of owner/api and owner/app give the rule /rules/rust/server different targets; owner/api's, first by repository name, decides"
        ],
        "{stderr}"
    );
    let output = build_of(dir.path(), &["--json"]);
    assert_exit(&output, 0);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        document["data"]["warnings"][0]["reports"],
        serde_json::json!(["owner/api", "owner/app"])
    );
}

#[test]
fn two_reports_that_agree_on_a_rules_targets_print_no_warning() {
    let dir = copied(&["app", "api"], |report| {
        server_targets(report, &serde_json::json!(["file"]));
    });
    let output = build_of(dir.path(), &[]);
    assert_exit(&output, 0);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("Warning"), "{stderr}");
}

#[test]
fn out_writes_compliance_json_with_the_document_that_json_prints() {
    let out = tempfile::tempdir().unwrap();
    let output = build(&["--json", "--out", out.path().to_str().unwrap()]);
    assert_exit(&output, 0);
    // The printed document also names the files it wrote, under `site`,
    // which compliance.json leaves out.
    let mut printed: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(printed["data"]["site"].is_object(), "{printed}");
    printed["data"].as_object_mut().unwrap().remove("site");
    let written: Value =
        serde_json::from_slice(&std::fs::read(out.path().join("compliance.json")).unwrap())
            .unwrap();
    assert_eq!(written, printed);
    let mut names: Vec<_> = std::fs::read_dir(out.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["compliance.html", "compliance.json"],
        "no temporary file is left"
    );
}

#[test]
fn out_into_a_missing_directory_fails_with_out_failed() {
    let out = tempfile::tempdir().unwrap();
    let missing = out.path().join("missing");
    let output = build(&["--json", "--out", missing.to_str().unwrap()]);
    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(failure["code"], "flightdeck::compliance::out_failed");
}

#[cfg(unix)]
#[test]
fn a_failed_write_leaves_the_earlier_compliance_json_unchanged() {
    use std::os::unix::fs::PermissionsExt as _;

    let out = tempfile::tempdir().unwrap();
    let earlier = out.path().join("compliance.json");
    std::fs::write(&earlier, b"earlier\n").unwrap();
    let read_only = std::fs::Permissions::from_mode(0o555);
    std::fs::set_permissions(out.path(), read_only).unwrap();
    let output = build(&["--json", "--out", out.path().to_str().unwrap()]);
    std::fs::set_permissions(out.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(failure["code"], "flightdeck::compliance::out_failed");
    assert_eq!(std::fs::read(&earlier).unwrap(), b"earlier\n");
}

#[test]
fn a_config_of_another_schema_fails_with_config_invalid_and_its_line() {
    let dir = tempfile::tempdir().unwrap();
    let text = std::fs::read_to_string(config()).unwrap().replace(
        "flightdeck/compliance-config/v1",
        "flightdeck/compliance-config/v9",
    );
    let path = dir.path().join("compliance.toml");
    std::fs::write(&path, text).unwrap();
    let reports = reports();
    let output = flightdeck(&[
        "compliance",
        "build",
        "--config",
        path.to_str().unwrap(),
        "--reports",
        reports.to_str().unwrap(),
        "--json",
    ]);
    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(failure["code"], "flightdeck::compliance::config_invalid");
    assert_eq!(failure["fields"]["line"], 3, "{failure}");
}

#[test]
fn a_trial_folder_outside_the_imposed_root_fails_with_trial_outside_root_and_its_line() {
    let dir = tempfile::tempdir().unwrap();
    let text = std::fs::read_to_string(config()).unwrap().replace(
        "from = \"owner/controls\"\n",
        "from = \"owner/controls\"\ntrial = \"/trial\"\n",
    );
    let line = text
        .lines()
        .position(|line| line.starts_with("trial = "))
        .unwrap()
        + 1;
    let path = dir.path().join("compliance.toml");
    std::fs::write(&path, text).unwrap();
    let reports = reports();
    let out = dir.path().join("site");
    std::fs::create_dir(&out).unwrap();
    let output = flightdeck(&[
        "compliance",
        "build",
        "--config",
        path.to_str().unwrap(),
        "--reports",
        reports.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
        "--json",
    ]);
    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        failure["code"],
        "flightdeck::compliance::trial_outside_root"
    );
    assert_eq!(failure["fields"]["line"], line, "{failure}");
    assert_eq!(
        std::fs::read_dir(&out).unwrap().count(),
        0,
        "nothing was written"
    );
}

#[test]
fn an_invalid_report_fails_only_its_own_column() {
    let dir = tempfile::tempdir().unwrap();
    let owner = dir.path().join("owner");
    std::fs::create_dir(&owner).unwrap();
    for name in ["app", "ci"] {
        std::fs::copy(
            reports().join(format!("owner/{name}.json")),
            owner.join(format!("{name}.json")),
        )
        .unwrap();
    }
    std::fs::write(owner.join("api.json"), "{\"$type\": \"rules/report/v1\"}").unwrap();
    let config = config();
    let output = flightdeck(&[
        "compliance",
        "build",
        "--config",
        config.to_str().unwrap(),
        "--reports",
        dir.path().to_str().unwrap(),
        "--json",
    ]);
    assert_exit(&output, 0);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    let states: Vec<&Value> = document["data"]["repositories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|column| &column["report"])
        .collect();
    assert_eq!(
        states,
        ["current", "invalid_report", "current", "no_report"],
        "{document}"
    );
    let api = &document["data"]["repositories"][1];
    assert_eq!(api["field"], "$type");
    let message = api["message"].as_str().unwrap();
    assert!(
        message.contains("rules/report/v1")
            && message.contains("Board 0.1.10")
            && message.contains("rules/report/v2 or rules/report/v3"),
        "{message}"
    );
}

/// The v2 fixture reports directory: the reports Board 0.1.7 printed, which
/// Flightdeck 0.5 read.
fn reports_v2() -> PathBuf {
    here("tests/fixtures/compliance/reports-v2")
}

/// Writes owner/app's and owner/ci's reports from `app_ci` and owner/api's
/// from `api`, which are fixture report directories, into a new directory.
fn mixed(app_ci: &Path, api: &Path) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let owner = dir.path().join("owner");
    std::fs::create_dir(&owner).unwrap();
    for (name, from) in [("app", app_ci), ("api", api), ("ci", app_ci)] {
        std::fs::copy(
            from.join(format!("owner/{name}.json")),
            owner.join(format!("{name}.json")),
        )
        .unwrap();
    }
    dir
}

/// Runs `flightdeck compliance build --json` over the fixture config and
/// the reports in `reports` at `at`, and returns the document.
fn build_json_at(reports: &Path, at: &str) -> Value {
    let config = config();
    let output = flightdeck(&[
        "compliance",
        "build",
        "--config",
        config.to_str().unwrap(),
        "--reports",
        reports.to_str().unwrap(),
        "--built-at",
        at,
        "--json",
    ]);
    assert_exit(&output, 0);
    serde_json::from_slice(&output.stdout).unwrap()
}

/// The report states of `document`'s columns, in order.
fn report_states(document: &Value) -> Vec<&str> {
    document["data"]["repositories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|column| column["report"].as_str().unwrap())
        .collect()
}

/// Fails unless every field of `expected` is in `actual` with the same
/// value, at every depth; `actual` may hold more fields. `path` names
/// where the two are compared.
fn assert_holds(actual: &Value, expected: &Value, path: &str) {
    match (actual, expected) {
        (Value::Object(actual), Value::Object(expected)) => {
            for (key, value) in expected {
                let at = format!("{path}.{key}");
                let found = actual.get(key).unwrap_or_else(|| panic!("{at} is missing"));
                assert_holds(found, value, &at);
            }
        }
        (Value::Array(actual), Value::Array(expected)) => {
            assert_eq!(actual.len(), expected.len(), "{path} has another length");
            for (index, (found, value)) in actual.iter().zip(expected).enumerate() {
                assert_holds(found, value, &format!("{path}[{index}]"));
            }
        }
        _ => assert_eq!(actual, expected, "{path} differs"),
    }
}

#[test]
fn compliance_build_reads_v2_reports_into_every_field_flightdeck_0_5_built_from_them() {
    let output = build_of(&reports_v2(), &["--json"]);
    assert_exit(&output, 0);
    golden("tests/golden/compliance/v2.json", &output.stdout);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_valid(
        &json_file(&here("tests/golden/schemas/flightdeck-compliance-v1.json")),
        &document,
    );
    // The document Flightdeck 0.5 built from the same reports. The v3
    // reader added fields, such as the v3 lists of a cell's facts; every
    // field 0.5 wrote keeps its value, but for the imposed commit, which a
    // build not told one now takes from the newest report, so each report
    // on that commit reads not behind.
    let mut expected = json_file(&here("tests/golden/compliance/v2-0.5.json"));
    let commit = expected["data"]["repositories"][0]["rules_commit"].clone();
    expected["data"]["imposed"]["commit"] = commit;
    for column in expected["data"]["repositories"].as_array_mut().unwrap() {
        if let Some(drift) = column.get_mut("drift").filter(|drift| drift.is_object()) {
            drift["behind"] = Value::Bool(false);
        }
    }
    assert_holds(&document, &expected, "");
}

#[test]
fn a_page_with_v2_and_v3_reports_builds_every_column() {
    let dir = mixed(&reports_v2(), &reports());
    // An hour after the v3 report, which is the later; the v2 reports are
    // still within the window.
    let document = build_json_at(dir.path(), &built_at_of(&reports()));
    assert_eq!(
        report_states(&document),
        ["current", "current", "current", "no_report"],
        "{document}"
    );
}

#[test]
fn a_report_of_another_type_reads_invalid_and_names_both_versions() {
    let dir = mixed(&reports_v2(), &reports());
    std::fs::write(
        dir.path().join("owner/api.json"),
        "{\"$type\": \"rules/report/v4\"}",
    )
    .unwrap();
    let document = build_json_at(dir.path(), &built_at_of(&reports_v2()));
    assert_eq!(
        report_states(&document),
        ["current", "invalid_report", "current", "no_report"],
        "{document}"
    );
    let api = &document["data"]["repositories"][1];
    assert_eq!(api["field"], "$type");
    let message = api["message"].as_str().unwrap();
    assert!(
        message.contains("flightdeck reads rules/report/v2 or rules/report/v3"),
        "{message}"
    );
}

#[test]
fn the_v2_reports_validate_against_the_copy_of_boards_v2_schema() {
    let schema = json_file(&here("tests/fixtures/board/rules-report-v2.schema.json"));
    for name in ["app", "api", "ci"] {
        let report = json_file(&reports_v2().join(format!("owner/{name}.json")));
        assert_eq!(report["$type"], "rules/report/v2");
        assert_valid(&schema, &report);
    }
}

#[test]
fn the_sample_reports_validate_against_the_copy_of_boards_v3_schema() {
    let schema = json_file(&here("tests/fixtures/board/rules-report-v3.schema.json"));
    for name in ["app", "api", "ci"] {
        let report = json_file(&reports().join(format!("owner/{name}.json")));
        assert_eq!(report["$type"], "rules/report/v3");
        assert_valid(&schema, &report);
    }
}

/// owner/api's report as a Board with the contains checker prints it, with
/// its exists rule turned into a contains rule whose files lack an
/// expression.
fn with_lacking() -> Value {
    let mut report = json_file(&reports().join("owner/api.json"));
    for rule in report["rules"].as_array_mut().unwrap() {
        rule["lacking"] = serde_json::json!([]);
        rule["omitted"]["lacking"] = serde_json::json!(0);
        if rule["id"] == "/rules/docs/reference" {
            rule["checker"] = serde_json::json!({"check": "contains", "file": "/patterns/sections.txt", "each": true});
            rule["result"] = serde_json::json!("lacking");
            rule["missing"] = serde_json::json!([]);
            rule["lacking"] =
                serde_json::json!([{"line": 2, "files": ["/docs/big.md"], "omitted": 0}]);
        }
    }
    for group in report["groups"].as_array_mut().unwrap() {
        group["counts"]["lacking"] = serde_json::json!(0);
    }
    report
}

#[test]
fn a_report_with_a_lacking_contains_rule_validates_against_boards_v3_schema_with_lacking() {
    let schema = json_file(&here(
        "tests/fixtures/board/rules-report-v3-lacking.schema.json",
    ));
    assert_valid(&schema, &with_lacking());
}

#[test]
fn the_sample_reports_lack_only_what_boards_v3_schema_with_lacking_adds() {
    let schema = json_file(&here(
        "tests/fixtures/board/rules-report-v3-lacking.schema.json",
    ));
    let report = json_file(&reports().join("owner/api.json"));
    let validator = jsonschema::validator_for(&schema).unwrap();
    let errors: Vec<String> = validator
        .iter_errors(&report)
        .map(|error| error.to_string())
        .collect();
    assert!(!errors.is_empty());
    assert!(
        errors.iter().all(|error| error.contains("\"lacking\"")),
        "{errors:#?}"
    );
}

#[test]
fn the_fixture_config_validates_against_the_published_config_schema() {
    let text = std::fs::read_to_string(config()).unwrap();
    let config: Value = toml::from_str(&text).unwrap();
    assert_valid(
        &json_file(&here(
            "tests/golden/schemas/flightdeck-compliance-config-v1.json",
        )),
        &config,
    );
}

/// The Board that `scripts/install-test-tools.sh` installs, or a failure
/// that says to run it. The script installs it on Unix alone.
#[cfg(unix)]
fn pinned_board() -> PathBuf {
    let path = here(&format!(
        "target/test-tools/bin/board{}",
        std::env::consts::EXE_SUFFIX
    ));
    assert!(
        path.is_file(),
        "{} is missing; run scripts/install-test-tools.sh to install the pinned Board",
        path.display()
    );
    path
}

#[cfg(unix)]
#[test]
fn the_copy_of_boards_v3_report_schema_matches_what_the_pinned_board_installs() {
    // This Board serves the report's schema through `board plugin enable
    // rules`, which writes it into a board's `.board/types/`, and not
    // through `board schemas show`.
    let board = pinned_board();
    let home = tempfile::tempdir().unwrap();
    let controls = home.path().join("controls");
    std::fs::create_dir_all(controls.join(".board")).unwrap();
    std::fs::write(
        controls.join(".board/board.json"),
        r#"{"$type": "board/config/v1", "commit_on_put": false}"#,
    )
    .unwrap();
    let git = Command::new("git")
        .args(["init", "-q"])
        .current_dir(&controls)
        .output()
        .unwrap();
    assert!(git.status.success(), "{git:?}");
    let enabled = Command::new(&board)
        .args(["plugin", "enable", "rules"])
        .current_dir(&controls)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path().join("config"))
        .env("XDG_DATA_HOME", home.path().join("data"))
        .env("XDG_STATE_HOME", home.path().join("state"))
        .env("XDG_CACHE_HOME", home.path().join("cache"))
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        enabled.status.success(),
        "{}",
        String::from_utf8_lossy(&enabled.stderr)
    );
    assert_eq!(
        json_file(&controls.join(".board/types/rules/report/v3.schema.json")),
        json_file(&here("tests/fixtures/board/rules-report-v3.schema.json")),
        "the pinned Board's rules/report/v3 differs from the copy; run tests/fixtures/board/make-reports.sh with it"
    );
}

#[test]
fn rules_commit_marks_a_report_of_another_commit_behind_and_refuses_a_value_that_is_no_commit() {
    let read = json_file(&reports().join("owner/app.json"));
    let current = read["board"]["rules_commit"].as_str().unwrap().to_owned();
    let output = build(&["--json", "--rules-commit", &current]);
    assert_exit(&output, 0);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(document["data"]["imposed"]["commit"], current.as_str());
    assert_eq!(
        document["data"]["repositories"][0]["drift"]["behind"],
        false
    );
    let newer = "a".repeat(40);
    let output = build(&["--json", "--rules-commit", &newer]);
    assert_exit(&output, 0);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(document["data"]["repositories"][0]["drift"]["behind"], true);
    let output = build(&["--rules-commit", "main"]);
    assert_exit(&output, 2);
}

#[test]
fn without_rules_commit_the_build_names_the_newest_reports_commit_and_says_so() {
    let read = json_file(&reports().join("owner/app.json"));
    let current = read["board"]["rules_commit"].as_str().unwrap().to_owned();
    let output = build(&["--json"]);
    assert_exit(&output, 0);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(document["data"]["imposed"]["commit"], current.as_str());
    assert_eq!(document["data"]["imposed"]["commit_from"], "newest_report");
    assert_eq!(
        document["data"]["repositories"][0]["drift"]["behind"],
        false
    );
    let output = build(&["--json", "--rules-commit", &current]);
    assert_exit(&output, 0);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(document["data"]["imposed"]["commit_from"], "flag");
}

/// Runs `flightdeck compliance build --json --out <dir>/site` over the
/// fixture reports with the fixture config and `matrix` after it, and returns
/// the output, the site directory and the line of the config that holds
/// `marker`.
fn build_with_matrix(matrix: &str, marker: &str) -> (Output, tempfile::TempDir, usize) {
    build_with_matrix_from(matrix, marker, &reports())
}

/// Builds as [`build_with_matrix`] does, reading the reports in `reports`.
fn build_with_matrix_from(
    matrix: &str,
    marker: &str,
    reports: &Path,
) -> (Output, tempfile::TempDir, usize) {
    let dir = tempfile::tempdir().unwrap();
    let text = format!("{}\n{matrix}", std::fs::read_to_string(config()).unwrap());
    let line = text
        .lines()
        .position(|line| line.starts_with(marker))
        .map_or(0, |at| at + 1);
    let path = dir.path().join("compliance.toml");
    std::fs::write(&path, text).unwrap();
    let out = dir.path().join("site");
    std::fs::create_dir(&out).unwrap();
    // A copy of the fixture reports differs only in the reports a test
    // breaks, so the time comes from the fixture's own owner/app report.
    let at = built_at_of(&crate::reports());
    let output = flightdeck(&[
        "compliance",
        "build",
        "--config",
        path.to_str().unwrap(),
        "--reports",
        reports.to_str().unwrap(),
        "--built-at",
        &at,
        "--out",
        out.to_str().unwrap(),
        "--json",
    ]);
    (output, dir, line)
}

/// The files the build wrote into the site directory of `dir`.
fn site_files(dir: &tempfile::TempDir) -> usize {
    std::fs::read_dir(dir.path().join("site")).unwrap().count()
}

#[test]
fn a_config_without_matrix_builds_todays_golden_document() {
    let output = build(&["--json"]);
    assert_exit(&output, 0);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(document["data"].get("joined").is_none(), "{document}");
    golden("tests/fixtures/compliance/compliance.json", &output.stdout);
}

#[test]
fn an_unknown_one_row_group_exits_1_and_writes_nothing() {
    let (output, dir, line) = build_with_matrix(
        "[matrix]\none_row = [\"/rules/groups/toolchain\"]\n",
        "one_row",
    );
    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(failure["code"], "flightdeck::compliance::group_unknown");
    assert_eq!(failure["fields"]["line"], line, "{failure}");
    assert!(
        failure["message"]
            .as_str()
            .unwrap()
            .contains("[matrix] one_row names /rules/groups/toolchain, which no report carries"),
        "{failure}"
    );
    assert_eq!(site_files(&dir), 0, "nothing was written");
}

#[test]
fn an_unknown_one_row_group_builds_when_a_report_cannot_be_read() {
    // A report the build cannot read, such as a rules/report/v1 report or
    // one that is not JSON, may carry the group, so the build writes the
    // page and names that report.
    let unreadable: [fn(&str) -> String; 2] = [
        |text| text.replacen("rules/report/v3", "rules/report/v1", 1),
        |_| "this is not JSON".to_owned(),
    ];
    for rewrite in unreadable {
        let copied = tempfile::tempdir().unwrap();
        let owner = copied.path().join("owner");
        std::fs::create_dir(&owner).unwrap();
        for entry in std::fs::read_dir(reports().join("owner")).unwrap() {
            let path = entry.unwrap().path();
            let text = std::fs::read_to_string(&path).unwrap();
            let text = if path.ends_with("app.json") {
                rewrite(&text)
            } else {
                text
            };
            std::fs::write(owner.join(path.file_name().unwrap()), text).unwrap();
        }
        let (output, dir, _) = build_with_matrix_from(
            "[matrix]\none_row = [\"/rules/groups/toolchain\"]\n",
            "one_row",
            copied.path(),
        );
        assert_exit(&output, 0);
        let written = json_file(&dir.path().join("site/compliance.json"));
        let app = written["data"]["repositories"]
            .as_array()
            .unwrap()
            .iter()
            .find(|column| column["name"] == "owner/app")
            .unwrap()
            .clone();
        assert_eq!(app["report"], "invalid_report", "{app}");
    }
}

#[test]
fn a_known_group_builds() {
    let (output, dir, _) =
        build_with_matrix("[matrix]\none_row = [\"/rules/groups/rust\"]\n", "one_row");
    assert_exit(&output, 0);
    let written = json_file(&dir.path().join("site/compliance.json"));
    let joined = &written["data"]["joined"];
    assert_eq!(joined[0]["group"], "/rules/groups/rust", "{joined}");
    assert_eq!(joined[0]["by"], "one_row");
    assert_valid(
        &json_file(&here("tests/golden/schemas/flightdeck-compliance-v1.json")),
        &written,
    );
}

#[test]
fn a_rule_in_two_one_row_groups_exits_1() {
    let (output, dir, line) = build_with_matrix(
        "[matrix]\none_row = [\"/rules/groups/rust\", \"/rules/groups/server\"]\n",
        "one_row",
    );
    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(failure["code"], "flightdeck::compliance::group_overlap");
    assert_eq!(failure["fields"]["line"], line, "{failure}");
    assert!(
        failure["message"].as_str().unwrap().contains(
            "/rules/rust/server is in two one_row groups, /rules/groups/rust and /rules/groups/server"
        ),
        "{failure}"
    );
    assert_eq!(site_files(&dir), 0, "nothing was written");
}

/// The fixture reports with owner/app's suite in the rust and server
/// groups.
fn suite_in_two_groups() -> tempfile::TempDir {
    let dir = copied(&["app", "api", "ci"], |_| {});
    let path = dir.path().join("owner/app.json");
    let mut app = json_file(&path);
    app["suites"][0]["groups"] = serde_json::json!(["/rules/groups/rust", "/rules/groups/server"]);
    std::fs::write(&path, serde_json::to_vec(&app).unwrap()).unwrap();
    dir
}

#[test]
fn a_suite_in_two_one_row_groups_exits_1_and_writes_nothing() {
    let reports = suite_in_two_groups();
    // A rule in both groups would refuse first, so the rust group alone
    // holds the rules here, and the suite is the one member they share.
    let rust_only = copied(&["app", "api", "ci"], |_| {});
    for name in ["app", "api", "ci"] {
        let path = rust_only.path().join(format!("owner/{name}.json"));
        let mut report = json_file(&reports.path().join(format!("owner/{name}.json")));
        for rule in report["rules"].as_array_mut().unwrap() {
            let groups: Vec<Value> = rule["groups"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|group| *group != "/rules/groups/server")
                .cloned()
                .collect();
            rule["groups"] = Value::Array(groups);
        }
        std::fs::write(&path, serde_json::to_vec(&report).unwrap()).unwrap();
    }
    let (output, dir, line) = build_with_matrix_from(
        "[matrix]\none_row = [\"/rules/groups/rust\", \"/rules/groups/server\"]\n",
        "one_row",
        rust_only.path(),
    );
    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(failure["code"], "flightdeck::compliance::group_overlap");
    assert_eq!(failure["fields"]["line"], line, "{failure}");
    assert!(
        failure["message"].as_str().unwrap().contains(
            "/suites/app-rust-standard is in two one_row groups, /rules/groups/rust and /rules/groups/server"
        ),
        "{failure}"
    );
    assert_eq!(site_files(&dir), 0, "nothing was written");
}

#[test]
fn a_suite_in_one_one_row_group_builds_its_row_in_the_suites_section() {
    let reports = suite_in_two_groups();
    let (output, _dir, _) = build_with_matrix_from(
        "[matrix]\none_row = [\"/rules/groups/rust\"]\n",
        "one_row",
        reports.path(),
    );
    assert_exit(&output, 0);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    let joined = &document["data"]["joined"][0];
    assert!(
        joined["members"]
            .as_array()
            .unwrap()
            .contains(&Value::from("/suites/app-rust-standard")),
        "{joined}"
    );
    assert_eq!(joined["section"], "measured", "its first member's section");
}

#[test]
fn an_unknown_written_word_exits_1_with_config_invalid_naming_the_field() {
    let (output, dir, line) = build_with_matrix("[matrix]\nwritten = \"per-team\"\n", "written");
    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(failure["code"], "flightdeck::compliance::config_invalid");
    assert_eq!(failure["fields"]["line"], line, "{failure}");
    assert!(
        failure["message"]
            .as_str()
            .unwrap()
            .contains("[matrix] written"),
        "{failure}"
    );
    assert_eq!(site_files(&dir), 0, "nothing was written");
}

#[test]
fn the_per_group_written_word_builds_a_written_row_per_group() {
    let (output, dir, _) = build_with_matrix("[matrix]\nwritten = \"per-group\"\n", "written");
    assert_exit(&output, 0);
    let written = json_file(&dir.path().join("site/compliance.json"));
    let by: Vec<&Value> = written["data"]["joined"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| &row["by"])
        .collect();
    assert!(
        !by.is_empty() && by.iter().all(|by| *by == "written"),
        "{by:?}"
    );
}
