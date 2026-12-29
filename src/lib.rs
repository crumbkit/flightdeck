//! flightdeck starts a local web page for any tool built on crumbkit. It
//! reads only the JSON documents that the tool prints about itself, and
//! links nothing of the tool.
//!
//! The library holds the whole program, and the `flightdeck` binary calls
//! [`run_from`]. It exports the parser and the tool record for flightdeck's
//! convention tests, and the [`moment`], [`model`], [`runner`], [`spawn`],
//! [`opener`] and [`server`] modules for its other tests. Its API makes no
//! stability promise.

#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]

mod cli;
pub mod commit;
mod environment;
pub mod journeys;
mod lock;
pub mod model;
pub mod moment;
mod open;
pub mod opener;
pub mod plugin;
pub mod projects;
pub mod runner;
mod screen;
pub mod server;
pub mod spawn;
pub mod workflow_graph;
pub mod workflows;
pub mod workspaces;

use std::ffi::OsString;
use std::process::ExitCode;

use clap::CommandFactory as _;
use starmap::Env as _;

pub use crate::cli::{Cli, TOOL};
use crate::cli::{
    CommandsCommand, CompletionCommand, EnvironmentVerb, FiguresCommand, PluginCommand,
    ProjectsCommand, Resource, RunsCommand, SKILL, SchemasCommand, SelfCommand, WorkflowsCommand,
    WorkspacesCommand,
};
use crate::environment::Environment;
pub use crate::open::{ENVIRONMENT_INVALID, OpenError, SERVER_FAILED, TOOL_SEARCH_PATH};

/// Every failure code that flightdeck declares, in one list for each error
/// type, which its convention tests pass to crumbkit-test's checks.
pub const CODES: &[&[crumbkit::Code<'static>]] = &[
    model::LoadError::CODES,
    OpenError::CODES,
    journeys::JourneysError::CODES,
    plugin::InstallError::CODES,
    projects::ProjectsError::CODES,
    runner::RunFailure::CODES,
    runner::EndFailure::CODES,
    workflows::WorkflowsError::CODES,
    workspaces::WorkspacesError::CODES,
];

/// Returns `text` as one word with crumbkit's rule, so sh, bash, zsh and
/// fish each read it back as `text`, or `None` when `text` cannot be one
/// word of a printed command: when it holds a character that
/// `crumbkit::escaped` escapes, which a terminal does not show as itself,
/// or a backtick. Every command that flightdeck prints quotes its words
/// through this rule, and the page's `shellWord` follows it.
pub(crate) fn word(text: &str) -> Option<String> {
    let shown = crumbkit::escaped(text);
    (shown == text && !text.contains('`')).then(|| crumbkit::help::quote(text))
}

/// Returns `words` as one command line, each word through [`word`], or
/// `None` when a word cannot be one word.
pub(crate) fn command_line<'a>(words: impl IntoIterator<Item = &'a str>) -> Option<String> {
    words
        .into_iter()
        .map(word)
        .collect::<Option<Vec<_>>>()
        .map(|words| words.join(" "))
}

/// Runs flightdeck on `args`, whose first item is the program's name, with
/// `vars` as its process environment, and returns the process's exit code.
/// `main` reads the environment once (BASE-6), and flightdeck reads the
/// variables that starmap.toml declares from `vars`.
///
/// `crumbkit::parse_from` prints help, the version or a refused command
/// line and returns its exit code. `crumbkit::finish` prints the result or
/// the failure in the format that the output flags choose.
#[must_use = "the exit code reports how the command ended, so return it from main"]
pub fn run_from<I, T>(args: I, vars: &[(OsString, OsString)]) -> ExitCode
where
    I: IntoIterator<Item = T>,
    T: Into<OsString>,
{
    let (cli, mut run) = match crumbkit::parse_from::<Cli>(&TOOL, args) {
        Ok(parsed) => parsed,
        Err(stop) => return stop.exit_code(),
    };
    // Each command reads the command tree through `&mut run`, so it runs
    // before `finish` takes `run`.
    match cli.resource {
        Resource::Open(args) => open::run(&mut run, &args, vars),
        Resource::Workspaces { command } => workspaces_command(run, &command, vars),
        Resource::Workflows { command } => workflows_command(run, &command, vars),
        Resource::Projects { command } => projects_command(run, &command, vars),
        Resource::Plugin { command } => plugin_command(run, &command, vars),
        Resource::Commands {
            command: CommandsCommand::List(args),
        } => {
            let result = crumbkit::commands::list(&mut run, &TOOL, &args);
            crumbkit::finish(run, crumbkit::commands::COMMANDS_LIST, result)
        }
        Resource::Skills { command } => crumbkit_skills::run(run, &[SKILL], command),
        Resource::Completion { command } => match command {
            CompletionCommand::Install(args) => {
                let result = crumbkit::completion::install(Cli::command, &args);
                crumbkit::finish(run, crumbkit::completion::COMPLETION_INSTALL, result)
            }
            CompletionCommand::Check(args) => {
                let result = crumbkit::completion::check(Cli::command, &args);
                crumbkit::finish(run, crumbkit::completion::COMPLETION_CHECK, result)
            }
            CompletionCommand::Print(args) => {
                let result = crumbkit::completion::print(Cli::command, &args);
                crumbkit::finish(run, crumbkit::completion::COMPLETION_PRINT, result)
            }
        },
        Resource::Schemas { command } => match command {
            SchemasCommand::List(args) => {
                let result = crumbkit::schemas::list(&mut run, &TOOL, &args);
                crumbkit::finish(run, crumbkit::schemas::SCHEMAS_LIST, result)
            }
            SchemasCommand::Show(args) => {
                let result = crumbkit::schemas::show(&mut run, &TOOL, &args);
                crumbkit::finish(run, crumbkit::schemas::SCHEMAS_SHOW, result)
            }
        },
        Resource::SelfCommand { command } => self_command(run, command, vars),
    }
}

