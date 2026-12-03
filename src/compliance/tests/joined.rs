//! Unit tests of joined rows: a group the config's `[matrix] one_row` names
//! draws as one row, and with `written = "per-group"` the written rules draw
//! one row per group. Each joined cell reads its worst member's state.

use serde_json::{Value, json};

use super::super::config::{Config, ProblemKind, Written};
use super::super::document::{self, Read, Section};
use super::super::joined::{self, JoinedBy, JoinedRow};
use super::{API, APP, CONFIG, at_hours, missing, read, value};
use crate::compliance::ComplianceDocument;
use crate::compliance::report::Report;
use crate::compliance::state::CellState;

/// The group of the two budget rules.
const BUDGETS: &str = "/rules/groups/documentation-budgets";

/// The group of the two version rules.
const TOOLCHAINS: &str = "/rules/groups/toolchains";

/// The group of two written rules.
const WRITING: &str = "/rules/groups/writing";

/// The `[matrix]` table that draws the budgets and the toolchains as one
/// row each.
const ONE_ROW: &str =
    "[matrix]\none_row = [\"/rules/groups/toolchains\", \"/rules/groups/documentation-budgets\"]\n";

/// Returns `report` with a second budget rule, `/rules/docs/agents-md`,
/// beside `/rules/rust/file-size` that uses `agents_used` of 200 words, a
/// second version rule, `/rules/toolchains/node`, beside
/// `/rules/toolchains/rust`, each pair in a group of its own, and the written
/// rules `/rules/rust/docs` and `/rules/writing/plain-pr` in a third.
fn grouped(text: &str, agents_used: u64) -> Value {
    let mut report = value(text);
    let rules = report["rules"].as_array_mut().unwrap();
    let copy = |id: &str| {
        rules
            .iter()
            .find(|rule| rule["id"] == id && rule["source"] == "imposed")
            .unwrap()
            .clone()
    };
    let mut budget = copy("/rules/rust/file-size");
    budget["id"] = json!("/rules/docs/agents-md");
    budget["used"] = json!(agents_used);
    budget["max"] = json!(200);
    budget["over"] = json!([]);
    budget["result"] = json!(if agents_used > 200 { "over" } else { "within" });
    let mut node = copy("/rules/toolchains/rust");
    node["id"] = json!("/rules/toolchains/node");
    node["result"] = json!("within");
    node["behind"] = json!([]);
    node["pins"] = json!([{"file": "/.node-version", "line": 1, "found": "26.13.0"}]);
    rules.push(budget);
    rules.push(node);
    for rule in rules.iter_mut().filter(|rule| rule["source"] == "imposed") {
        let group = match rule["id"].as_str().unwrap() {
            "/rules/rust/file-size" | "/rules/docs/agents-md" => BUDGETS,
            "/rules/toolchains/rust" | "/rules/toolchains/node" => TOOLCHAINS,
            "/rules/rust/docs" | "/rules/writing/plain-pr" => WRITING,
            _ => continue,
        };
        rule["groups"] = json!([group]);
    }
    let groups = report["groups"].as_array_mut().unwrap();
    let template = groups[0].clone();
    for (id, title) in [
        (BUDGETS, "Documentation budgets"),
        (TOOLCHAINS, "Toolchains"),
        (WRITING, "Writing"),
    ] {
        let mut group = template.clone();
        group["id"] = json!(id);
        group["title"] = json!(title);
        groups.push(group);
    }
    report
}

/// The fixture config with `matrix` after it.
fn config_with(matrix: &str) -> Result<Config, super::super::config::ConfigProblem> {
    Config::parse(&format!("{CONFIG}\n{matrix}"))
}

/// The grouped reports of owner/app, whose agents-md is over its budget at
/// 256 words, and owner/api, whose agents-md is within it at 191.
fn grouped_reports() -> [Value; 2] {
    [grouped(APP, 256), grouped(API, 191)]
}

/// The document of the fixture config with `matrix` over the grouped
/// reports, and no report for owner/ci and owner/gone.
fn grouped_document(matrix: &str, reports: &[Value; 2]) -> ComplianceDocument {
    let reads = [read(&reports[0]), read(&reports[1]), missing(), missing()].map(Read::from);
    document::build(&config_with(matrix).unwrap(), &reads, &at_hours(1))
}

