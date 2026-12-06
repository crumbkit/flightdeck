//! Starts a crumbkit tool as a child process and captures what it prints.
//!
//! This module and its children are the only places that start a process
//! (PROC-1). Every thread of flightdeck starts here, where the owner of each
//! run joins it, or in a `std::thread::scope` that joins it, as the
//! server's do (SVC-1). The module has ten operations. [`open_browser`]
//! opens the opener page in the default browser, and [`open_checkout`]
//! opens a repository's checkout in the system's file browser; their
//! module states their five items of PROC-2. `stream` runs one command that the runner checked
//! against the tool's model, `mxv` runs the read-only queries of mxv that
//! the workspaces pages read, `gh` runs the queries of GitHub that
//! `compliance fetch` makes, `board` runs the read-only queries of Board
//! that the workflows and projects pages and the plugin's check read,
//! `board::report` runs `board rules report` for a compliance fetch, and
//! `board::write` runs the one Board command that a project page's button
//! names; each module states its own five items of PROC-2. `measure_help` measures a tool's help pages, as its module says.
//! `describe` runs one of the fixed queries that read a tool's
//! description of itself. Each query of `describe` states these five items
//! of PROC-2:
//!
//! - Program: the name or path that the person gave. A name without a `/`
//!   is found on the `PATH` that flightdeck inherited, and the person who
//!   chose the tool is trusted to supply its bytes.
//! - Arguments: the fixed argument vector of the [`Query`], with no shell.
//!   The ids that `schemas show` takes follow `--`, so an id that starts with
//!   `-` stays an id. When the program's file name is `cargo-<word>`, the
//!   vector starts with `<word>`, as `cargo` would pass it.
//! - Environment: the child inherits flightdeck's environment, plus the
//!   variables that [`Program::env`] adds. The loader asks `--version`,
//!   `commands list`, `schemas list` and `schemas show` with
//!   `XDG_STATE_HOME` set to a [`FreshState`], so the tool logs those runs
//!   to a temporary usage log and not to the person's. The figures, the
//!   findings and the runs read the person's usage log, so they keep the
//!   inherited `XDG_STATE_HOME`. When the tool leaves out a named
//!   program's runs, they run with `<TOOL>_PROGRAM` set to [`OWN_PROGRAM`]
//!   by [`Program::marked`], so the tool records them as flightdeck's.
//! - Streams and deadline: standard input is closed. Standard output is kept
//!   up to [`STDOUT_LIMIT`] bytes, and standard error keeps its last
//!   [`STDERR_LIMIT`] bytes. The query has one deadline, which covers the
//!   wait for the child and every read from its pipes.
//! - End: crumbkit-process starts the child in a process group of its own
//!   on Unix, or in a job object on Windows. When the child exits, or when
//!   the deadline passes, it kills the whole group or ends the job, and only
//!   then reaps the child, so the child's process id cannot pass to another
//!   process first. Stopping the group also stops a descendant that the
//!   child left running, such as a background process that holds the
//!   child's standard output open. A query only reads, so a stopped child
//!   leaves no partial work.
//!
//! A descendant that left the child's process group, such as one that called
//! `setsid`, is not stopped (PROC-3). When it holds a pipe open, the reads
//! end [`DRAIN_GRACE`] after the child is reaped, and the query ends with
//! the child's own exit and what it printed by then. On Windows a process
//! outside the job that holds a pipe open holds the query until it closes
//! the pipe.

use std::env;
use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crumbkit::queries;
use crumbkit_process::{Capture, Outcome, OverLimit, RunError, RunOptions, Status};

mod board;
mod browser;
mod cargo;
mod gh;
mod help;
mod mxv;
mod state;
mod stream;

#[cfg(test)]
mod tests;