/// Runs a `flightdeck self` command: `self environment list`, which lists
/// the variables in `vars` that flightdeck and crumbkit read, or `self
/// usage`, `self figures list`, `self runs list` or `self runs export`,
/// which read flightdeck's usage log back through crumbkit-usage.
fn self_command(
    mut run: crumbkit::Run,
    command: SelfCommand,
    vars: &[(OsString, OsString)],
) -> ExitCode {
    match command {
        SelfCommand::Environment {
            verb: EnvironmentVerb::List,
        } => {
            let result =
                crumbkit_starmap::environment(&mut run, <Environment as starmap::Env>::SPEC, vars);
            crumbkit::finish(run, crumbkit_starmap::SELF_ENVIRONMENT_LIST, result)
        }
        SelfCommand::Usage(args) => {
            let result = Ok::<_, crumbkit::Error>(crumbkit_usage::findings(&mut run, &TOOL, &args));
            crumbkit::finish(run, crumbkit_usage::SELF_USAGE, result)
        }
        SelfCommand::Figures {
            command: FiguresCommand::List(args),
        } => {
            let result = Ok::<_, crumbkit::Error>(crumbkit_usage::figures(&mut run, &TOOL, &args));
            crumbkit::finish(run, crumbkit_usage::SELF_FIGURES_LIST, result)
        }
        SelfCommand::Runs {
            command: RunsCommand::List(args),
        } => {
            let result = Ok::<_, crumbkit::Error>(crumbkit_usage::runs(&mut run, &TOOL, &args));
            crumbkit::finish(run, crumbkit_usage::SELF_RUNS_LIST, result)
        }
        SelfCommand::Runs {
            command: RunsCommand::Export(args),
        } => crumbkit_usage::export(run, &args),
    }
}

/// Runs `flightdeck workspaces list` or `show` against the mxv that
/// `FLIGHTDECK_MXV` names, or `mxv` on `PATH`, and prints its document.
fn workspaces_command(
    mut run: crumbkit::Run,
    command: &WorkspacesCommand,
    vars: &[(OsString, OsString)],
) -> ExitCode {
    let environment = match Environment::from_vars(vars.iter().cloned()) {
        Ok(environment) => environment,
        Err(error) => {
            return run.fail(
                &mut crumbkit::Sink::standard(),
                &OpenError::Environment(error),
            );
        }
    };
    let launch = open::launch_directory();
    let mxv = workspaces::Mxv::at_launch(environment.mxv(), launch.as_deref(), environment.path());
    let stop = crumbkit_process::Cancel::new();
    match command {
        WorkspacesCommand::List(args) => {
            let json = run.is_json();
            let result = workspaces::list(&mxv, &stop).map(|list| list.listing(&args.page, json));
            crumbkit::finish(run, workspaces::WORKSPACES_LIST, result)
        }
        WorkspacesCommand::Show(args) => {
            let result = workspaces::show(&mxv, &args.name, &stop).map(crumbkit::Prose::new);
            crumbkit::finish(run, workspaces::WORKSPACES_SHOW, result)
        }
    }
}

