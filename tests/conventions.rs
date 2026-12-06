//! flightdeck's convention tests, which hold its command tree, tool record,
//! help pages, examples and failure codes to crumbkit's conventions with
//! crumbkit-test. They live in an integration test so that the checks that
//! run the built binary can find it. `SNAPSHOTS=overwrite cargo test`
//! rewrites the golden files under `tests/golden/` and the command
//! reference in `docs/commands.md`.

#![cfg(test)]

use clap::CommandFactory as _;
use crumbkit_flightdeck::{CODES, Cli, TOOL};
use crumbkit_test::{
    Allow, Budget, Examples, Failing, PathBudgets, Recoveries, Rule, Suite, Twins, Unprovoked,
};

/// The budgets of the paths through flightdeck's help, which are crumbkit's
/// defaults.
const PATH_BUDGETS: PathBudgets<'_> =
    PathBudgets::new("tests/golden/examples").nodes(&[Budget::new(
        "skills print",
        9_100,
        "Its output is the whole skill, which crumbkit-skills prints, and the root's page lists every resource.",
    )]);

/// flightdeck's built binary and the directory that holds its example
/// golden files.
const EXAMPLES: Examples<'_> =
    Examples::new(env!("CARGO_BIN_EXE_flightdeck"), "tests/golden/examples").allow(ALLOW);

/// The command line that provokes each code which a short run provokes.
const STARTS: &[Failing<'_>] = &[Failing::new(
    crumbkit_flightdeck::model::TOOL_NOT_FOUND,
    &["open", "./no-such-tool", "--no-browser"],
)];

/// The reason that no command of flightdeck provokes a code of the `run` or
/// `choices` area.
const NO_RUN: &str =
    "No flightdeck command runs a tool's commands yet; the runner returns the code.";

/// The reason that no command line provokes a workspaces code in the
/// convention tests: each needs an mxv that the test sets up.
const NEEDS_MXV: &str = "Only an mxv that fails, is missing or lacks the workspace provokes it, and a command line sets no variable; tests/workspaces.rs provokes it with a fake mxv.";

/// The reason that no command line provokes the workspace name code.
const NAME_FROM_PAGE: &str = "Only the page's route returns it; the command line refuses such a name as a usage error before flightdeck runs.";

/// The reason that no command line provokes a compliance code in the
/// convention tests: each needs a config file or an `--out` directory that
/// the test sets up.
const NEEDS_FILES: &str = "Only a config file that breaks its rules, or an --out directory that cannot be written, provokes it; tests/compliance.rs provokes it.";

/// The reason that no command line provokes the code of a missing page.
const NEEDS_TEMPLATE: &str = "Only a flightdeck whose embedded page lacks the document's marker provokes it; tests/compliance_site.rs provokes it with such a page.";

/// The reason that no command line provokes the code of a missing gh.
const NEEDS_NO_GH: &str = "Only a PATH without gh provokes it, and a command line sets no variable; tests/compliance_fetch.rs provokes it.";

/// The reason that no command line provokes the codes of a config record
/// the board lacks and of a missing Board.
const NEEDS_CONFIG_BOARD: &str = "Only a board that lacks the config record, or a PATH without Board, provokes it, and a command line sets no variable; tests/compliance_fetch.rs provokes it with a fake board.";

/// The reason that no command line provokes a workflows code in the
/// convention tests: each needs a board that the test sets up.
const NEEDS_BOARD: &str = "Only a Board that is missing, fails or lacks the graph provokes it, and a command line sets no variable; tests/workflows.rs provokes it with a fake board.";

/// The reason that no command line provokes the graph slug code.
const SLUG_FROM_PAGE: &str = "Only the page's route returns it; the command line refuses such a slug as a usage error before flightdeck runs.";

