//! The one place where flightdeck takes a lock (BASE-50).

use std::sync::{Condvar, LockResult, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// Locks `mutex`, and takes the data of a lock that a panicking thread
/// poisoned.
///
/// flightdeck's locks guard a map of confirmation ids, a list of runs, the
/// queue of each run's lines, the server's session, the server's map of
/// open connections and the runner's last measurement of the help pages,
/// and one lock lets one measurement run at a time. Every change to one of
/// them is one insert, removal, replacement or flag, or a method of the
/// session that keeps it whole, so a panic cannot leave the data
/// half-changed.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-50: src/lock.rs is the one module that takes a lock"
)]
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    recover(mutex.lock())
}

/// Waits on `changed` with `guard`, and takes the data of a lock that a
/// panicking thread poisoned in the meantime.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-50: src/lock.rs is the one module that waits on a lock"
)]
pub(crate) fn wait<'a, T>(changed: &Condvar, guard: MutexGuard<'a, T>) -> MutexGuard<'a, T> {
    recover(changed.wait(guard))
}

/// Waits on `changed` with `guard` for at most `most`, as [`wait`] does.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-50: src/lock.rs is the one module that waits on a lock"
)]
pub(crate) fn wait_for<'a, T>(
    changed: &Condvar,
    guard: MutexGuard<'a, T>,
    most: Duration,
) -> MutexGuard<'a, T> {
    recover(changed.wait_timeout(guard, most)).0
}

/// Takes the data out of `mutex`, which no thread holds any longer, and
/// takes the data of a lock that a panicking thread poisoned.
///
/// `at_most` in src/spawn.rs keeps one result for each item in a lock,
/// and each of its threads replaces one result in one step, so a panic
/// cannot leave a result half-written.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-50: src/lock.rs is the one module that takes the data out of a lock"
)]
pub(crate) fn into_inner<T>(mutex: Mutex<T>) -> T {
    recover(mutex.into_inner())
}

/// Returns the data of a lock, poisoned or not. The comments of [`lock`]
/// and [`into_inner`] say why a panic cannot leave the data of any of
/// flightdeck's locks half-changed.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-50: src/lock.rs is the one module that recovers a poisoned lock"
)]
fn recover<T>(result: LockResult<T>) -> T {
    result.unwrap_or_else(PoisonError::into_inner)
}
