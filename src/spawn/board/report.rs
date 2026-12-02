//! The operation that runs `board rules report` on one board, which
//! `compliance fetch` makes for a `board` source. Board declares the command
//! read-only. It states the five items of PROC-2:
//!
//! - Program: the same Board as the read operation: `FLIGHTDECK_BOARD_PROGRAM`
//!   when it is set, or else `board` found on the `PATH` that flightdeck
//!   inherited.
//! - Arguments: `-C <dir>`, the board's directory that the source names,
//!   then `rules report --path <path>`, with no shell and nothing after the
//!   path, so standard output is the `rules/report/v2` document itself and a
//!   refusal goes to standard error with its code. The path is a
//!   [`BoardPath`], which starts with `/`, so Board never reads it as a
//!   flag.
//! - Environment: the child inherits flightdeck's environment, plus the
//!   variables that [`Program::env`] adds.
//! - Streams and deadline: standard input is closed. Standard output keeps
//!   the stdout limit of [`ReportLimits`], [`REPORT_STDOUT_LIMIT`] unless a
//!   test lowers it, and standard error its last [`STDERR_LIMIT`] bytes.
//!   One report has the time limit of [`ReportLimits`],
//!   [`REPORT_TIME_LIMIT`] unless a test lowers it, because a report reads
//!   every record a rule reaches on a large board.
//! - End: as for the read operation, crumbkit-process starts the child in a
//!   process group of its own on Unix, or in a job object on Windows, and
//!   stops the group when the child exits or the deadline passes, and only
//!   then reaps it. A report only reads, so a stopped child leaves no
//!   partial work.

use std::ffi::OsString;
use std::time::{Duration, Instant};

use crumbkit_process::{Capture, Outcome, OverLimit, RunOptions};

use super::{BoardAt, BoardPath};
use crate::spawn::{Exit, Finished, Program, STDERR_LIMIT, SpawnError, Stdout};

#[cfg(unix)]
#[cfg(test)]
mod tests;

/// The time within which one report ends.
pub const REPORT_TIME_LIMIT: Duration = Duration::from_secs(120);

/// The most bytes of standard output that a report keeps, as many as the
/// compliance build reads of a report.
pub const REPORT_STDOUT_LIMIT: usize = 16 * 1024 * 1024;

/// The limits of one report, which the tests shorten.
#[derive(Clone, Copy, Debug)]
pub struct ReportLimits {
    time: Duration,
    stdout: usize,
}

impl ReportLimits {
    /// Returns the limits of [`REPORT_TIME_LIMIT`] and
    /// [`REPORT_STDOUT_LIMIT`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            time: REPORT_TIME_LIMIT,
            stdout: REPORT_STDOUT_LIMIT,
        }
    }

    /// Returns the limits with `time` for the report.
    #[must_use]
    pub const fn time(mut self, time: Duration) -> Self {
        self.time = time;
        self
    }

    /// Returns the time within which the report ends.
    #[must_use]
    pub const fn time_limit(&self) -> Duration {
        self.time
    }

    /// Returns the limits with `stdout` bytes of standard output.
    #[must_use]
    pub const fn stdout(mut self, stdout: usize) -> Self {
        self.stdout = stdout;
        self
    }
}

impl Default for ReportLimits {
    fn default() -> Self {
        Self::new()
    }
}

/// Runs `board rules report --path <path>` with `program` on the board
/// `at`, within `limits`.
///
/// # Errors
///
/// Returns [`SpawnError::Start`] when Board will not start, and
/// [`SpawnError::Run`] when flightdeck cannot follow it to its end.
pub(crate) fn run_report(
    program: &Program,
    at: &BoardAt,
    path: &BoardPath,
    limits: ReportLimits,
) -> Result<Finished, SpawnError> {
    let settings = RunOptions::new()
        .stdout(Capture::whole(limits.stdout).over(OverLimit::Sink))
        .stderr(Capture::tail(STDERR_LIMIT))
        .deadline(Instant::now() + limits.time);
    let mut words = at.words();
    words.extend(
        ["rules", "report", "--path", path.as_str()]
            .into_iter()
            .map(OsString::from),
    );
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
