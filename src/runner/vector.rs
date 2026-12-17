//! Builds the argument vector of a run from a request, after checking each
//! part of the request against the tool's model.

use std::fs;
use std::path::{Path, PathBuf};

use super::failure::{DirectoryProblem, Reason, RunFailure, Takes};
use super::request::{RunRequest, Value};
use crate::model::{Argument, Arity, Command, CrumbkitFlag, Form, Kind, Tool, has_control};

#[cfg(test)]
mod tests;

/// The flags that flightdeck adds to a run, after the command's own
/// options, in this order: `--json` for a JSON document, on every run;
/// `--full` for every field of every row, when the command offers it; and
/// `--no-input` for no question, when the command takes it. crumbkit
/// revisions before crumbkit/crumbkit#270, earlier than 0.1.0, refuse `--full` with
/// `<tool>::cli::usage` on a command whose JSON already holds every field,
/// and every crumbkit refuses it on a command that prints no result, which
/// `commands list` marks since crumbkit/crumbkit#291. A tool that cannot
/// ask a question need not declare `--no-input`.
const RUNNER_FLAGS: [CrumbkitFlag; 3] = [
    CrumbkitFlag::Json,
    CrumbkitFlag::Full,
    CrumbkitFlag::NoInput,
];

/// The checked vector of one request, from which a run's argument vector
/// and its display line are made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Vector {
    path: Vec<String>,
    options: Vec<String>,
    positionals: Vec<String>,
    line: Line,
    directory: Option<PathBuf>,
    full: bool,
    no_input: bool,
    dry_run: bool,
    yes: bool,
}

/// What a run adds to a vector before its `--`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Extra {
    /// Nothing.
    None,
    /// `--dry-run`, for a preview.
    DryRun,
    /// `--yes`, for a confirmation, when the command takes it.
    Yes,
}

/// The argument vector of one run after the program, which only a
/// [`Vector`] makes, so the spawn module runs only checked commands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Argv {
    words: Vec<String>,
}

impl Argv {
    /// Returns the words of the vector.
    pub(crate) fn words(&self) -> &[String] {
        &self.words
    }
}

impl Vector {
    /// Returns the argument vector: the path, each option as one word, the
    /// flags of [`RUNNER_FLAGS`] that the command takes, `extra`, then `--`
    /// and the positional values.
    pub(super) fn argv(&self, extra: Extra) -> Argv {
        let mut words = self.path.clone();
        words.extend(self.options.iter().cloned());
        let added = RUNNER_FLAGS.into_iter().filter(|flag| match flag {
            CrumbkitFlag::Full => self.full,
            CrumbkitFlag::NoInput => self.no_input,
            _ => true,
        });
        words.extend(added.map(|flag| flag.name().to_owned()));
        match extra {
            Extra::DryRun => words.push(CrumbkitFlag::DryRun.name().to_owned()),
            Extra::Yes if self.yes => words.push(CrumbkitFlag::Yes.name().to_owned()),
            Extra::None | Extra::Yes => {}
        }
        words.push("--".to_owned());
        words.extend(self.positionals.iter().cloned());
        Argv { words }
    }

    /// Returns the command line as a person would type it, each word quoted
    /// with crumbkit's rule and without the flags that flightdeck adds,
    /// such as `shelf books remove 2`. With [`Extra::DryRun`] it holds
    /// `--dry-run` before the positional values, as the dry run ran. With
    /// [`Extra::Yes`] it holds `--yes` there when the command takes it, as
    /// the confirmation ran, before any `--`. It is `None` when a word
    /// cannot be one word of a printed command, as `crate::word` decides,
    /// such as a value that holds a backtick.
    pub(super) fn line(&self, extra: Extra) -> Option<String> {
        if !self.line.whole {
            return None;
        }
        let flag = match extra {
            Extra::DryRun => format!(" {}", CrumbkitFlag::DryRun.name()),
            Extra::Yes if self.yes => format!(" {}", CrumbkitFlag::Yes.name()),
            Extra::None | Extra::Yes => String::new(),
        };
        Some(format!("{}{flag}{}", self.line.head, self.line.tail))
    }

    /// Returns the directory to run in, or `None` for the directory that
    /// flightdeck started in.
    pub(super) fn directory(&self) -> Option<&Path> {
        self.directory.as_deref()
    }

    /// Returns true when the command takes `--dry-run`.
    pub(super) const fn takes_dry_run(&self) -> bool {
        self.dry_run
    }
}