pub(crate) use self::board::report::run_report as run_board_report;
pub use self::board::report::{REPORT_STDOUT_LIMIT, REPORT_TIME_LIMIT, ReportLimits};
pub(crate) use self::board::run_all as run_board;
pub(crate) use self::board::write::run_write as run_board_write;
pub use self::board::write::{
    BoardWrite, OptionId, WORDS_LIMIT, WRITE_STDOUT_LIMIT, WRITE_TIME_LIMIT, Words,
};
pub use self::board::{
    BOARD_AT_ONCE, BOARD_STDOUT_LIMIT, BOARD_TIME_LIMIT, BoardAt, BoardBudget, BoardLimits,
    BoardPath, BoardQuery, Commit, GRAPHS_UNDER, RecordType,
};
pub use self::browser::{BROWSER_TIME_LIMIT, checkout_path, open_browser, open_checkout};
pub use self::gh::{GH_DOWNLOAD_LIMIT, GH_TIME_LIMIT, RUNS_LISTED};
pub(crate) use self::gh::{GhQuery, branch_name, gh, plain_name, run_gh};
pub(crate) use self::help::measure_help;
pub use self::help::{AT_ONCE, HELP_LIMIT, HELP_TIME_LIMIT, HelpLimits, HelpPage, MEASURE_LIMIT};
pub(crate) use self::mxv::run_all as run_mxv;
pub use self::mxv::{Budget, MXV_AT_ONCE, MXV_STDOUT_LIMIT, MXV_TIME_LIMIT, MxvLimits, MxvQuery};
pub(crate) use self::state::FreshState;
pub use self::stream::{
    DRAIN_GRACE, Escalation, INTERRUPT_GRACE, LINE_LIMIT, Limit, Limits, QUEUE, TERMINATE_GRACE,
    TOTAL_LIMIT,
};
pub(crate) use self::stream::{Ended, Event, Events, Running, Silent, Stop, stream, wait_ended};

/// The time limit of each query.
///
/// RUST-10: one fixed limit covers every tool. It handles a tool that hangs
/// or waits for input it will never get, and it misses a tool whose
/// description is slow to build, such as one that asks a network service
/// for its commands. A configured limit replaces it when such a tool needs
/// one.
pub const TIME_LIMIT: Duration = Duration::from_secs(10);

/// The most bytes of standard output that a query keeps. A tool's whole
/// description is far smaller, so a larger output is not a description.
pub const STDOUT_LIMIT: usize = 16 * 1024 * 1024;

/// The most bytes at the end of standard error that a query keeps.
pub const STDERR_LIMIT: usize = 64 * 1024;

/// The name that flightdeck gives itself in `<TOOL>_PROGRAM`, which a
/// crumbkit tool records in the `program` field of each run's line in its
/// usage log, and which `--exclude-program` names to leave those runs out of
/// a report. It matches crumbkit's pattern of a program's name, so the tool
/// never warns that the name is invalid.
pub(crate) const OWN_PROGRAM: &str = "flightdeck";

/// Runs `run` on each of `items` on at most `at_once` scoped threads, and
/// returns each item's result in the order of `items`. Before each item a
/// thread asks `go_on`, and once it says no, no further item starts; an
/// item that never ran gets `skipped()`.
fn at_most<T: Sync, R: Send>(
    at_once: usize,
    items: &[T],
    skipped: impl Fn() -> R,
    go_on: impl Fn() -> bool + Sync,
    run: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let results = std::sync::Mutex::new(items.iter().map(|_| skipped()).collect::<Vec<R>>());
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..at_once.min(items.len()) {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(item) = items.get(index) else {
                        return;
                    };
                    if !go_on() {
                        return;
                    }
                    let result = run(item);
                    if let Some(slot) = crate::lock::lock(&results).get_mut(index) {
                        *slot = result;
                    }
                }
            });
        }
    });
    results
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A program to start, by name or path, the variables that its runs get
/// beside flightdeck's own environment, and the directory that its runs
/// start in when that is not flightdeck's own.
#[derive(Clone, Debug)]
pub struct Program {
    program: OsString,
    env: Vec<(OsString, OsString)>,
    directory: Option<PathBuf>,
}

impl Program {
    /// Returns the program with this name or path and no added variables.
    #[must_use]
    pub fn new(program: impl Into<OsString>) -> Self {
        Self {
            program: program.into(),
            env: Vec::new(),
            directory: None,
        }
    }