/// The joined row of `group` in `document`.
fn joined_row<'a>(document: &'a ComplianceDocument, group: &str) -> &'a JoinedRow {
    document
        .joined
        .iter()
        .find(|row| row.group == group)
        .unwrap_or_else(|| panic!("no joined row {group}"))
}

/// Checks `matrix` against the grouped reports.
fn checked(matrix: &str) -> Result<(), super::super::config::ConfigProblem> {
    let config = config_with(matrix)?;
    let reports = grouped_reports();
    let read: Vec<Report> = reports.iter().map(|report| read(report).unwrap()).collect();
    let reports: Vec<&Report> = read.iter().collect();
    joined::check(&config.matrix, &reports, false)
}

#[test]
fn a_one_row_group_draws_one_row_with_each_repositorys_value() {
    let document = grouped_document(ONE_ROW, &grouped_reports());
    let groups: Vec<&str> = document
        .joined
        .iter()
        .map(|row| row.group.as_str())
        .collect();
    assert_eq!(groups, [TOOLCHAINS, BUDGETS], "in the config's order");
    let budgets = joined_row(&document, BUDGETS);
    assert_eq!(budgets.title, "Documentation budgets");
    assert_eq!(budgets.by, JoinedBy::OneRow);
    assert_eq!(budgets.section, Section::Measured);
    assert_eq!(
        budgets.members,
        ["/rules/docs/agents-md", "/rules/rust/file-size"]
    );
    let [app, api, ci, gone] = budgets.cells.as_slice() else {
        panic!("one cell per repository");
    };
    assert_eq!(app.repository, "owner/app");
    assert_eq!(app.state, CellState::Failing);
    assert_eq!(app.deciding, ["/rules/docs/agents-md"]);
    assert_eq!(app.reaching, budgets.members);
    assert_eq!(api.state, CellState::Failing);
    assert_eq!(api.deciding, ["/rules/rust/file-size"]);
    assert_eq!(ci.state, CellState::NotReadable);
    assert_eq!(gone.deciding, budgets.members);
    let toolchains = joined_row(&document, TOOLCHAINS);
    assert_eq!(toolchains.cells[0].state, CellState::Current);
    assert_eq!(toolchains.cells[1].state, CellState::Failing);
    assert_eq!(toolchains.cells[1].deciding, ["/rules/toolchains/rust"]);
    // Each member keeps its own row, which holds its value in each column.
    let agents = document
        .rows
        .iter()
        .find(|row| row.id == "/rules/docs/agents-md")
        .unwrap();
    assert_eq!(agents.cells[0].facts.as_ref().unwrap().used, Some(256));
}

#[test]
fn a_config_without_matrix_joins_no_row_and_writes_no_joined_field() {
    let document = grouped_document("", &grouped_reports());
    assert!(document.joined.is_empty());
    let json = serde_json::to_value(&document).unwrap();
    assert!(json.get("joined").is_none(), "{json}");
}

#[test]
fn a_joined_cell_whose_worst_member_cannot_be_read_names_that_member() {
    let [mut app, api] = grouped_reports();
    for rule in app["rules"].as_array_mut().unwrap() {
        if rule["id"] == "/rules/toolchains/node" {
            rule["result"] = json!("unreadable");
            rule["code"] = json!("board::rules::capture_failed");
        }
    }
    let document = grouped_document(ONE_ROW, &[app, api]);
    let cell = &joined_row(&document, TOOLCHAINS).cells[0];
    assert_eq!(cell.state, CellState::NotReadable);
    assert_eq!(cell.deciding, ["/rules/toolchains/node"]);
}

#[test]
fn an_unknown_one_row_group_is_refused_with_its_line() {
    let matrix = "[matrix]\none_row = [\"/rules/groups/toolchain\"]\n";
    let problem = checked(matrix).unwrap_err();
    assert_eq!(problem.kind, ProblemKind::GroupUnknown);
    let line = format!("{CONFIG}\n{matrix}")
        .lines()
        .position(|line| line.starts_with("one_row"))
        .unwrap()
        + 1;
    assert_eq!(problem.line, Some(line));
    assert_eq!(
        problem.message,
        "[matrix] one_row names /rules/groups/toolchain, which no report carries"
    );
}