/// The reason that no command line provokes a projects code in the
/// convention tests: each needs a board that the test sets up.
const NEEDS_PROJECTS_BOARD: &str = "Only a Board that lacks the projects plugin or the project provokes it, and a command line sets no variable; tests/projects.rs provokes it with a fake board.";

/// The reason that no command line provokes the project name code.
const NAME_OF_PROJECT_FROM_PAGE: &str = "Only the page's route returns it; the command line refuses such a name or mount as a usage error before flightdeck runs.";

/// The reason that no command line provokes the code of a refused button.
const ACTION_FROM_PAGE: &str =
    "Only the page's button route returns it; no command of flightdeck runs a button's command.";

/// The reason that no command line provokes a plugin install code.
const NEEDS_DATA_HOME: &str = "Only an environment with no data directory, or a plugins directory that cannot be written, provokes it; tests/plugin.rs and src/plugin/tests.rs provoke them.";

/// The codes that the recovery check provokes with no command line.
const UNPROVOKED_RECOVERIES: &[Unprovoked<'_>] = &[
    Unprovoked::new(
        crumbkit_flightdeck::model::TOOL_LOAD,
        "Only a tool that prints something other than its description provokes it; tests/model.rs provokes it with fake tools.",
    ),
    Unprovoked::new(
        crumbkit_flightdeck::SERVER_FAILED,
        "Only a system that refuses a socket, a random read or a temporary file provokes it.",
    ),
    Unprovoked::new(
        crumbkit_flightdeck::TOOL_SEARCH_PATH,
        "Only a launch directory whose name holds PATH's separator provokes it; tests/open.rs provokes the code.",
    ),
    Unprovoked::new(
        crumbkit_flightdeck::ENVIRONMENT_INVALID,
        "Only a FLIGHTDECK_PORT that is not a port provokes it, and a command line sets no variable; tests/open.rs provokes the code.",
    ),
    Unprovoked::new(crumbkit_flightdeck::compliance::CONFIG_INVALID, NEEDS_FILES),
    Unprovoked::new(
        crumbkit_flightdeck::compliance::TRIAL_OUTSIDE_ROOT,
        NEEDS_FILES,
    ),
    Unprovoked::new(crumbkit_flightdeck::compliance::GROUP_UNKNOWN, NEEDS_FILES),
    Unprovoked::new(crumbkit_flightdeck::compliance::GROUP_OVERLAP, NEEDS_FILES),
    Unprovoked::new(crumbkit_flightdeck::compliance::OUT_FAILED, NEEDS_FILES),
    Unprovoked::new(crumbkit_flightdeck::compliance::NO_PAGE, NEEDS_TEMPLATE),
    Unprovoked::new(crumbkit_flightdeck::compliance::fetch::NO_GH, NEEDS_NO_GH),
    Unprovoked::new(
        crumbkit_flightdeck::compliance::NO_CONFIG,
        NEEDS_CONFIG_BOARD,
    ),
    Unprovoked::new(
        crumbkit_flightdeck::compliance::NO_BOARD,
        NEEDS_CONFIG_BOARD,
    ),
    Unprovoked::new(crumbkit_flightdeck::workspaces::MXV_MISSING, NEEDS_MXV),
    Unprovoked::new(crumbkit_flightdeck::workspaces::MXV_FAILED, NEEDS_MXV),
    Unprovoked::new(
        crumbkit_flightdeck::workspaces::WORKSPACE_NOT_FOUND,
        NEEDS_MXV,
    ),
    Unprovoked::new(
        crumbkit_flightdeck::workspaces::WORKSPACE_NAME,
        NAME_FROM_PAGE,
    ),
    Unprovoked::new(crumbkit_flightdeck::workflows::BOARD_NOT_FOUND, NEEDS_BOARD),
    Unprovoked::new(crumbkit_flightdeck::workflows::BOARD_FAILED, NEEDS_BOARD),
    Unprovoked::new(crumbkit_flightdeck::workflows::GRAPH_NOT_FOUND, NEEDS_BOARD),
    Unprovoked::new(crumbkit_flightdeck::workflows::GRAPH_SLUG, SLUG_FROM_PAGE),
    Unprovoked::new(
        crumbkit_flightdeck::projects::NO_PLUGIN,
        NEEDS_PROJECTS_BOARD,
    ),
    Unprovoked::new(
        crumbkit_flightdeck::projects::PROJECT_NOT_FOUND,
        NEEDS_PROJECTS_BOARD,
    ),
    Unprovoked::new(
        crumbkit_flightdeck::projects::PROJECT_NAME,
        NAME_OF_PROJECT_FROM_PAGE,
    ),
    Unprovoked::new(
        crumbkit_flightdeck::projects::ACTION_REFUSED,
        ACTION_FROM_PAGE,
    ),
    Unprovoked::new(crumbkit_flightdeck::projects::READ_ONLY, ACTION_FROM_PAGE),
    Unprovoked::new(
        crumbkit_flightdeck::projects::NEEDS_CONFIRMATION,
        ACTION_FROM_PAGE,
    ),
    Unprovoked::new(
        crumbkit_flightdeck::projects::CONFIRMATION,
        ACTION_FROM_PAGE,
    ),
    Unprovoked::new(crumbkit_flightdeck::plugin::NO_DATA_HOME, NEEDS_DATA_HOME),
    Unprovoked::new(crumbkit_flightdeck::plugin::INSTALL_FAILED, NEEDS_DATA_HOME),
    Unprovoked::area("flightdeck", "run", NO_RUN),
    Unprovoked::area("flightdeck", "choices", NO_RUN),
];

