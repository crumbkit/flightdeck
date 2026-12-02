//! The operation that runs one Board command that a project page's button
//! names, such as `board plans answer` or `board projects edit
//! --remove-task`. Board writes and commits whatever the command changes;
//! flightdeck only starts it and reads the document it prints. It states
//! the five items of PROC-2:
//!
//! - Program: the same Board as the read operation: `FLIGHTDECK_BOARD_PROGRAM`
//!   when it is set, or else `board` found on the `PATH` that flightdeck
//!   inherited.
//! - Arguments: the board's words, `-C <dir>` or `--personal`, then the
//!   fixed words of one [`BoardWrite`], with no shell, then `--json
//!   --no-input`. Every path in a write is a [`BoardPath`], which starts
//!   with `/`, so Board never reads it as a flag. An option id is an
//!   [`OptionId`] of letters, digits, `-` and `_` that starts with a letter
//!   or digit. Free text, the words of
//!   an answer and a change's title, is a [`Words`] and is joined to its
//!   flag with `=`, such as `--words=...`, so text that starts with `-` is
//!   still the flag's value.
//! - Environment: the child inherits flightdeck's environment, plus the
//!   variables that [`Program::env`] adds.
//! - Streams and deadline: standard input is closed. Standard output keeps
//!   [`WRITE_STDOUT_LIMIT`] bytes and standard error its last
//!   [`STDERR_LIMIT`] bytes. One write has [`WRITE_TIME_LIMIT`], which
//!   covers a Touch ID prompt that `changes approve` shows and a merge that
//!   waits on GitHub. The caller's stop cancels it.
//! - End: as for the read operation, crumbkit-process starts the child in
//!   a process group of its own on Unix, or in a job object on Windows, and
//!   stops the group when the child exits, the deadline passes or the stop
//!   cancels it, and only then reaps it. A write that is stopped part way
//!   leaves whatever Board had committed by then; Board commits each
//!   change whole or not at all.

use std::ffi::OsString;
use std::time::{Duration, Instant};

use crumbkit_process::{Cancel, Capture, Outcome, OverLimit, RunOptions};

use super::{BoardAt, BoardPath};
use crate::spawn::{Exit, Finished, Program, STDERR_LIMIT, SpawnError, Stdout};

#[cfg(unix)]
#[cfg(test)]
mod tests;

/// The time within which one write ends.
pub const WRITE_TIME_LIMIT: Duration = Duration::from_secs(120);

/// The most bytes of standard output that a write keeps.
pub const WRITE_STDOUT_LIMIT: usize = 1024 * 1024;

/// The most characters of free text that a write passes.
pub const WORDS_LIMIT: usize = 4000;

/// The id of a question's option, such as `a` or `mac-only`: 1 to 64
/// ASCII letters, digits, `-` and `_`, starting with a letter or digit, so
/// Board never reads it as a flag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionId(String);

impl OptionId {
    /// Returns the id `text`, or `None` when it is not an option id.
    #[must_use]
    pub fn new(text: &str) -> Option<Self> {
        (text
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_alphanumeric())
            && text.len() <= 64
            && text
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_'))
        .then(|| Self(text.to_owned()))
    }
}

/// Free text that a person typed, such as an answer's words: at most
/// [`WORDS_LIMIT`] characters with no NUL, which no argument can hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words(String);

impl Words {
    /// Returns the text, or `None` when it is empty, too long or holds a
    /// NUL.
    #[must_use]
    pub fn new(text: &str) -> Option<Self> {
        (!text.trim().is_empty() && text.chars().count() <= WORDS_LIMIT && !text.contains('\0'))
            .then(|| Self(text.to_owned()))
    }
}