/// Returns the command that `request` names and the vector of its values.
///
/// # Errors
///
/// Returns [`RunFailure::Directory`] when the request's directory cannot be
/// used, and [`RunFailure::Refused`] when the tool lists no runnable command
/// at the path, when the command takes no argument of a name, when a name is
/// one of crumbkit's own flags other than `--limit` and `--all`, when a
/// value is of the wrong kind, is not one of the argument's possible values
/// or holds a control character, and when a positional value follows a
/// positional argument without one. The tool's model refused control
/// characters in command words and argument names when it loaded.
pub(super) fn build<'tool>(
    tool: &'tool Tool,
    request: &RunRequest,
) -> Result<(&'tool Command, Vector), RunFailure> {
    let path = request.path();
    let words: Vec<&str> = path.iter().map(String::as_str).collect();
    let command = tool
        .command(&words)
        .ok_or_else(|| RunFailure::refused(path, None, Reason::UnknownCommand))?;
    let directory = request
        .working_directory()
        .map(checked_directory)
        .transpose()
        .map_err(|problem| RunFailure::Directory { problem })?;
    let refuse = |argument: &str, reason| RunFailure::refused(path, Some(argument), reason);

    for name in request.values().keys() {
        let argument = command
            .arguments()
            .iter()
            .find(|argument| argument.name() == name)
            .ok_or_else(|| refuse(name, Reason::UnknownArgument))?;
        if argument
            .crumbkit_flag()
            .is_some_and(|flag| !matches!(flag, CrumbkitFlag::Limit | CrumbkitFlag::All))
        {
            return Err(refuse(name, Reason::Reserved));
        }
    }

    let mut line = Line::new(tool.name(), path);
    let mut options = Vec::new();
    let mut positionals = Vec::new();
    // True when a positional argument that has values takes them after `--`.
    let mut separated = false;
    // The first positional argument without a value. A value of a later
    // positional argument would reach the tool as this one's.
    let mut empty: Option<&str> = None;
    for argument in command.arguments() {
        let given = match request.values().get(argument.name()) {
            Some(value) => {
                given(argument, value).map_err(|reason| refuse(argument.name(), reason))?
            }
            None => Given {
                flag: false,
                values: Vec::new(),
            },
        };
        if argument.kind() == Kind::Positional && !given.flag {
            match (empty, given.values.is_empty()) {
                (None, true) => empty = Some(argument.name()),
                (Some(earlier), false) => {
                    let earlier = earlier.to_owned();
                    return Err(refuse(argument.name(), Reason::Skipped { earlier }));
                }
                (None | Some(_), _) => {}
            }
        }
        if given.values.is_empty() && !given.flag {
            continue;
        }
        // A list value names its item at fault, so the page can mark it.
        let listed = matches!(argument.arity(), Arity::Many { .. });
        for (index, value) in given.values.iter().enumerate() {
            let index = listed.then_some(index);
            if has_control(value) {
                return Err(refuse(argument.name(), Reason::Control { index }));
            }
            let possible = argument.possible_values();
            if !possible.is_empty() && !possible.contains(value) {
                return Err(refuse(argument.name(), Reason::NotPossible { index }));
            }
        }
        match (argument.kind(), given.flag) {
            (Kind::Named, true) => {
                options.push(argument.name().to_owned());
                line.flag(argument.name());
            }
            (Kind::Named, false) => {
                for value in given.values {
                    options.push(format!("{}={value}", argument.name()));
                    line.option(argument.name(), &value);
                }
            }
            // crumbkit gives every positional argument a value name, so a
            // positional flag is no argument that a command line can set.
            (Kind::Positional, true) => {
                return Err(refuse(argument.name(), Reason::UnknownArgument));
            }
            (Kind::Positional, false) => {
                separated |= argument.after_double_dash();
                positionals.extend(given.values);
            }
        }
    }
    line.positionals(&positionals, separated);

    let takes = |flag: CrumbkitFlag| command.crumbkit_flags().any(|(own, _)| own == flag);
    // crumbkit lists a global `--full` on every command below the one that
    // declares it, also on a command that refuses it, so the row decides.
    // A headed or bytes result already holds every field, so it goes
    // without `--full`. A document keeps `--full` even when it is prose,
    // has no envelope or holds `Row::WHOLE` rows. Every released crumbkit
    // accepts `--full` on those with a note, and crumbkit revisions before
    // crumbkit/crumbkit#270, earlier than 0.1.0, refuse it. A command that
    // `commands list` marks with `prints_no_result` refuses `--full`, as it
    // refuses `--fields` and `--long`, which `build` never passes.
    let offers_full = match command.result().form() {
        Some(Form::Document | Form::Stream) => true,
        Some(Form::Headed | Form::Bytes) => false,
        // A command without a document offers `--full`, unless it prints
        // no result.
        //
        // RUST-10: on a tool whose crumbkit cannot mark a command that
        // prints no result, which is every crumbkit up to 0.1.1, a command
        // without a form goes without `--full`. It handles a command
        // declared with `prints_no_result`, which refuses `--full`, and it
        // misses a command with no document whose handler prints enveloped
        // rows that are not whole: without `--full` that run shows only the
        // rows' columns. A partial result is better than a refused run. The
        // rule goes when flightdeck stops reading tools on a crumbkit
        // release without `prints_no_result`.
        None => tool.marks_no_result() && !command.prints_no_result(),
    };
    let vector = Vector {
        path: request.path().to_vec(),
        options,
        positionals,
        line,
        directory,
        full: takes(CrumbkitFlag::Full) && offers_full,
        no_input: takes(CrumbkitFlag::NoInput),
        dry_run: takes(CrumbkitFlag::DryRun),
        yes: takes(CrumbkitFlag::Yes),
    };
    Ok((command, vector))
}