/// The codes that have no twin: the admitted twin of a refused `open`
/// serves the page until it is stopped and never exits by itself, and no
/// command of flightdeck returns a run's code yet.
const UNTWINNED: &[Unprovoked<'_>] = &[
    Unprovoked::new(
        crumbkit_flightdeck::model::TOOL_NOT_FOUND,
        "Its admitted twin, flightdeck open shelf, serves until it is stopped; tests/open.rs provokes the code.",
    ),
    Unprovoked::new(
        crumbkit_flightdeck::model::TOOL_LOAD,
        "Only a tool that prints something other than its description provokes it; tests/model.rs provokes it with fake tools.",
    ),
    Unprovoked::new(
        crumbkit_flightdeck::SERVER_FAILED,
        "Only a system that refuses a socket, a random read or a temporary file provokes it.",
    ),
    Unprovoked::new(
        crumbkit_flightdeck::TOOL_SEARCH_PATH,
        "Only a launch directory whose name holds PATH's separator provokes it; tests/open.rs provokes the code.",
    ),
    Unprovoked::new(
        crumbkit_flightdeck::ENVIRONMENT_INVALID,
        "Only a FLIGHTDECK_PORT that is not a port provokes it, and a command line sets no variable; tests/open.rs provokes the code.",
    ),
    Unprovoked::new(crumbkit_flightdeck::compliance::CONFIG_INVALID, NEEDS_FILES),
    Unprovoked::new(
        crumbkit_flightdeck::compliance::TRIAL_OUTSIDE_ROOT,
        NEEDS_FILES,
    ),
    Unprovoked::new(crumbkit_flightdeck::compliance::GROUP_UNKNOWN, NEEDS_FILES),
    Unprovoked::new(crumbkit_flightdeck::compliance::GROUP_OVERLAP, NEEDS_FILES),
    Unprovoked::new(crumbkit_flightdeck::compliance::OUT_FAILED, NEEDS_FILES),
    Unprovoked::new(crumbkit_flightdeck::compliance::NO_PAGE, NEEDS_TEMPLATE),
    Unprovoked::new(crumbkit_flightdeck::compliance::fetch::NO_GH, NEEDS_NO_GH),
    Unprovoked::new(
        crumbkit_flightdeck::compliance::NO_CONFIG,
        NEEDS_CONFIG_BOARD,
    ),
    Unprovoked::new(
        crumbkit_flightdeck::compliance::NO_BOARD,
        NEEDS_CONFIG_BOARD,
    ),
    Unprovoked::new(crumbkit_flightdeck::workspaces::MXV_MISSING, NEEDS_MXV),
    Unprovoked::new(crumbkit_flightdeck::workspaces::MXV_FAILED, NEEDS_MXV),
    Unprovoked::new(
        crumbkit_flightdeck::workspaces::WORKSPACE_NOT_FOUND,
        NEEDS_MXV,
    ),
    Unprovoked::new(
        crumbkit_flightdeck::workspaces::WORKSPACE_NAME,
        NAME_FROM_PAGE,
    ),
    Unprovoked::new(crumbkit_flightdeck::workflows::BOARD_NOT_FOUND, NEEDS_BOARD),
    Unprovoked::new(crumbkit_flightdeck::workflows::BOARD_FAILED, NEEDS_BOARD),
    Unprovoked::new(crumbkit_flightdeck::workflows::GRAPH_NOT_FOUND, NEEDS_BOARD),
    Unprovoked::new(crumbkit_flightdeck::workflows::GRAPH_SLUG, SLUG_FROM_PAGE),
    Unprovoked::new(
        crumbkit_flightdeck::projects::NO_PLUGIN,
        NEEDS_PROJECTS_BOARD,
    ),
    Unprovoked::new(
        crumbkit_flightdeck::projects::PROJECT_NOT_FOUND,
        NEEDS_PROJECTS_BOARD,
    ),
    Unprovoked::new(
        crumbkit_flightdeck::projects::PROJECT_NAME,
        NAME_OF_PROJECT_FROM_PAGE,
    ),
    Unprovoked::new(
        crumbkit_flightdeck::projects::ACTION_REFUSED,
        ACTION_FROM_PAGE,
    ),
    Unprovoked::new(crumbkit_flightdeck::projects::READ_ONLY, ACTION_FROM_PAGE),
    Unprovoked::new(
        crumbkit_flightdeck::projects::NEEDS_CONFIRMATION,
        ACTION_FROM_PAGE,
    ),
    Unprovoked::new(
        crumbkit_flightdeck::projects::CONFIRMATION,
        ACTION_FROM_PAGE,
    ),
    Unprovoked::new(crumbkit_flightdeck::plugin::NO_DATA_HOME, NEEDS_DATA_HOME),
    Unprovoked::new(crumbkit_flightdeck::plugin::INSTALL_FAILED, NEEDS_DATA_HOME),
    Unprovoked::area("flightdeck", "run", NO_RUN),
    Unprovoked::area("flightdeck", "choices", NO_RUN),
];