    /// Returns the program given as `program`, for a flightdeck that started
    /// in `launch` with the search path `search`, so that it resolves the
    /// same way in whichever directory a run starts.
    ///
    /// A relative path is made absolute against `launch`, because it would
    /// stop resolving once a child starts in another directory. A name
    /// without a separator stays a name for the `PATH` search, and each
    /// entry of `search` is made absolute against `launch`, because a child's
    /// search reads a relative or empty entry from the child's own directory,
    /// where a chosen directory's `./bin/<tool>` would start instead of the
    /// tool. Without `launch`, because flightdeck's own directory is gone, a
    /// relative path stays as it was given, and the load of the tool then
    /// reports a program that it cannot find.
    ///
    /// Returns `None` for a bare name when a relative entry cannot be made
    /// absolute, because flightdeck's own directory is gone or its name holds
    /// the search path's separator. Leaving that entry out could select
    /// another tool, or leave an empty `PATH` that searches the child's own
    /// directory.
    ///
    /// RUST-10: a tool given by its path keeps the `PATH` it inherited when
    /// an entry cannot be made absolute, because that `PATH` cannot change
    /// which tool starts. It handles the launch of that tool, and it misses
    /// a program that the tool itself starts by a bare name through the
    /// relative entry. A search path format that can hold any directory
    /// would replace it.
    #[must_use]
    pub fn at_launch(
        program: impl Into<OsString>,
        launch: Option<&Path>,
        search: Option<&OsStr>,
    ) -> Option<Self> {
        let program = program.into();
        let path = Path::new(&program);
        let bare = path.components().count() < 2;
        let resolved = match launch {
            Some(launch) if !bare && path.is_relative() => launch.join(path).into_os_string(),
            _ => program,
        };
        let launched = Self::new(resolved);
        let Some(search) = search else {
            return Some(launched);
        };
        match absolute_search(search, launch) {
            Some(search) => Some(launched.env("PATH", search)),
            None if bare => None,
            None => Some(launched),
        }
    }

    /// Returns the program with the variable `name` set to `value` in every
    /// run.
    #[must_use]
    pub fn env(mut self, name: impl Into<OsString>, value: impl Into<OsString>) -> Self {
        self.env.push((name.into(), value.into()));
        self
    }

    /// Returns the program with `<TOOL>_PROGRAM` set to [`OWN_PROGRAM`] in
    /// every run, where `<TOOL>` is the tool's name `tool` as crumbkit
    /// spells the start of an environment variable, so `shelf` gives
    /// `SHELF_PROGRAM` and `my-tool` gives `MY_TOOL_PROGRAM`. The tool then
    /// records each run as flightdeck's.
    #[must_use]
    pub(crate) fn marked(&self, tool: &str) -> Self {
        self.clone().env(
            crumbkit::ToolName::new(tool).variable("PROGRAM"),
            OWN_PROGRAM,
        )
    }

    /// Returns the program with every run starting in `directory`, with
    /// `PWD` naming it, so a tool that reads `PWD` sees the directory as the
    /// page named it rather than flightdeck's own.
    #[must_use]
    pub fn current_dir(self, directory: impl Into<PathBuf>) -> Self {
        let directory = directory.into();
        let mut program = self.env("PWD", directory.clone());
        program.directory = Some(directory);
        program
    }

    /// Returns the name or path that the program was given.
    #[must_use]
    pub fn name(&self) -> &OsStr {
        &self.program
    }

    /// Returns the command that runs the program with `words`, its added
    /// variables and its directory. crumbkit-process sets its standard
    /// streams.
    fn command<S: AsRef<OsStr>>(&self, words: &[S]) -> std::process::Command {
        self.build(words, false)
    }

    /// Returns the command that runs the program with `words` as
    /// [`Program::command`] does, but in a cleared environment that holds
    /// only the program's added variables.
    fn cleared_command<S: AsRef<OsStr>>(&self, words: &[S]) -> std::process::Command {
        self.build(words, true)
    }