/// Returns `directory` as a path when it is absolute, holds no control
/// character and names a directory that flightdeck can enter. Reading `.`
/// inside it needs the permission to enter it, which reading the directory's
/// own metadata does not. The path is not resolved, and a confirmation
/// compares it by its components, so a symlink in it is bound by its name
/// and not by its target.
fn checked_directory(directory: &str) -> Result<PathBuf, DirectoryProblem> {
    if has_control(directory) {
        return Err(DirectoryProblem::Control);
    }
    let path = Path::new(directory);
    if !path.is_absolute() {
        return Err(DirectoryProblem::NotAbsolute);
    }
    if !fs::metadata(path.join(".")).is_ok_and(|metadata| metadata.is_dir()) {
        return Err(DirectoryProblem::NotADirectory);
    }
    Ok(path.to_path_buf())
}

/// What the page gave for one argument: a flag that is set, or values.
struct Given {
    flag: bool,
    values: Vec<String>,
}

/// Returns what `value` gives for `argument`, or why it is of the wrong
/// kind. A false flag and an empty list give nothing.
fn given(argument: &Argument, value: &Value) -> Result<Given, Reason> {
    let none = || Given {
        flag: false,
        values: Vec::new(),
    };
    let takes = match argument.arity() {
        Arity::Flag | Arity::Count => Takes::Flag,
        Arity::One { .. } => Takes::One,
        Arity::Many { .. } => Takes::Many,
    };
    if argument.arity().value_names().len() > 1 {
        return Err(Reason::Grouped);
    }
    match (takes, value) {
        // RUST-10: a counted flag, such as `-vv`, is set once. It handles the
        // page's checkbox, and it misses a count above one. A number value
        // replaces this when a tool has a counted flag that the page shows.
        (Takes::Flag, Value::Flag(true)) => Ok(Given {
            flag: true,
            values: Vec::new(),
        }),
        (Takes::Flag, Value::Flag(false)) => Ok(none()),
        (Takes::One, Value::One(one)) => Ok(Given {
            flag: false,
            values: vec![one.clone()],
        }),
        (Takes::Many, Value::Many(many)) => Ok(Given {
            flag: false,
            values: many.clone(),
        }),
        _ => Err(Reason::Arity { takes }),
    }
}

/// The display line of a vector: the head, with the tool's name, the path
/// and the options, and the tail, with the positional values. A flag of a
/// run goes between the two. `whole` is false once a word could not be
/// one word, and the vector then has no line.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Line {
    head: String,
    tail: String,
    whole: bool,
}

impl Line {
    /// Starts the line with the tool's name and the command's path.
    fn new(tool: &str, path: &[String]) -> Self {
        let mut line = Self {
            head: String::new(),
            tail: String::new(),
            whole: true,
        };
        line.head = line.quoted(tool);
        for word in path {
            line.head.push(' ');
            let quoted = line.quoted(word);
            line.head.push_str(&quoted);
        }
        line
    }

    /// Adds a flag, such as `--all`.
    fn flag(&mut self, name: &str) {
        let quoted = self.quoted(name);
        self.head.push(' ');
        self.head.push_str(&quoted);
    }

    /// Adds an option as one word, such as `--limit=10` or
    /// `--from='my ids.txt'`.
    fn option(&mut self, name: &str, value: &str) {
        let word = format!("{}={}", self.quoted(name), self.quoted(value));
        self.head.push(' ');
        self.head.push_str(&word);
    }

    /// Adds the positional values, after `--` when one of them starts with
    /// `-` or `separated` says an argument that takes its values after `--`
    /// has some.
    fn positionals(&mut self, values: &[String], separated: bool) {
        if separated || values.iter().any(|value| value.starts_with('-')) {
            self.tail.push_str(" --");
        }
        for value in values {
            let quoted = self.quoted(value);
            self.tail.push(' ');
            self.tail.push_str(&quoted);
        }
    }

    /// Returns `word` through `crate::word`, as the page quotes it, so sh,
    /// bash, zsh and fish each read it back as one argument. A word that
    /// cannot be one word, such as a value that holds a backtick, leaves
    /// the line not whole. The model refuses a tool whose name, command
    /// words or argument names hold a control or format character, and
    /// `build` refuses every such value.
    fn quoted(&mut self, word: &str) -> String {
        crate::word(word).unwrap_or_else(|| {
            self.whole = false;
            String::new()
        })
    }
}
