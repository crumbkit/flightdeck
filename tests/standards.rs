//! The checks that flightdeck's standards.toml adopts the Rust standards and
//! the rules of crumbkit's standard for each crumbkit crate flightdeck uses,
//! that its `[[job]]` entries give each rule that the `lane`, `skill`, `app`
//! and `page` jobs check those jobs' result, that its suite `gates` holds
//! each job that the required check needs besides `file-size` with that
//! job's result, that the `file-size` job gives REPO-12 its result and the
//! required check fails unless it succeeded, and that the `skill` job runs
//! the skill check that KIT-SKILL-1 names. They also check that
//! repo-standards.toml binds REPO-10 and REPO-11 to secrets.toml.

#![cfg(test)]
#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use serde_json::Value;
use toml::{Table, Value as Toml};

/// The CI jobs that run on every event of ci.yml and whose results the
/// `compliance` job passes to trew, in the order of their `[[job]]` entries
/// in standards.toml. The `file-size` job's entry comes after them.
const JOBS: [&str; 4] = ["lane", "skill", "app", "page"];

/// Each rule that CI judges, with every job that runs one of its checks, in
/// the order that each job's `[[job]]` in standards.toml lists them. The
/// shared lane's clippy and tests in `lane` judge every adopted rule of
/// crumbkit's standard but KIT-1, KIT-3, KIT-SKILL-1 and KIT-USE-1, its
/// tests judge the Rust standards' BASE-21 and SVC-12, and its `debug
/// profile` and `rebuild` steps judge their BASE-59 and BASE-60, the `skill`
/// job judges KIT-SKILL-1, and a review in standards.toml judges KIT-1,
/// KIT-3 and KIT-USE-1. `lane` runs the clippy checks of the Rust standards'
/// rules, and `app` runs the tests that their bindings name, most of which
/// `lane` leaves out, so a rule with both kinds of check takes both jobs'
/// results. `page` runs the Biome lint and the vitest owners test that the
/// TypeScript standards' BASE-7 binding names, and the check of the
/// generated schemas that their BASE-21 binding names.
const JOB_RULES: [(&str, &[&str]); 26] = [
    ("crumbkit/KIT-2", &["lane"]),
    ("crumbkit/KIT-4", &["lane"]),
    ("crumbkit/KIT-5", &["lane"]),
    ("crumbkit/KIT-6", &["lane"]),
    ("crumbkit/KIT-7", &["lane"]),
    ("crumbkit/KIT-8", &["lane"]),
    ("crumbkit/KIT-9", &["lane"]),
    ("crumbkit/KIT-PROC-1", &["lane"]),
    ("crumbkit/KIT-USE-2", &["lane"]),
    ("rust-standards/BASE-21", &["lane"]),
    ("rust-standards/BASE-59", &["lane"]),
    ("rust-standards/BASE-60", &["lane"]),
    ("rust-standards/SVC-12", &["lane"]),
    ("crumbkit/KIT-SKILL-1", &["skill"]),
    ("rust-standards/BASE-5", &["lane", "app"]),
    ("rust-standards/BASE-24", &["lane", "app"]),
    ("rust-standards/BASE-50", &["lane", "app"]),
    ("rust-standards/PROC-1", &["lane", "app"]),
    ("rust-standards/SVC-1", &["lane", "app"]),
    ("rust-standards/SVC-3", &["lane", "app"]),
    ("rust-standards/SVC-2", &["app"]),
    ("rust-standards/SVC-4", &["app"]),
    ("rust-standards/SVC-5", &["app"]),
    ("typescript-standards/EMB-5", &["app"]),
    ("typescript-standards/BASE-7", &["page"]),
    ("typescript-standards/BASE-21", &["page"]),
];

/// The rules bound in rust-standards.toml and ui/typescript-standards.toml
/// that `trew report` judges by the version pin in their index.
const PINNED_RULES: [&str; 2] = ["rust-standards/BASE-58", "typescript-standards/BASE-35"];

/// The cases of the suite `gates`: the jobs that `gate`, the check the
/// ruleset requires, needs before `file-size`. Each case is the last id of
/// its job's `[[job]]`.
const GATES: [&str; 3] = ["lane", "app", "page"];

/// Each profile of crumbkit 0.10.0 with the prefix of its rule ids. The
/// `crumbkit` profile's ids are `KIT-<number>`, so it comes last.
const PROFILES: [(&str, &str); 5] = [
    ("crumbkit-durable", "KIT-DUR-"),
    ("crumbkit-process", "KIT-PROC-"),
    ("crumbkit-skills", "KIT-SKILL-"),
    ("crumbkit-usage", "KIT-USE-"),
    ("crumbkit", "KIT-"),
];

/// The crates that crumbkit/crumbkit publishes, which share one version.
/// crumbkit-starmap is starmap's crate, not crumbkit's, so it is not here.
const CRUMBKIT_CRATES: [&str; 16] = [
    "cargo-crumbkit",
    "crumbkit",
    "crumbkit-aliases",
    "crumbkit-child",
    "crumbkit-client",
    "crumbkit-clock",
    "crumbkit-codes",
    "crumbkit-derive",
    "crumbkit-durable",
    "crumbkit-markdown",
    "crumbkit-process",
    "crumbkit-signal",
    "crumbkit-skills",
    "crumbkit-test",
    "crumbkit-usage",
    "crumbkit-value",
];