/// The rules that flightdeck skips for one command, each with its reason.
const ALLOW: &[Allow] = &[
    Allow::new(
        Rule::ListPages,
        "self environment list",
        "crumbkit-starmap's built-in prints every declared variable at once and takes no arguments.",
    ),
    Allow::new(
        Rule::ListPages,
        "workspaces list",
        "It prints the Workspaces page's document, which holds every workspace and counts them all.",
    ),
    Allow::new(
        Rule::ShowIds,
        "workspaces show",
        "It prints the One workspace page's document, which is about one workspace.",
    ),
    Allow::example(
        "self environment list",
        &[],
        "Its table pads the value column to the run's XDG_DATA_HOME, a temporary directory whose name holds the test's process id, so its width changes from run to run; tests/environment.rs reads its rows.",
    ),
    Allow::example(
        "self environment list",
        &["--json"],
        "It prints the run's XDG_DATA_HOME, and on Windows the JSON escapes the path's backslashes, so the check's placeholder does not replace it; tests/environment.rs reads its rows.",
    ),
    Allow::new(
        Rule::ListPages,
        "workflows list",
        "It prints the Workflows rail's document, which holds every workflow graph and counts them all.",
    ),
    Allow::new(
        Rule::ShowIds,
        "workflows show",
        "It prints the Workflows page's document, which is about one graph.",
    ),
    Allow::new(
        Rule::ListPages,
        "projects list",
        "It prints the Projects page's document, which groups every project by realm and counts them all.",
    ),
    Allow::new(
        Rule::ShowIds,
        "projects show",
        "It prints the One project page's document, which is about one project.",
    ),
];