/// One Board command that a project page's button runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoardWrite {
    /// `board plans answer --path <question> --option <id> [--words=<words>]`.
    Answer {
        /// The question's path.
        question: BoardPath,
        /// The chosen option.
        option: OptionId,
        /// The person's words, kept with the answer.
        words: Option<Words>,
    },
    /// `board changes approve --path <change>`, which asks the owner for
    /// Touch ID.
    Approve {
        /// The change's path.
        change: BoardPath,
    },
    /// `board projects edit --path <project> --remove-task <task>`.
    RemoveTask {
        /// The project record's path.
        project: BoardPath,
        /// The task the project lists and no mount reaches.
        task: BoardPath,
    },
    /// `board github merge --change <change>`.
    Merge {
        /// The change's path.
        change: BoardPath,
    },
    /// `board tasks claim --path <task>`.
    Claim {
        /// The task's path.
        task: BoardPath,
    },
    /// `board changes start --mount <mount> --task <task> --title=<title>`.
    StartChange {
        /// The mount of the repository the change edits.
        mount: BoardPath,
        /// The task the change carries out.
        task: BoardPath,
        /// The change's title.
        title: Words,
    },
    /// `board mount add --repository <repository>`.
    Mount {
        /// The repository record's path.
        repository: BoardPath,
    },
    /// `board changes next --path <change>`, which only reads.
    Next {
        /// The change's path.
        change: BoardPath,
    },
}

impl BoardWrite {
    /// Returns the command's words after `board` and the board's words,
    /// without `--json --no-input`, as the page shows them.
    #[must_use]
    pub fn words(&self) -> Vec<String> {
        let path = |path: &BoardPath| path.as_str().to_owned();
        let fixed = |words: &[&str]| {
            words
                .iter()
                .map(|&word| word.to_owned())
                .collect::<Vec<_>>()
        };
        match self {
            Self::Answer {
                question,
                option,
                words,
            } => {
                let mut all = fixed(&["plans", "answer", "--path"]);
                all.extend([path(question), "--option".to_owned(), option.0.clone()]);
                if let Some(Words(words)) = words {
                    all.push(format!("--words={words}"));
                }
                all
            }
            Self::Approve { change } => {
                let mut all = fixed(&["changes", "approve", "--path"]);
                all.push(path(change));
                all
            }
            Self::RemoveTask { project, task } => {
                let mut all = fixed(&["projects", "edit", "--path"]);
                all.extend([path(project), "--remove-task".to_owned(), path(task)]);
                all
            }
            Self::Merge { change } => {
                let mut all = fixed(&["github", "merge", "--change"]);
                all.push(path(change));
                all
            }
            Self::Claim { task } => {
                let mut all = fixed(&["tasks", "claim", "--path"]);
                all.push(path(task));
                all
            }
            Self::StartChange { mount, task, title } => {
                let mut all = fixed(&["changes", "start", "--mount"]);
                all.extend([
                    path(mount),
                    "--task".to_owned(),
                    path(task),
                    format!("--title={}", title.0),
                ]);
                all
            }
            Self::Mount { repository } => {
                let mut all = fixed(&["mount", "add", "--repository"]);
                all.push(path(repository));
                all
            }
            Self::Next { change } => {
                let mut all = fixed(&["changes", "next", "--path"]);
                all.push(path(change));
                all
            }
        }
    }
}

/// Runs `write` with `program` on the board `at`, within
/// [`WRITE_TIME_LIMIT`] or `time`, until `stop` cancels it.
///
/// # Errors
///
/// Returns [`SpawnError::Start`] when Board will not start, and
/// [`SpawnError::Run`] when flightdeck cannot follow it to its end.
pub(crate) fn run_write(
    program: &Program,
    at: &BoardAt,
    write: &BoardWrite,
    time: Duration,
    stop: &Cancel,
) -> Result<Finished, SpawnError> {
    let settings = RunOptions::new()
        .stdout(Capture::whole(WRITE_STDOUT_LIMIT).over(OverLimit::Sink))
        .stderr(Capture::tail(STDERR_LIMIT))
        .deadline(Instant::now() + time)
        .cancel(stop);
    let mut words = at.words();
    words.extend(write.words().into_iter().map(OsString::from));
    words.extend(["--json", "--no-input"].map(OsString::from));
    let finished = crumbkit_process::run(program.command(&words), &settings)?;
    let exit = match finished.outcome() {
        Outcome::TimedOut => Exit::TimedOut,
        _ => Exit::of(finished.status()),
    };
    let (out, err) = finished.into_output();
    Ok(Finished {
        exit,
        stdout: if out.over_limit() {
            Stdout::OverLimit
        } else {
            Stdout::Whole(out.into_bytes())
        },
        stderr: err.into_bytes(),
    })
}