/// The repository's root.
fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// Returns the text of the file `name` under the repository root.
fn text(name: &str) -> String {
    std::fs::read_to_string(root().join(name))
        .unwrap_or_else(|error| panic!("{name} is in the repository: {error}"))
}

/// Returns the table that the TOML file `name` under the repository root
/// holds.
fn document(name: &str) -> Table {
    text(name)
        .parse()
        .unwrap_or_else(|error| panic!("{name} is valid TOML: {error}"))
}

/// Returns the strings of the array that `table` holds under `key`.
fn strings(table: &Table, key: &str) -> BTreeSet<String> {
    table
        .get(key)
        .and_then(Toml::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(|value| value.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// Returns the tables of the array of tables `key` in `table`.
fn tables<'a>(table: &'a Table, key: &str) -> Vec<&'a Table> {
    table
        .get(key)
        .and_then(Toml::as_array)
        .map(|values| values.iter().filter_map(Toml::as_table).collect())
        .unwrap_or_default()
}

/// Returns the string that `table` holds under `key`.
fn string<'a>(table: &'a Table, key: &str) -> &'a str {
    table
        .get(key)
        .and_then(Toml::as_str)
        .unwrap_or_else(|| panic!("the table gives no string `{key}`"))
}

/// Returns the `standards` table of crumbkit-standards.toml.
fn map_standards(map: &Table) -> &Table {
    map.get("standards")
        .and_then(Toml::as_table)
        .expect("the map names its standards")
}

/// Returns the profile whose rules `rule` belongs to.
fn profile_of(rule: &str) -> &'static str {
    PROFILES
        .iter()
        .find(|(_, prefix)| {
            rule.strip_prefix(prefix)
                .is_some_and(|rest| rest.chars().all(|c| c.is_ascii_digit()))
        })
        .map(|(profile, _)| *profile)
        .unwrap_or_else(|| panic!("{rule} belongs to no profile of crumbkit 0.10.0"))
}

/// Returns the ids of the rules that the index standards/crumbkit.toml
/// lists for the profiles that crumbkit-standards.toml adopts.
fn adopted_rules() -> BTreeSet<String> {
    let profiles = strings(&document("crumbkit-standards.toml"), "profiles");
    let index = document("standards/crumbkit.toml");
    let rules = index
        .get("rules")
        .and_then(Toml::as_table)
        .expect("the index lists its rules under [rules]");
    rules
        .keys()
        .filter(|rule| profiles.contains(profile_of(rule)))
        .cloned()
        .collect()
}

/// Returns the full names of the rules that a `[[review]]` of
/// standards.toml judges.
fn reviewed_rules() -> BTreeSet<String> {
    tables(&document("standards.toml"), "review")
        .into_iter()
        .map(|review| string(review, "rule").to_owned())
        .collect()
}

#[test]
fn standards_toml_adopts_the_rust_typescript_and_crumbkit_standards_with_their_indexes() {
    let standards = document("standards.toml");
    assert_eq!(string(&standards, "schema"), "trew/standards/v3");
    assert_eq!(string(&standards, "repository"), "crumbkit/flightdeck");
    let adopted: Vec<(&str, &str)> = tables(&standards, "adopt")
        .into_iter()
        .map(|adopt| (string(adopt, "file"), string(adopt, "index")))
        .collect();
    assert_eq!(
        adopted,
        [
            ("rust-standards.toml", "standards/rust-standards.toml"),
            ("crumbkit-standards.toml", "standards/crumbkit.toml"),
            (
                "ui/typescript-standards.toml",
                "standards/typescript-standards.toml"
            ),
            ("repo-standards.toml", "standards/repo-standards.toml"),
        ]
    );
    // Each index names each rule's profile, which trew/index/v3 and newer
    // do. Every index but typescript-standards' is v5, as trew's write-index
    // writes them at the commits their maps name.
    for (_, index) in &adopted {
        let expected = if matches!(
            *index,
            "standards/repo-standards.toml"
                | "standards/rust-standards.toml"
                | "standards/crumbkit.toml"
        ) {
            "trew/index/v5"
        } else {
            "trew/index/v3"
        };
        assert_eq!(
            string(&document(index), "schema"),
            expected,
            "{index} is a {expected} index, which names each rule's profile"
        );
    }
    let map = document("crumbkit-standards.toml");
    assert_eq!(string(&map, "schema"), "crumbkit/adoption/v1");
    let version = map_standards(&map);
    assert_eq!(string(version, "version"), "0.10.0");
    assert_eq!(
        string(version, "commit"),
        string(&document("standards/crumbkit.toml"), "commit"),
        "the map and the index name the same crumbkit commit"
    );
}

#[test]
fn crumbkit_standards_toml_binds_each_rule_of_each_adopted_profile_once() {
    let map = document("crumbkit-standards.toml");
    let bound: Vec<String> = tables(&map, "binding")
        .into_iter()
        .map(|binding| string(binding, "rule").to_owned())
        .collect();
    let unique: BTreeSet<String> = bound.iter().cloned().collect();
    assert_eq!(
        bound.len(),
        unique.len(),
        "a rule is bound twice: {bound:?}"
    );
    assert_eq!(unique, adopted_rules());
}

