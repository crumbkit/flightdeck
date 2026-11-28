//! The operations that open the opener page in the person's default
//! browser, and a repository's checkout in the system's file browser, which
//! a project page's Open the checkout button asks for. They state the five
//! items of PROC-2:
//!
//! - Program: `open` on macOS and `xdg-open` on other Unix systems, found on
//!   the `PATH` that flightdeck inherited. The system that provides them is
//!   trusted to supply their bytes.
//! - Arguments: one, with no shell: the page's path, which holds no secret,
//!   because the launch code is inside the file; or the checkout's
//!   directory, which [`open_checkout`] first checks is an absolute
//!   directory that holds `.git` and whose name does not end in `.app`, so
//!   the opener shows a folder and never starts an application.
//! - Environment: the child inherits flightdeck's environment.
//! - Streams and deadline: all three streams are null, and the run has
//!   [`BROWSER_TIME_LIMIT`].
//! - End: [`open_browser`] runs the opener through crumbkit-process in the
//!   scope of the opener alone, waits for it and reads its exit status. When
//!   the time limit passes, it kills the opener alone and reaps it. The
//!   browser that the opener starts is a descendant that flightdeck never
//!   stops, because opening it is the operation's purpose (PROC-3).

use std::ffi::OsStr;
use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

use crumbkit_process::{Outcome, RunOptions, Scope};

use super::{Exit, Program, SpawnError};

#[cfg(unix)]
#[cfg(test)]
mod tests;

/// How long the opener may take to hand the page to the browser.
pub const BROWSER_TIME_LIMIT: Duration = Duration::from_secs(10);

/// The program that opens a file in the default browser on macOS.
#[cfg(target_os = "macos")]
const OPENER: Option<&str> = Some("open");

/// The program that opens a file in the default browser on other Unix
/// systems.
#[cfg(all(unix, not(target_os = "macos")))]
const OPENER: Option<&str> = Some("xdg-open");

/// RUST-10: flightdeck knows no opener outside Unix. It handles macOS and
/// the other Unix systems, and on Windows it fails to start the opener, so
/// `flightdeck open` prints the page's path for the person to open. A
/// Windows opener replaces this; `rundll32` or `cmd /c start` would take
/// the page's path as a `file:` URL, so a path with spaces or `&` survives
/// their own parsing of the command line.
#[cfg(not(unix))]
const OPENER: Option<&str> = None;

/// Opens `page` in the default browser and returns how the opener ended.
///
/// # Errors
///
/// Returns [`SpawnError::Start`] when the system has no opener or the
/// opener cannot start, and [`SpawnError::Wait`] when waiting for it fails.
pub fn open_browser(page: &Path) -> Result<Exit, SpawnError> {
    let Some(opener) = OPENER else {
        return Err(SpawnError::Start(io::Error::from(
            io::ErrorKind::Unsupported,
        )));
    };
    open_with(opener.as_ref(), page, BROWSER_TIME_LIMIT)
}

/// Opens the checkout `directory` in the system's file browser and returns
/// how the opener ended.
///
/// # Errors
///
/// Returns [`SpawnError::Start`] with [`io::ErrorKind::InvalidInput`]
/// before any process starts when `directory` is not absolute, is no
/// directory, holds no `.git` or ends in `.app`, and as [`open_browser`]
/// does otherwise.
pub fn open_checkout(directory: &Path) -> Result<Exit, SpawnError> {
    let application = directory
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("app"));
    if !directory.is_absolute()
        || application
        || !directory.is_dir()
        || !directory.join(".git").exists()
    {
        return Err(SpawnError::Start(io::Error::from(
            io::ErrorKind::InvalidInput,
        )));
    }
    let Some(opener) = OPENER else {
        return Err(SpawnError::Start(io::Error::from(
            io::ErrorKind::Unsupported,
        )));
    };
    open_with(opener.as_ref(), directory, BROWSER_TIME_LIMIT)
}

/// Runs `opener` with `page` as its one argument, waits at most
/// `time_limit` for it, and returns how it ended.
fn open_with(opener: &OsStr, page: &Path, time_limit: Duration) -> Result<Exit, SpawnError> {
    let settings = RunOptions::new()
        .scope(Scope::Child)
        .deadline(Instant::now() + time_limit);
    let finished = crumbkit_process::run(Program::new(opener).command(&[page]), &settings)?;
    Ok(match finished.outcome() {
        Outcome::TimedOut => Exit::TimedOut,
        _ => Exit::of(finished.status()),
    })
}