/// Runs `flightdeck workflows list` or `show` against the Board that
/// `FLIGHTDECK_BOARD_PROGRAM` names, or `board` on `PATH`, on the board
/// that `FLIGHTDECK_BOARD` names, or the personal board, and prints its
/// document.
fn workflows_command(
    mut run: crumbkit::Run,
    command: &WorkflowsCommand,
    vars: &[(OsString, OsString)],
) -> ExitCode {
    let environment = match Environment::from_vars(vars.iter().cloned()) {
        Ok(environment) => environment,
        Err(error) => {
            return run.fail(
                &mut crumbkit::Sink::standard(),
                &OpenError::Environment(error),
            );
        }
    };
    let launch = open::launch_directory();
    let board = workflows::Board::at_launch(
        environment.board_program(),
        environment.board(),
        launch.as_deref(),
        environment.path(),
    );
    let stop = crumbkit_process::Cancel::new();
    match command {
        WorkflowsCommand::List(args) => {
            let json = run.is_json();
            let result = workflows::list(&board, &stop).map(|list| list.listing(&args.page, json));
            crumbkit::finish(run, workflows::WORKFLOWS_LIST, result)
        }
        WorkflowsCommand::Show(args) => {
            let result = workflows::show(&board, &args.slug, &stop).map(crumbkit::Prose::new);
            crumbkit::finish(run, workflows::WORKFLOWS_SHOW, result)
        }
    }
}

/// Runs `flightdeck projects list` or `show` against the Board that
/// `FLIGHTDECK_BOARD_PROGRAM` names, or `board` on `PATH`, on the board
/// that `FLIGHTDECK_BOARD` names, or the personal board, and prints its
/// document.
fn projects_command(
    mut run: crumbkit::Run,
    command: &ProjectsCommand,
    vars: &[(OsString, OsString)],
) -> ExitCode {
    let environment = match Environment::from_vars(vars.iter().cloned()) {
        Ok(environment) => environment,
        Err(error) => {
            return run.fail(
                &mut crumbkit::Sink::standard(),
                &OpenError::Environment(error),
            );
        }
    };
    let launch = open::launch_directory();
    let board = workflows::Board::at_launch(
        environment.board_program(),
        environment.board(),
        launch.as_deref(),
        environment.path(),
    );
    let stop = crumbkit_process::Cancel::new();
    match command {
        ProjectsCommand::List(args) => {
            let json = run.is_json();
            let result = projects::list(&board, &stop).map(|list| list.listing(&args.page, json));
            crumbkit::finish(run, projects::PROJECTS_LIST, result)
        }
        ProjectsCommand::Show(args) => {
            let mount = args
                .mount
                .clone()
                .unwrap_or_else(projects::BoardMount::root);
            let result =
                projects::show(&board, &mount, &args.name, &stop).map(crumbkit::Prose::new);
            crumbkit::finish(run, projects::PROJECTS_SHOW, result)
        }
    }
}

/// Runs `flightdeck plugin install`, which writes the plugin where Board
/// finds it, or `flightdeck plugin call`, which answers Board's one
/// request on standard input with one document on standard output.
fn plugin_command(
    mut run: crumbkit::Run,
    command: &PluginCommand,
    vars: &[(OsString, OsString)],
) -> ExitCode {
    let environment = match Environment::from_vars(vars.iter().cloned()) {
        Ok(environment) => environment,
        Err(error) => {
            return run.fail(
                &mut crumbkit::Sink::standard(),
                &OpenError::Environment(error),
            );
        }
    };
    match command {
        PluginCommand::Install => {
            let result = plugin::plugins_directory(
                environment.data_home().map(std::path::Path::new),
                environment.home().map(std::path::Path::new),
            )
            .and_then(|plugins| plugin::install(&plugins))
            .map(crumbkit::Prose::new);
            crumbkit::finish(run, plugin::PLUGIN_INSTALL, result)
        }
        PluginCommand::Call => {
            #[expect(
                clippy::disallowed_methods,
                reason = "a plugin call reads the one board/call/v1 request that Board writes on standard input, which is no question for a person"
            )]
            let input = std::io::stdin().lock();
            let answer = plugin::call(input, environment.board_bin());
            #[expect(
                clippy::disallowed_methods,
                reason = "a plugin call answers Board with one board/call-result/v1 or board/error/v1, which is no crumbkit document"
            )]
            let mut out = std::io::stdout().lock();
            let written = std::io::Write::write_all(&mut out, &answer.document)
                .and_then(|()| std::io::Write::flush(&mut out));
            let bytes = u64::try_from(answer.document.len()).ok();
            crumbkit::events::ended(u8::from(answer.failed || written.is_err()), bytes)
        }
    }
}