/// Returns each crumbkit crate with a profile that flightdeck's package
/// names as a normal or build dependency: the crates whose profiles KIT-7
/// asks flightdeck to adopt. A dev-dependency such as crumbkit-test, and a
/// crate that only another crate brings in, such as crumbkit-durable, need
/// none.
fn profiled_dependencies() -> BTreeSet<String> {
    let output = Command::new(env!("CARGO"))
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--offline",
        ])
        .current_dir(root())
        .output()
        .expect("cargo starts");
    assert!(output.status.success(), "{output:?}");
    let metadata: Value =
        serde_json::from_slice(&output.stdout).expect("cargo metadata prints JSON");
    let packages = metadata["packages"].as_array().expect("a packages array");
    packages
        .iter()
        .flat_map(|package| package["dependencies"].as_array().into_iter().flatten())
        .filter(|dependency| dependency["kind"].is_null() || dependency["kind"] == "build")
        .filter_map(|dependency| dependency["name"].as_str())
        .filter(|name| PROFILES.iter().any(|(profile, _)| profile == name))
        .map(str::to_owned)
        .collect()
}

#[test]
fn crumbkit_standards_toml_adopts_the_profile_of_each_crumbkit_crate_flightdeck_uses() {
    assert_eq!(
        strings(&document("crumbkit-standards.toml"), "profiles"),
        profiled_dependencies(),
        "KIT-7: crumbkit-standards.toml's `profiles` names each crumbkit crate with a \
         profile that flightdeck's package names as a normal or build dependency"
    );
}

#[test]
fn cargo_lock_holds_every_crumbkit_crate_at_the_version_crumbkit_standards_toml_names() {
    let map = document("crumbkit-standards.toml");
    let version = string(map_standards(&map), "version");
    let lock = document("Cargo.lock");
    let locked: Vec<(&str, &str)> = tables(&lock, "package")
        .into_iter()
        .map(|package| (string(package, "name"), string(package, "version")))
        .filter(|(name, _)| CRUMBKIT_CRATES.contains(name))
        .collect();
    assert!(
        locked.iter().any(|(name, _)| *name == "crumbkit"),
        "Cargo.lock holds crumbkit: {locked:?}"
    );
    for (name, held) in locked {
        assert_eq!(
            held, version,
            "Cargo.lock holds {name} {held}, and crumbkit-standards.toml adopts crumbkit \
             {version}; move the map, its commit and standards/crumbkit.toml with the crates"
        );
    }
}

#[test]
fn every_index_names_the_same_crumbkit_standards_commit() {
    let standards = document("standards.toml");
    assert_eq!(string(&standards, "set"), "crumbkit/standards");
    let commits: BTreeSet<String> = tables(&standards, "adopt")
        .into_iter()
        .map(|adopt| string(&document(string(adopt, "index")), "groups_commit").to_owned())
        .collect();
    assert_eq!(
        commits.len(),
        1,
        "trew names the standards commit only when every index names the same one: {commits:?}"
    );
}

#[test]
fn the_suite_gates_holds_each_job_that_the_required_check_needs() {
    let standards = document("standards.toml");
    let suites = tables(&standards, "suite");
    let [suite] = suites.as_slice() else {
        panic!("standards.toml declares one suite: {suites:?}");
    };
    assert_eq!(string(suite, "name"), "gates");
    assert_eq!(
        strings(suite, "groups"),
        BTreeSet::from(["testing".to_owned()])
    );
    assert_eq!(strings(suite, "cases"), GATES.map(str::to_owned).into());
    let ci = text(".github/workflows/ci.yml");
    let gate = job(&ci, "gate");
    assert!(
        gate.contains(&format!("\n    needs: [{}, file-size]\n", GATES.join(", "))),
        "the `gate` job needs each case of the suite `gates`, then `file-size`, and no other \
         job: {gate}"
    );
}

/// Runs the script of the `gate` job's one step with `/bin/sh -e`, as
/// GitHub runs it with `bash -e`, with `results` as the results of `lane`,
/// `app`, `page` and `file-size` and `event` as the event's name, and
/// returns whether it passed.
#[cfg(unix)]
fn gate_passes(results: [&str; 4], event: &str) -> bool {
    let ci = text(".github/workflows/ci.yml");
    let gate = job(&ci, "gate");
    let script: Vec<&str> = gate
        .lines()
        .skip_while(|line| line.trim() != "run: |")
        .skip(1)
        .map(str::trim)
        .collect();
    assert!(!script.is_empty(), "the `gate` job has no script: {gate}");
    let [lane, app, page, file_size] = results;
    Command::new("/bin/sh")
        .args(["-e", "-c", &script.join("\n")])
        .env("LANE", lane)
        .env("APP", app)
        .env("PAGE", page)
        .env("FILE_SIZE", file_size)
        .env("EVENT", event)
        .status()
        .unwrap()
        .success()
}