    /// Returns the command of the program with `words`, its added variables
    /// and its directory, in a cleared environment when `cleared` is true.
    fn build<S: AsRef<OsStr>>(&self, words: &[S], cleared: bool) -> std::process::Command {
        #[expect(
            clippy::disallowed_methods,
            reason = "spawn owns flightdeck's child processes (PROC-1)"
        )]
        let mut command = std::process::Command::new(&self.program);
        if cleared {
            command.env_clear();
        }
        command
            .args(words)
            .envs(self.env.iter().map(|(name, value)| (name, value)));
        if let Some(directory) = &self.directory {
            command.current_dir(directory);
        }
        command
    }
}

/// Returns the search path `search` with each entry absolute against
/// `launch`, where an empty entry means `launch` itself, or `None` when a
/// relative entry cannot be made absolute: there is no `launch`, or the
/// absolute form holds the search path's separator.
fn absolute_search(search: &OsStr, launch: Option<&Path>) -> Option<OsString> {
    let entries = env::split_paths(search)
        .map(|entry| {
            if entry.is_absolute() {
                return Some(entry);
            }
            let launch = launch?;
            Some(if entry.as_os_str().is_empty() {
                launch.to_path_buf()
            } else {
                launch.join(entry)
            })
        })
        .collect::<Option<Vec<PathBuf>>>()?;
    env::join_paths(entries).ok()
}

/// A query that reads part of a crumbkit tool's description of itself.
#[derive(Clone, Copy, Debug)]
pub enum Query<'a> {
    /// `<tool> --version`, which prints the tool's name and version.
    Version,
    /// `commands list`, with every command, argument, example and column.
    CommandsList,
    /// `schemas list`, with every document and the commands that print it.
    SchemasList,
    /// `schemas show` of these document ids, which crumbkit takes at most
    /// 100 at a time.
    SchemasShow(&'a [String]),
    /// `self figures list`, with the figures of each command's runs, such
    /// as how often it ran and failed, from the tool's usage log.
    FiguresList(OwnRuns),
    /// `self usage`, with the patterns in the tool's usage log where
    /// callers waste effort, each with the code of a retried failure.
    Usage(OwnRuns),
    /// `self runs list`, with each run in the tool's usage log in order
    /// within its session.
    RunsList(OwnRuns),
    /// `self environment list`, which crumbkit-starmap mounts, with each
    /// environment variable that the tool declares and its value.
    EnvironmentList,
}

/// Whether a report of the tool's usage log keeps flightdeck's own runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnRuns {
    /// The report keeps every run, because the tool cannot leave out a
    /// named program's runs, as on a crumbkit before 0.3.2.
    Kept,
    /// The report passes `--exclude-program flightdeck`, so it leaves out
    /// the runs that the tool recorded as flightdeck's.
    Excluded,
}

impl<'a> Query<'a> {
    /// Returns the query's argument vector after the program.
    #[must_use]
    pub(crate) fn words(&self) -> Vec<&'a str> {
        match self {
            Self::Version => vec!["--version"],
            Self::CommandsList => queries::COMMANDS_LIST.words(),
            Self::SchemasList => queries::SCHEMAS_LIST.words(),
            Self::SchemasShow(ids) => queries::SCHEMAS_SHOW.words_with_ids(ids),
            Self::FiguresList(own) => own.after(queries::SELF_FIGURES_LIST.words()),
            Self::Usage(own) => own.after(queries::SELF_USAGE.words()),
            Self::RunsList(own) => own.after(queries::SELF_RUNS_LIST.words()),
            // crumbkit's queries do not name the command, because
            // crumbkit-starmap adds it. It prints every row at once, so it
            // takes no `--all`.
            Self::EnvironmentList => vec![
                "self",
                "environment",
                "list",
                "--json",
                "--full",
                "--no-input",
            ],
        }
    }
}

impl OwnRuns {
    /// Returns `words` followed by `--exclude-program flightdeck` when the
    /// report leaves out flightdeck's own runs.
    fn after(self, mut words: Vec<&str>) -> Vec<&str> {
        if self == Self::Excluded {
            words.extend(["--exclude-program", OWN_PROGRAM]);
        }
        words
    }
}