/// The settings of flightdeck's recovery check.
const RECOVERIES: Recoveries<'_> = Recoveries::lists(EXAMPLES, CODES)
    .starts(STARTS)
    .unprovoked(UNPROVOKED_RECOVERIES);

/// The settings of flightdeck's twin check.
const TWINS: Twins<'_> = Twins::lists(EXAMPLES, CODES).unprovoked(UNTWINNED);

/// Everything the checks read, which `conventions!` expands to one test for
/// each check. The grammar check needs no verb besides crumbkit's own,
/// because `open` is a root verb of the tool record, and it accepts the
/// verbs of the `completion` commands `compliance build` and `fetch`, and `plugin call`, which answers
/// Board's call of the plugin.
const SUITE: Suite<'_> = Suite::new(|| (Cli::command(), TOOL))
    .allow(ALLOW)
    .verbs(&["install", "check", "print", "build", "fetch", "call"])
    .path_budgets(PATH_BUDGETS)
    .examples(EXAMPLES)
    .recoveries(RECOVERIES)
    .twins(TWINS);

crumbkit_test::conventions!(SUITE);

/// Runs the built flightdeck with `args` and returns its exit code and the
/// failure document or result document it printed with `--json`.
fn flightdeck_json(args: &[&str]) -> (Option<i32>, serde_json::Value) {
    #[expect(
        clippy::disallowed_methods,
        reason = "the test runs the built binary to read what a removed command line prints"
    )]
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_flightdeck"))
        .args(args)
        .arg("--json")
        .output()
        .unwrap();
    let printed = if output.stdout.is_empty() {
        &output.stderr
    } else {
        &output.stdout
    };
    let document = serde_json::from_slice(printed).unwrap_or_else(|error| {
        panic!(
            "{args:?} printed no JSON ({error}): {}",
            String::from_utf8_lossy(printed)
        )
    });
    (output.status.code(), document)
}

#[test]
fn compliance_is_an_unknown_word_whose_refusal_lists_the_groups_that_remain() {
    let (code, document) = flightdeck_json(&["compliance", "build"]);

    assert_eq!(code, Some(2), "{document:#}");
    assert_eq!(document["code"], "crumbkit::cli::usage", "{document:#}");
    let text = document.to_string();
    assert!(text.contains("workflows"), "{document:#}");
}

#[test]
fn commands_list_names_workflows_list_and_no_compliance_command() {
    let (code, document) = flightdeck_json(&["commands", "list"]);

    assert_eq!(code, Some(0), "{document:#}");
    let text = document.to_string();
    assert!(text.contains("workflows list"), "{document:#}");
    assert!(!text.contains("compliance"), "{document:#}");
}

#[test]
fn schemas_show_refuses_the_compliance_document_as_unknown() {
    let (code, document) = flightdeck_json(&["schemas", "show", "flightdeck/compliance/v1"]);

    assert_ne!(code, Some(0), "{document:#}");
    assert_eq!(document["code"], "crumbkit::schemas::not_found", "{document:#}");
}

#[test]
fn schemas_show_prints_the_workflows_list_document() {
    let (code, document) = flightdeck_json(&["schemas", "show", "flightdeck/workflows-list/v1"]);

    assert_eq!(code, Some(0), "{document:#}");
    assert!(
        document.to_string().contains("flightdeck/workflows-list/v1"),
        "{document:#}"
    );
}