/// The ruleset requires `gate`, so `gate` fails unless `file-size`
/// succeeded: a failed, cancelled or skipped `file-size` job fails it on a
/// pull request and in a `merge_group` run. A skipped one passes only in
/// other runs.
#[cfg(unix)]
#[test]
fn the_gate_fails_on_a_pull_request_unless_file_size_succeeded() {
    let ci = text(".github/workflows/ci.yml");
    let gate = job(&ci, "gate");
    for line in [
        "    if: always() && github.event_name != 'schedule'",
        "          FILE_SIZE: ${{ needs.file-size.result }}",
        "          EVENT: ${{ github.event_name }}",
    ] {
        assert!(
            gate.lines().any(|each| each == line),
            "no `{line}` in {gate}"
        );
    }
    let ok = "success";
    for event in ["pull_request", "merge_group", "push"] {
        assert!(
            gate_passes([ok, ok, ok, ok], event),
            "{event}: all succeeded"
        );
        for result in ["failure", "cancelled"] {
            assert!(
                !gate_passes([ok, ok, ok, result], event),
                "{event}: file-size {result}"
            );
            assert!(
                !gate_passes([result, ok, ok, ok], event),
                "{event}: lane {result}"
            );
        }
        assert!(
            !gate_passes([ok, ok, "skipped", ok], event),
            "{event}: page skipped"
        );
    }
    for event in ["pull_request", "merge_group"] {
        assert!(
            !gate_passes([ok, ok, ok, "skipped"], event),
            "{event}: file-size skipped"
        );
    }
    assert!(
        gate_passes([ok, ok, ok, "skipped"], "push"),
        "push: file-size skipped"
    );
}

/// Returns the full names of the rules of crumbkit's standard that a CI job
/// judges.
fn job_rules() -> BTreeSet<String> {
    JOB_RULES
        .iter()
        .filter(|(rule, _)| rule.starts_with("crumbkit/"))
        .map(|(rule, _)| (*rule).to_owned())
        .collect()
}

#[test]
fn each_crumbkit_rule_takes_a_jobs_result_or_a_review_and_never_both() {
    let judged_by_jobs = job_rules();
    let reviewed: BTreeSet<String> = reviewed_rules()
        .into_iter()
        .filter(|rule| rule.starts_with("crumbkit/"))
        .collect();
    assert!(
        judged_by_jobs.is_disjoint(&reviewed),
        "a rule that a job checks takes the job's result, not a review: {:?}",
        judged_by_jobs.intersection(&reviewed).collect::<Vec<_>>()
    );
    let judged: BTreeSet<String> = judged_by_jobs.union(&reviewed).cloned().collect();
    let adopted: BTreeSet<String> = adopted_rules()
        .into_iter()
        .map(|rule| format!("crumbkit/{rule}"))
        .collect();
    assert_eq!(judged, adopted);
}

#[test]
fn each_bound_rust_or_typescript_rule_is_judged_once() {
    let mut bound: Vec<String> = [
        ("rust-standards.toml", "rust-standards"),
        ("ui/typescript-standards.toml", "typescript-standards"),
    ]
    .into_iter()
    .flat_map(|(file, standard)| {
        tables(&document(file), "binding")
            .into_iter()
            .map(|binding| format!("{standard}/{}", string(binding, "rule")))
            .collect::<Vec<_>>()
    })
    .collect();
    bound.sort();
    let mut covered: Vec<String> = JOB_RULES
        .iter()
        .map(|(rule, _)| (*rule).to_owned())
        .chain(reviewed_rules())
        .filter(|rule| !rule.starts_with("crumbkit/"))
        .chain(PINNED_RULES.map(str::to_owned))
        .collect();
    covered.sort();
    assert_eq!(covered, bound);
}

#[test]
fn the_lane_app_and_page_jobs_run_the_checks_that_their_rules_name() {
    let ci = text(".github/workflows/ci.yml");
    assert!(
        job(&ci, "lane").contains("uses: crumbkit/rust-standards/.github/workflows/rust-lane.yml@"),
        "the `lane` job calls the shared lane, which runs clippy"
    );
    assert!(
        job(&ci, "app").contains(
            "run: cargo nextest run --locked --workspace --all-features --ignore-default-filter"
        ),
        "the `app` job runs every test, with the binaries that `lane` leaves out"
    );
    let page = job(&ci, "page");
    assert!(
        page.contains("run: pnpm run lint"),
        "the `page` job runs Biome, which refuses each effect's globals outside its owner"
    );
    assert!(
        page.contains("run: pnpm run schemas --check"),
        "the `page` job checks the generated schemas against the published JSON Schemas"
    );
    assert!(
        page.contains("run: pnpm run test"),
        "the `page` job runs vitest, whose ui/src/owners.test.ts finds each effect's calls outside its owner"
    );
}

/// Returns the text of the job `name` of ci.yml, up to the comment that
/// opens the next job.
fn job<'a>(ci: &'a str, name: &str) -> &'a str {
    ci.split_once(&format!("\n  {name}:\n"))
        .and_then(|(_, rest)| rest.split("\n\n  # ").next())
        .unwrap_or_else(|| panic!("ci.yml has a `{name}` job"))
}

#[test]
fn the_skill_job_runs_the_skill_check_that_kit_skill_1_names() {
    let ci = text(".github/workflows/ci.yml");
    let skill = job(&ci, "skill");
    let map = document("crumbkit-standards.toml");
    let adopted = string(map_standards(&map), "version");
    assert!(
        skill.contains(&format!(
            "run: cargo install cargo-crumbkit --version {adopted} --locked"
        )),
        "the `skill` job installs cargo-crumbkit {adopted}, the crumbkit release that \
         crumbkit-standards.toml adopts"
    );
    assert!(
        skill.contains("run: cargo crumbkit tool-skill check --bin flightdeck"),
        "KIT-SKILL-1: the `skill` job of ci.yml runs `cargo crumbkit tool-skill check --bin flightdeck`"
    );
}