#[test]
fn a_known_group_is_admitted() {
    checked(ONE_ROW).unwrap();
}

#[test]
fn a_rule_in_two_one_row_groups_is_refused_naming_both() {
    let problem =
        checked("[matrix]\none_row = [\"/rules/groups/rust\", \"/rules/groups/server\"]\n")
            .unwrap_err();
    assert_eq!(problem.kind, ProblemKind::GroupOverlap);
    assert_eq!(
        problem.message,
        "/rules/rust/server is in two one_row groups, /rules/groups/rust and /rules/groups/server"
    );
}

#[test]
fn two_disjoint_one_row_groups_build() {
    checked(ONE_ROW).unwrap();
    let document = grouped_document(ONE_ROW, &grouped_reports());
    assert_eq!(document.joined.len(), 2);
}

#[test]
fn an_unknown_written_word_is_refused() {
    let problem = config_with("[matrix]\nwritten = \"per-team\"\n").unwrap_err();
    assert_eq!(problem.kind, ProblemKind::Invalid);
    assert!(
        problem.message.contains("[matrix] written"),
        "{}",
        problem.message
    );
    assert!(problem.message.contains("per-team"), "{}", problem.message);
}

#[test]
fn the_per_group_written_word_is_read() {
    let config = config_with("[matrix]\nwritten = \"per-group\"\n").unwrap();
    assert_eq!(config.matrix.written, Written::PerGroup);
}

#[test]
fn the_per_rule_written_word_is_read_and_is_the_default() {
    let config = config_with("[matrix]\nwritten = \"per-rule\"\n").unwrap();
    assert_eq!(config.matrix.written, Written::PerRule);
    assert_eq!(config_with("").unwrap().matrix.written, Written::PerRule);
}

#[test]
fn per_group_draws_the_written_rules_one_row_per_group() {
    let document = grouped_document("[matrix]\nwritten = \"per-group\"\n", &grouped_reports());
    let writing = joined_row(&document, WRITING);
    assert_eq!(writing.by, JoinedBy::Written);
    assert_eq!(writing.section, Section::Written);
    assert_eq!(
        writing.members,
        ["/rules/rust/docs", "/rules/writing/plain-pr"]
    );
    assert_eq!(writing.cells[0].state, CellState::Written);
    assert_eq!(writing.cells[0].reaching.len(), 2);
    // A group's measured members stay out of its written row.
    let server = joined_row(&document, "/rules/groups/server");
    assert_eq!(
        server.members,
        ["/rules/payments/v1-signer-owed", "/rules/rust/server"]
    );
    let groups: Vec<&str> = document
        .joined
        .iter()
        .map(|row| row.group.as_str())
        .collect();
    assert_eq!(
        groups,
        ["/rules/groups/rust", "/rules/groups/server", WRITING],
        "by path"
    );
}

#[test]
fn per_rule_draws_no_written_group_row() {
    let document = grouped_document("[matrix]\nwritten = \"per-rule\"\n", &grouped_reports());
    assert!(document.joined.is_empty());
}

#[test]
fn a_one_row_groups_written_members_stay_in_its_row_under_per_group() {
    let document = grouped_document(
        "[matrix]\none_row = [\"/rules/groups/server\"]\nwritten = \"per-group\"\n",
        &grouped_reports(),
    );
    let server = joined_row(&document, "/rules/groups/server");
    assert_eq!(server.by, JoinedBy::OneRow);
    assert_eq!(server.section, Section::Zero);
    let elsewhere: Vec<&str> = document
        .joined
        .iter()
        .filter(|row| row.members.contains(&"/rules/rust/server".to_owned()))
        .map(|row| row.group.as_str())
        .collect();
    assert_eq!(
        elsewhere,
        ["/rules/groups/server"],
        "a rule in a one_row group draws only there"
    );
}
