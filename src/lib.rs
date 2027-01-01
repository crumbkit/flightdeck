//! flightdeck starts a local web page for any tool built on crumbkit. It
//! reads only the JSON documents that the tool prints about itself, and
//! links nothing of the tool.
//!
//! The library holds the whole program, and the `flightdeck` binary calls
//! [`run_from`]. It exports the parser and the tool record for flightdeck's
//! tests, and the [`moment`], [`model`], [`runner`], [`spawn`], [`opener`]
//! and [`server`] modules for its integration tests. Its API makes no
//! stability promise.

#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]

mod cli;
mod environment;
mod lock;
pub mod model;
pub mod moment;
mod open;
pub mod opener;
pub mod runner;
pub mod server;
pub mod spawn;

use std::ffi::OsString;
use std::process::ExitCode;

use clap::CommandFactory as _;

pub use crate::cli::{Cli, TOOL};
use crate::cli::{CommandsCommand, CompletionCommand, Resource, SKILL, SchemasCommand};
pub use crate::open::{ENVIRONMENT_INVALID, OpenError, SERVER_FAILED, TOOL_SEARCH_PATH};

/// Every failure code that flightdeck declares, in one list for each error
/// type.
pub const CODES: &[&[crumbkit::Code<'static>]] = &[
    model::LoadError::CODES,
    OpenError::CODES,
    runner::RunFailure::CODES,
    runner::EndFailure::CODES,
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

#[cfg(all(test, unix))]
#[expect(clippy::unwrap_used, reason = "test helper")]
pub(crate) fn check_shell_words(cases: &[(&str, &[&str])]) {
    use std::process::Command;

    let require_all = std::env::var_os("CRUMBKIT_EVERY_SHELL").is_some();
    for (shell, script) in [
        ("sh", "eval \"printf '%s\\0' $1\""),
        ("bash", "eval \"printf '%s\\0' $1\""),
        ("zsh", "eval \"printf '%s\\0' $1\""),
        ("fish", "eval \"printf '%s\\0' $argv[1]\""),
    ] {
        let probe = Command::new(shell).arg("-c").arg("true").status();
        if !matches!(probe, Ok(status) if status.success()) {
            assert!(!require_all, "{shell} is required by CRUMBKIT_EVERY_SHELL");
            continue;
        }
        for (line, expected) in cases {
            let mut cmd = Command::new(shell);
            cmd.arg("-c").arg(script);
            if shell != "fish" {
                cmd.arg(shell);
            }
            let output = cmd.arg(line).output().unwrap();
            assert!(output.status.success(), "{shell} failed on `{line}`");
            let mut got: Vec<&[u8]> = output.stdout.split(|b| *b == 0).collect();
            if got.last() == Some(&b"".as_slice()) {
                got.pop();
            }
            let got: Vec<&str> = got
                .into_iter()
                .map(|b| std::str::from_utf8(b).unwrap())
                .collect();
            assert_eq!(got, *expected, "{shell} misparsed `{line}`");
        }
    }
}

/// Runs flightdeck on `args`, whose first item is the program's name, with
/// `vars` as its process environment, and returns the process's exit code.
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
    match cli.resource {
        Resource::Open(args) => open::run(&mut run, &args, vars),
        Resource::Commands {
            command: CommandsCommand::List(args),
        } => {
            let result = crumbkit::commands::list(&mut run, &TOOL, &args);
            crumbkit::finish(run, crumbkit::commands::COMMANDS_LIST, result)
        }
        Resource::Skills { command } => crumbkit_skills::run(run, &[SKILL], command),
        Resource::Completion {
            command: CompletionCommand::Print(args),
        } => {
            let result = crumbkit::completion::print(Cli::command, &args);
            crumbkit::finish(run, crumbkit::completion::COMPLETION_PRINT, result)
        }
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
    }
}