/// How a query's child process ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    /// The child exited with this code.
    Code(i32),
    /// A signal, by its number, ended the child before it exited.
    Signal(i32),
    /// The time limit passed, and flightdeck stopped the child.
    TimedOut,
    /// flightdeck could not learn how the child ended, because it started
    /// no child or waiting for it failed.
    Unknown,
}

impl Exit {
    /// Returns the exit of a child that ended with `status`.
    fn of(status: Option<Status>) -> Self {
        match status {
            Some(Status::Code(code)) => Self::Code(code),
            Some(Status::Signal(signal)) => Self::Signal(signal),
            // RUST-10: `Status` may gain kinds; such a status has no code
            // that flightdeck shows, as an unknown exit has none.
            Some(_) | None => Self::Unknown,
        }
    }
}

/// The standard output of a query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stdout {
    /// Every byte the child printed.
    Whole(Vec<u8>),
    /// The child printed more than [`STDOUT_LIMIT`] bytes, which the query
    /// read and dropped.
    OverLimit,
}

/// What a query's child process printed and how it ended.
#[derive(Clone, Debug)]
pub struct Finished {
    exit: Exit,
    stdout: Stdout,
    stderr: Vec<u8>,
}

impl Finished {
    /// Returns how the child ended.
    #[must_use]
    pub const fn exit(&self) -> Exit {
        self.exit
    }

    /// Returns the child's standard output.
    #[must_use]
    pub const fn stdout(&self) -> &Stdout {
        &self.stdout
    }

    /// Returns the last [`STDERR_LIMIT`] bytes of the child's standard error.
    #[must_use]
    pub fn stderr(&self) -> &[u8] {
        &self.stderr
    }
}

/// A child process that could not be started or followed.
#[derive(Debug)]
pub enum SpawnError {
    /// The program does not exist or cannot be started.
    Start(io::Error),
    /// Waiting for the child, reaping it or reading what it printed failed
    /// after it started. The child was stopped and reaped.
    Run(io::Error),
}

impl From<RunError> for SpawnError {
    fn from(error: RunError) -> Self {
        match error {
            RunError::Start(error) => Self::Start(error),
            RunError::Run(error) => Self::Run(error),
            // RUST-10: `RunError` may gain kinds after it started the
            // child, which flightdeck reports as a failure to follow it.
            other => Self::Run(io::Error::other(other)),
        }
    }
}

impl std::fmt::Display for SpawnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Start(_) => "cannot start the program",
            Self::Run(_) => "cannot follow the program to its end",
        })
    }
}

impl std::error::Error for SpawnError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Start(error) | Self::Run(error) => Some(error),
        }
    }
}

/// Runs `query` against `program`, waits at most `time_limit` for it, and
/// returns what it printed and how it ended.
///
/// # Errors
///
/// Returns [`SpawnError::Start`] when the program does not exist or cannot
/// be started, and [`SpawnError::Run`] when waiting for it or reading its
/// output fails. The child is stopped and reaped on every path.
pub(crate) fn describe(
    program: &Program,
    query: &Query<'_>,
    time_limit: Duration,
) -> Result<Finished, SpawnError> {
    let settings = RunOptions::new()
        .stdout(Capture::whole(STDOUT_LIMIT).over(OverLimit::Sink))
        .stderr(Capture::tail(STDERR_LIMIT))
        .deadline(Instant::now() + time_limit);
    let words = cargo::words(program.name(), query.words());
    let finished = crumbkit_process::run(program.command(&words), &settings)?;
    let exit = match finished.outcome() {
        Outcome::TimedOut => Exit::TimedOut,
        _ => Exit::of(finished.status()),
    };
    let (stdout, stderr) = finished.into_output();
    Ok(Finished {
        exit,
        stdout: if stdout.over_limit() {
            Stdout::OverLimit
        } else {
            Stdout::Whole(stdout.into_bytes())
        },
        stderr: stderr.into_bytes(),
    })
}
