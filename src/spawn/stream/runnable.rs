//! The check that refuses a program that may not be run, before a
//! streamed run starts it.

use std::ffi::OsStr;

/// Refuses a program given as a path that is not a file that may be run,
/// so a run of it is refused as it starts.
///
/// RUST-10: crumbkit-process starts the child on the thread that follows
/// it, so `stream` cannot learn that the start failed before it returns.
/// The check handles a program given as a path, which is how flightdeck's
/// person names a tool that is not on `PATH`. It misses a name that `PATH`
/// does not find and a file that the system cannot run; those end the run
/// with [`super::SpawnError::Start`] instead. A start notice from
/// crumbkit-process replaces it once the crate has one.
pub(super) fn runnable(program: &OsStr) -> std::io::Result<()> {
    let path = std::path::Path::new(program);
    if path.components().count() < 2 {
        return Ok(());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;

        let metadata = std::fs::metadata(path)?;
        if !metadata.is_file() || metadata.permissions().mode() & 0o111 == 0 {
            return Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
        }
    }
    // Windows has no bit that marks a file to run, and it starts a path
    // without an extension as that path with `.exe`.
    #[cfg(not(unix))]
    if !path.is_file() && (path.extension().is_some() || !path.with_extension("exe").is_file()) {
        return Err(std::io::Error::from(std::io::ErrorKind::NotFound));
    }
    Ok(())
}