#[test]
fn the_jobs_that_the_report_takes_results_from_run_on_the_schedule_too() {
    let ci = text(".github/workflows/ci.yml");
    let triggers = ci
        .split_once("\non:\n")
        .and_then(|(_, rest)| rest.split("\n\n").next())
        .expect("ci.yml has an `on` table");
    assert!(
        triggers.contains("  schedule:\n    - cron: "),
        "ci.yml runs on a schedule, so the compliance report judges main daily: {triggers}"
    );
    for name in JOBS {
        assert!(
            !job(&ci, name)
                .lines()
                .any(|line| line.starts_with("    if:")),
            "the `{name}` job runs on every event of ci.yml, the schedule included"
        );
        assert!(
            !job(&ci, name).contains("continue-on-error"),
            "the `{name}` job fails when one of its steps fails"
        );
    }
}

#[test]
fn each_jobs_entry_judges_the_rules_that_the_job_checks_and_then_its_case() {
    let standards = document("standards.toml");
    let entries: Vec<(&str, Vec<String>)> = tables(&standards, "job")
        .into_iter()
        .map(|entry| {
            let judges = entry
                .get("judges")
                .and_then(Toml::as_array)
                .map(|ids| {
                    ids.iter()
                        .filter_map(|id| id.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            (string(entry, "name"), judges)
        })
        .collect();
    let expected: Vec<(&str, Vec<String>)> = JOBS
        .iter()
        .map(|name| {
            let mut judged: Vec<String> = JOB_RULES
                .iter()
                .filter(|(_, jobs)| jobs.contains(name))
                .map(|(rule, _)| (*rule).to_owned())
                .collect();
            if GATES.contains(name) {
                judged.push(format!("gates/{name}"));
            }
            (*name, judged)
        })
        .chain(std::iter::once((
            "file-size",
            vec!["repo-standards/REPO-12".to_owned()],
        )))
        .collect();
    assert_eq!(
        entries, expected,
        "standards.toml has a `[[job]]` for each job, `lane` before `app`, and each judges \
         the rules that the job checks and then its case of the suite `gates`, and the last, \
         `file-size`'s, judges REPO-12 alone"
    );
}

#[test]
fn the_compliance_job_passes_each_jobs_result_to_trew_v0_9_0_on_main() {
    let ci = text(".github/workflows/ci.yml");
    let compliance = job(&ci, "compliance");
    assert!(
        compliance.contains(
            "uses: crumbkit/trew/.github/workflows/compliance.yml@16e6aa0a8a2824a3da36bc54a9dad624fff3eac2"
        ),
        "the `compliance` job calls trew's compliance.yml at v0.9.0: {compliance}"
    );
    let needs = format!("{}, file-size", JOBS.join(", "));
    assert!(
        compliance.contains(&format!("    needs: [{needs}]\n")),
        "the `compliance` job runs after {needs}: {compliance}"
    );
    for condition in [
        "!cancelled()",
        "github.event_name != 'pull_request'",
        "github.event_name != 'merge_group'",
        "github.ref == 'refs/heads/main'",
    ] {
        assert!(
            compliance.contains(condition),
            "the `compliance` job runs only when {condition}: {compliance}"
        );
    }
    assert!(
        compliance.contains("    with:\n      needs: ${{ toJSON(needs) }}"),
        "the `compliance` job passes GitHub's `needs` to trew: {compliance}"
    );
    assert!(
        !compliance.contains("results-artifact"),
        "the `compliance` job reports with no results artifact: {compliance}"
    );
}

#[test]
fn no_job_or_script_of_flightdeck_writes_a_results_file() {
    let ci = text(".github/workflows/ci.yml");
    assert!(
        !ci.contains("\n  results:\n"),
        "ci.yml has no `results` job that writes a results file"
    );
    assert!(
        !ci.contains("compliance-results"),
        "ci.yml names no results script or artifact"
    );
    assert!(
        !root().join("scripts/compliance-results.sh").exists(),
        "trew's `results from-jobs` takes the place of scripts/compliance-results.sh"
    );
}

#[test]
fn the_standards_job_gates_each_pull_request_with_trew_v0_9_0() {
    let ci = text(".github/workflows/ci.yml");
    let standards = job(&ci, "standards");
    assert!(
        standards.contains("    if: github.event_name == 'pull_request'\n"),
        "the `standards` job runs on pull requests: {standards}"
    );
    assert!(
        standards.contains(
            "uses: crumbkit/trew/.github/workflows/compliance.yml@16e6aa0a8a2824a3da36bc54a9dad624fff3eac2"
        ),
        "the `standards` job calls trew's compliance.yml at v0.9.0: {standards}"
    );
    assert!(
        standards.contains("      gate: true"),
        "the `standards` job fails when a rule fails: {standards}"
    );
}

#[test]
fn repo_standards_toml_binds_repo_1_to_agents_md_repo_12_to_the_file_size_job_and_both_secrets_rules_to_secrets_toml()
 {
    let map = document("repo-standards.toml");
    assert_eq!(string(&map, "schema"), "repo-standards/adoption/v1");
    let bindings = tables(&map, "binding");
    let [repo_1, repo_12, repo_10, repo_11] = bindings.as_slice() else {
        panic!("repo-standards.toml binds four rules: {bindings:?}");
    };
    assert_eq!(string(repo_1, "rule"), "REPO-1");
    assert_eq!(
        strings(repo_1, "owners"),
        BTreeSet::from(["AGENTS.md".to_owned()])
    );
    assert_eq!(string(repo_12, "rule"), "REPO-12");
    assert_eq!(
        strings(repo_12, "owners"),
        BTreeSet::from([
            ".github/workflows/ci.yml".to_owned(),
            "every source file".to_owned(),
        ])
    );
    // No workflow here reads a stored secret, so secrets.toml is absent and
    // both secrets rules pass; the first secret that a workflow reads needs
    // its record there.
    assert_eq!(string(repo_10, "rule"), "REPO-10");
    assert!(
        strings(repo_10, "owners").contains("secrets.toml"),
        "REPO-10 is owned by secrets.toml: {repo_10:?}"
    );
    assert_eq!(string(repo_11, "rule"), "REPO-11");
    assert_eq!(
        strings(repo_11, "owners"),
        BTreeSet::from(["secrets.toml".to_owned()])
    );
    assert!(
        tables(&map, "exception").is_empty(),
        "no binding of repo-standards.toml has an exception"
    );
}

/// REPO-12: the `file-size` job runs crumbkit/standards' file-size.yml on
/// each pull request and in each run on main, the schedules included, and
/// its condition also admits merge-queue runs, as file-size.yml's header
/// shows its callers. That workflow downloads bin/file-size from the commit
/// that standards/repo-standards.toml names, so the job pins file-size.yml
/// at the same commit, and the index lists REPO-12.
#[test]
fn the_file_size_job_runs_on_pull_requests_and_on_main_at_the_index_commit() {
    let index = document("standards/repo-standards.toml");
    let commit = string(&index, "commit");
    assert!(
        index
            .get("rules")
            .and_then(Toml::as_table)
            .is_some_and(|rules| rules.contains_key("REPO-12")),
        "the index lists REPO-12"
    );
    let ci = text(".github/workflows/ci.yml");
    let file_size = job(&ci, "file-size");
    assert!(
        file_size.contains(
            "    if: github.event_name == 'pull_request' || github.event_name == 'merge_group' \
             || github.ref == 'refs/heads/main'\n"
        ),
        "the `file-size` job's condition admits pull requests, merge-queue runs and runs on \
         main: {file_size}"
    );
    assert!(
        file_size.contains(&format!(
            "    uses: crumbkit/standards/.github/workflows/file-size.yml@{commit}"
        )),
        "the `file-size` job calls file-size.yml at the index's commit {commit}: {file_size}"
    );
}

/// Returns the files under `directory`, relative to the repository root,
/// whose text calls `expose_secret`.
fn files_that_expose_a_secret(directory: &Path) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let entries = std::fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("{} is readable: {error}", directory.display()));
    for entry in entries {
        let path = entry.expect("a directory entry is readable").path();
        if path.is_dir() {
            found.extend(files_that_expose_a_secret(&path));
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("{} is readable: {error}", path.display()));
            if text.contains("expose_secret") {
                let relative = path
                    .strip_prefix(root())
                    .expect("the file is in the repository");
                found.insert(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    found
}

#[test]
fn the_base_24_binding_lists_exactly_the_files_that_call_expose_secret() {
    let map = document("rust-standards.toml");
    let binding = tables(&map, "binding")
        .into_iter()
        .find(|binding| string(binding, "rule") == "BASE-24")
        .expect("rust-standards.toml binds BASE-24");

    assert_eq!(
        files_that_expose_a_secret(&root().join("src")),
        strings(binding, "owners"),
        "BASE-24: a file calls expose_secret only when the binding's owners list it"
    );
}

/// Returns the files under `directory`, relative to the repository root,
/// whose text `matches` accepts.
fn files_whose_text(directory: &Path, matches: &dyn Fn(&str) -> bool) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let entries = std::fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("{} is readable: {error}", directory.display()));
    for entry in entries {
        let path = entry.expect("a directory entry is readable").path();
        if path.is_dir() {
            found.extend(files_whose_text(&path, matches));
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("{} is readable: {error}", path.display()));
            if matches(&text) {
                let relative = path
                    .strip_prefix(root())
                    .expect("the file is in the repository");
                found.insert(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    found
}

/// Returns the files under src/ and tests/ whose text `matches` accepts.
fn source_files_whose_text(matches: &dyn Fn(&str) -> bool) -> BTreeSet<String> {
    let mut files = files_whose_text(&root().join("src"), matches);
    files.extend(files_whose_text(&root().join("tests"), matches));
    files
}

/// Text that only code taking, waiting on or recovering a `std::sync` lock
/// holds: the names of the poison and guard types and of the read-write lock, the
/// path forms of the refused `Mutex` and `Condvar` methods, and the call
/// forms of the refused methods that no other type in flightdeck has. Each
/// is split with `concat!` so that this file's own text does not hold it.
const LOCK_TEXTS: [&str; 18] = [
    concat!("Poison", "Error"),
    concat!("Lock", "Result"),
    concat!("TryLock", "Error"),
    concat!("Mutex", "Guard"),
    concat!("Rw", "Lock"),
    concat!("Mutex::", "lock"),
    concat!("Mutex::", "try_lock"),
    concat!("Mutex::", "into_inner"),
    concat!("Mutex::", "get_mut"),
    concat!("Mutex::", "clear_poison"),
    concat!("Condvar::", "wait"),
    concat!(".", "lock()"),
    concat!(".", "try_lock("),
    concat!(".", "clear_poison("),
    concat!(".", "try_read("),
    concat!(".", "try_write("),
    concat!(".", "wait_while("),
    concat!(".", "wait_timeout_while("),
];

/// The call forms of refused lock methods that other types share, such as
/// a child process's `wait` and a buffered writer's `into_inner`. The test
/// looks for them only in a file that names `Mutex` or `Condvar`.
const SHARED_LOCK_CALL_TEXTS: [&str; 4] = [
    concat!(".", "wait("),
    concat!(".", "wait_timeout("),
    concat!(".", "into_inner()"),
    concat!(".", "get_mut()"),
];

/// The standard streams' own `lock`, which takes no `std::sync` lock.
const STREAM_LOCKS: [&str; 3] = [
    concat!("stdin().", "lock()"),
    concat!("stdout().", "lock()"),
    concat!("stderr().", "lock()"),
];

/// Whether `text` holds the text of a call that takes, waits on or
/// recovers a `std::sync` lock.
fn calls_a_lock_method(text: &str) -> bool {
    let text = STREAM_LOCKS
        .iter()
        .fold(text.to_owned(), |text, stream| text.replace(stream, ""));
    let names_a_lock = text.contains(concat!("Mu", "tex")) || text.contains(concat!("Cond", "var"));
    LOCK_TEXTS.iter().any(|needle| text.contains(needle))
        || (names_a_lock
            && SHARED_LOCK_CALL_TEXTS
                .iter()
                .any(|needle| text.contains(needle)))
}

fn base_50_owners() -> BTreeSet<String> {
    let map = document("rust-standards.toml");
    let binding = tables(&map, "binding")
        .into_iter()
        .find(|binding| string(binding, "rule") == "BASE-50")
        .expect("rust-standards.toml binds BASE-50");
    strings(binding, "owners")
}

#[test]
fn the_base_50_binding_lists_exactly_the_files_that_allow_a_lock_method() {
    let allowance = format!("reason = \"{}:", "BASE-50");

    assert_eq!(
        source_files_whose_text(&|text| text.contains(&allowance)),
        base_50_owners(),
        "BASE-50: a file allows a lock method only when the binding's owners list it"
    );
}

#[test]
fn the_base_50_binding_lists_exactly_the_files_that_call_a_lock_method() {
    assert_eq!(
        source_files_whose_text(&calls_a_lock_method),
        base_50_owners(),
        "BASE-50: a file takes, waits on or recovers a std::sync lock only when the binding's owners list it"
    );
}

/// The text of a call that reads the time: the path forms of the refused
/// clock reads, and the call form of `elapsed`, which only `Instant` and
/// `SystemTime` have in flightdeck. Each is split with `concat!` so that
/// this file's own text does not hold it.
const CLOCK_TEXTS: [&str; 5] = [
    concat!("Instant::", "now"),
    concat!("SystemTime::", "now"),
    concat!("Timestamp::", "now"),
    concat!("ZonedDateTime::", "now"),
    concat!(".", "elapsed("),
];

/// Whether `text` holds the text of a call that reads the time.
fn reads_the_clock(text: &str) -> bool {
    CLOCK_TEXTS.iter().any(|needle| text.contains(needle))
}

fn base_5_owners() -> BTreeSet<String> {
    let map = document("rust-standards.toml");
    let binding = tables(&map, "binding")
        .into_iter()
        .find(|binding| string(binding, "rule") == "BASE-5")
        .expect("rust-standards.toml binds BASE-5");
    strings(binding, "owners")
}

/// The line at a crate root that lets code compiled only for tests call the
/// methods that clippy.toml refuses (BASE-5). It is split with `concat!` so
/// that this file's own text gives no other line a BASE-5 reason.
const TEST_CODE_ALLOWANCE: &str = concat!(
    "#![cfg_attr(test, allow(clippy::disallowed_methods, reason = \"BASE-",
    "5: test code\"))]"
);

#[test]
fn the_base_5_binding_lists_exactly_the_files_that_allow_a_clock_read() {
    let allowance = format!("reason = \"{}:", "BASE-5");
    let allows = |text: &str| {
        text.lines()
            .any(|line| line != TEST_CODE_ALLOWANCE && line.contains(&allowance))
    };

    assert_eq!(
        source_files_whose_text(&allows),
        base_5_owners(),
        "BASE-5: a file allows a clock read only when the binding's owners list it"
    );
}

#[test]
fn src_lib_rs_alone_lifts_the_effect_lint_and_only_for_test_code() {
    // rustfmt splits a long attribute over lines, so the search ignores
    // whitespace.
    let lifts = |text: &str| {
        let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        compact.matches("allow(clippy::disallowed_methods").count()
    };
    let lib = std::fs::read_to_string(root().join("src/lib.rs")).expect("src/lib.rs is readable");

    assert_eq!(
        files_whose_text(&root().join("src"), &|text| lifts(text) > 0),
        BTreeSet::from(["src/lib.rs".to_owned()]),
        "BASE-5: no file under src/ but the crate root lifts disallowed_methods"
    );
    assert_eq!(lifts(&lib), 1, "src/lib.rs lifts disallowed_methods once");
    assert!(
        lib.lines().any(|line| line == TEST_CODE_ALLOWANCE),
        "src/lib.rs lifts disallowed_methods only for test code, with exactly {TEST_CODE_ALLOWANCE}"
    );
}

#[test]
fn the_base_5_binding_lists_exactly_the_files_that_read_the_clock() {
    assert_eq!(
        source_files_whose_text(&reads_the_clock),
        base_5_owners(),
        "BASE-5: a file reads the time only when the binding's owners list it; read it through crumbkit_clock instead"
    );
}

/// BASE-21's limit on the lines of a production `.rs` file.
const LINE_LIMIT: usize = 1_000;

/// Whether the file at `path`, relative to the repository root, holds only
/// tests, which BASE-21 leaves out: a `tests.rs` file or a file under a
/// `tests/` folder.
fn holds_only_tests(path: &str) -> bool {
    path.ends_with("/tests.rs") || path.contains("/tests/")
}

#[test]
fn no_production_rust_file_under_src_has_more_than_1000_lines() {
    let over: Vec<String> = files_whose_text(&root().join("src"), &|_| true)
        .into_iter()
        .filter(|path| !holds_only_tests(path))
        .filter_map(|path| {
            let lines = text(&path).lines().count();
            (lines > LINE_LIMIT).then(|| format!("{path} has {lines} lines"))
        })
        .collect();
    assert!(
        over.is_empty(),
        "BASE-21: a production .rs file has at most {LINE_LIMIT} lines; split each of these by responsibility: {over:?}"
    );
}

#[test]
fn the_base_21_test_leaves_out_only_files_that_hold_only_tests() {
    assert!(holds_only_tests("src/server/tests.rs"));
    assert!(holds_only_tests("src/runner/tests/fixtures.rs"));
    assert!(!holds_only_tests("src/server.rs"));
    assert!(!holds_only_tests("src/workflows/place.rs"));
    assert!(!holds_only_tests("src/contests.rs"));
}

/// Text that only code building a Board or mxv command holds: the SQL of a
/// `board query` of Board's `records` table, the words that choose the
/// personal board and start `board log` at a commit, the words of the Board
/// commands that the project pages' buttons run, and the words of mxv's
/// workspace and proxy queries. Each is a string literal's opening, so a
/// comment that names a command does not match.
const STORE_TEXTS: [&str; 10] = [
    "SELECT ",
    "FROM records",
    "\"--personal\"",
    "\"--at\"",
    "\"plans\"",
    "\"--tasks\"",
    "\"--option\"",
    "\"--words=",
    "\"--workspace=",
    "\"proxy\"",
];

/// Whether `text` holds the text of code that builds a Board query or
/// write, or an mxv query.
fn builds_a_store_command(text: &str) -> bool {
    STORE_TEXTS.iter().any(|needle| text.contains(needle))
}

fn svc_12_owners() -> BTreeSet<String> {
    let map = document("rust-standards.toml");
    let binding = tables(&map, "binding")
        .into_iter()
        .find(|binding| string(binding, "rule") == "SVC-12")
        .expect("rust-standards.toml binds SVC-12");
    strings(binding, "owners")
}

#[test]
fn the_svc_12_binding_lists_exactly_the_files_that_build_a_board_or_mxv_command() {
    let builders: BTreeSet<String> = files_whose_text(&root().join("src"), &builds_a_store_command)
        .into_iter()
        .filter(|path| !holds_only_tests(path))
        .collect();
    assert_eq!(
        builders,
        svc_12_owners(),
        "SVC-12: only the owners of Board and mxv build their SQL and argument vectors; \
         call a typed operation of spawn::board, spawn::board::write or spawn::mxv instead"
    );
}

/// The test of tests/replies.rs that compares each recorded reply.
const RECORDED_REPLY_TEST: &str =
    "each_recorded_request_gets_a_reply_with_every_recorded_field_and_type";

#[test]
fn the_svc_3_binding_names_both_shape_checks_and_no_check_is_skipped() {
    let map = document("rust-standards.toml");
    let binding = tables(&map, "binding")
        .into_iter()
        .find(|binding| string(binding, "rule") == "SVC-3")
        .expect("rust-standards.toml binds SVC-3");
    let checks = strings(binding, "checks");
    let names = |needle: &str| checks.iter().any(|check| check.contains(needle));
    assert!(
        names("check_released_shapes") && names("tests/conventions.rs"),
        "SVC-3 names crumbkit-test's released shape check, which tests/conventions.rs runs: {checks:?}"
    );
    assert!(
        names(&format!("{RECORDED_REPLY_TEST} in tests/replies.rs")),
        "SVC-3 names the recorded reply test of tests/replies.rs: {checks:?}"
    );
    assert!(
        text("tests/replies.rs").contains(&format!("fn {RECORDED_REPLY_TEST}()")),
        "tests/replies.rs holds the test that SVC-3 names"
    );
    let conventions = text("tests/conventions.rs");
    assert!(
        conventions.contains("crumbkit_test::conventions!(SUITE);"),
        "tests/conventions.rs runs crumbkit's checks, the released shape check among them"
    );
    assert!(
        !conventions.contains("ReleasedShapes"),
        "tests/conventions.rs skips no released shape check, which SVC-3 relies on"
    );
}
