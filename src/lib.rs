//! flightdeck starts a local web page for any tool built on crumbkit. It
//! reads only the JSON documents that the tool prints about itself, and
//! links nothing of the tool.
//!
//! The library holds the whole program, and the `flightdeck` binary calls
//! [`run_from`]. It exports the parser and the tool record for flightdeck's
//! convention tests, and the [`clock`], [`model`], [`runner`], [`spawn`],
//! [`opener`] and [`server`] modules for its other tests. Its API makes no
//! stability promise.

mod cli;
pub mod clock;
pub mod commit;
pub mod compliance;
mod environment;
mod lock;
pub mod model;
mod open;
pub mod opener;
pub mod plugin;
pub mod projects;
pub mod runner;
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
    CommandsCommand, CompletionCommand, ComplianceBuildArgs, ComplianceCommand,
    ComplianceFetchArgs, EnvironmentVerb, PluginCommand, ProjectsCommand, Resource, SKILL,
    SchemasCommand, SelfCommand, WorkflowsCommand, WorkspacesCommand,
};
use crate::environment::Environment;
pub use crate::open::{ENVIRONMENT_INVALID, OpenError, SERVER_FAILED, TOOL_SEARCH_PATH};

/// Every failure code that flightdeck declares, in one list for each error
/// type, which its convention tests pass to crumbkit-test's checks.
pub const CODES: &[&[crumbkit::Code<'static>]] = &[
    compliance::ComplianceError::CODES,
    model::LoadError::CODES,
    OpenError::CODES,
    plugin::InstallError::CODES,
    projects::ProjectsError::CODES,
    runner::RunFailure::CODES,
    runner::EndFailure::CODES,
    workflows::WorkflowsError::CODES,
    workspaces::WorkspacesError::CODES,
];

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
        Resource::Compliance {
            command: ComplianceCommand::Build(args),
        } => {
            // A config file needs no Board, so only a config record reads
            // the environment that finds one.
            let board = match &args.config {
                compliance::ConfigSource::File(_) => Ok(compliance::BoardAccess::none()),
                compliance::ConfigSource::Board(_) => Environment::from_vars(vars.iter().cloned())
                    .map(|environment| board_access(&environment)),
            };
            match board {
                Ok(board) => {
                    let result = compliance_build(&args, board);
                    crumbkit::finish(run, compliance::COMPLIANCE_BUILD, result)
                }
                Err(error) => run.fail(
                    &mut crumbkit::Sink::standard(),
                    &OpenError::Environment(error),
                ),
            }
        }
        Resource::Compliance {
            command: ComplianceCommand::Fetch(args),
        } => compliance_fetch(run, &args, vars),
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
        Resource::SelfCommand {
            command:
                SelfCommand::Environment {
                    verb: EnvironmentVerb::List,
                },
        } => {
            let result =
                crumbkit_starmap::environment(&mut run, <Environment as starmap::Env>::SPEC, vars);
            crumbkit::finish(run, crumbkit_starmap::SELF_ENVIRONMENT_LIST, result)
        }
    }
}

/// Runs `flightdeck compliance build`: builds the document, and with
/// `--out` writes it and the page that draws it, naming both files and the
/// page's size, with any warning about the page, in the text output's
/// note and in the printed document's `site`. Each warning that two reports
/// disagree about a rule prints in the note too, on its own line.
fn compliance_build(
    args: &ComplianceBuildArgs,
    board: compliance::BoardAccess,
) -> Result<crumbkit::Prose<compliance::ComplianceDocument>, compliance::ComplianceError> {
    let request = compliance::BuildRequest {
        config: args.config.clone(),
        board,
        reports: args.reports.clone(),
        built_at: args.built_at.unwrap_or_else(jiff::Timestamp::now),
        build_run: args.build_run.clone(),
        build_url: args.build_url.clone(),
        rules_commit: args.rules_commit.clone().map(commit::Commit::into_string),
        rules_branch: args.rules_branch.clone(),
        host_digest: compliance::host_digest(),
    };
    let mut document = compliance::build(&request)?;
    let mut notes: Vec<String> = document.warning_lines();
    if let Some(out) = &args.out {
        let written = compliance::write_out(out, &document)?;
        document.site = Some(written.files());
        notes.insert(0, written.note());
    }
    let prose = crumbkit::Prose::new(document);
    Ok(if notes.is_empty() {
        prose
    } else {
        prose.note(notes.join("\n"))
    })
}

/// Runs `flightdeck compliance fetch` with the gh found on the `PATH` of
/// `vars`, and prints a line per repository.
fn compliance_fetch(
    mut run: crumbkit::Run,
    args: &ComplianceFetchArgs,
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
    let request = compliance::FetchRequest {
        config: args.config.clone(),
        board: board_access(&environment),
        reports: args.reports.clone(),
        gh: spawn::Program::at_launch("gh", launch.as_deref(), environment.path()),
        fetched_at: jiff::Timestamp::now(),
        host_digest: compliance::host_digest(),
    };
    let result = compliance::fetch(&request);
    crumbkit::finish(run, compliance::fetch::COMPLIANCE_FETCH, result)
}

/// Returns the Board that a compliance build or fetch runs: the one that
/// `FLIGHTDECK_BOARD_PROGRAM` names, or `board` on `PATH`, on the board that
/// `FLIGHTDECK_BOARD` names, or the personal board, as the workflows pages
/// find it.
fn board_access(environment: &Environment) -> compliance::BoardAccess {
    let launch = open::launch_directory();
    let name = environment
        .board_program()
        .unwrap_or_else(|| std::ffi::OsStr::new("board"));
    let at = environment
        .board()
        .map_or(spawn::BoardAt::Personal, |directory| {
            let directory = std::path::PathBuf::from(directory);
            spawn::BoardAt::Directory(match launch.as_deref() {
                Some(launch) if directory.is_relative() => launch.join(directory),
                _ => directory,
            })
        });
    compliance::BoardAccess {
        program: spawn::Program::at_launch(name, launch.as_deref(), environment.path()),
        at,
        launch,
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
        WorkspacesCommand::List => {
            let result = workspaces::list(&mxv, &stop).map(workspaces::WorkspacesList::listing);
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
        WorkflowsCommand::List => {
            let result = workflows::list(&board, &stop).map(workflows::WorkflowsList::listing);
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
        ProjectsCommand::List => {
            let result = projects::list(&board, &stop).map(projects::ProjectsList::listing);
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
