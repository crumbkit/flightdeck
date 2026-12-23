//! The run folders on this Mac that hold the screenshots Board does not
//! keep. Board keeps a web journey's screenshots of failed steps only, so
//! the pictures of the steps that passed stay in the folder the run wrote,
//! `<root>/<board>/<app>/<journey>/<UTC time>/`, beside its `steps.json`.
//!
//! No record names that folder, so [`find`] looks for it: it reads the
//! `steps.json` of the [`NEWEST`] folders of the journey and picks the one
//! whose `journey` and `started` are the board's steps record's own. A
//! folder that is a link, or that resolves outside the root, is skipped.
//! [`RunFolder::picture`] reads one PNG from the folder, and only a regular
//! file that is no link and resolves inside it. Flightdeck writes nothing
//! here.

use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Deserialize;

use super::run::ShotName;

/// How many of a journey's run folders [`find`] reads, newest first.
pub const NEWEST: usize = 200;

/// The most bytes of a `steps.json` that [`find`] reads. A run keeps each
/// command's output to 64 KiB per stream, so a long journey stays far
/// below it.
const STEPS_LIMIT: u64 = 16 * 1024 * 1024;

/// The most bytes of one screenshot that [`RunFolder::picture`] reads.
const PICTURE_LIMIT: u64 = 32 * 1024 * 1024;

/// Returns the folder that holds journey runs: `$XDG_DATA_HOME/journeys`,
/// or `$HOME/.local/share/journeys` when `XDG_DATA_HOME` is unset or
/// relative, or `None` when neither names an absolute directory.
#[must_use]
pub fn root_of(data_home: Option<&Path>, home: Option<&Path>) -> Option<PathBuf> {
    match (data_home, home) {
        (Some(data), _) if data.is_absolute() => Some(data.join("journeys")),
        (_, Some(home)) if home.is_absolute() => Some(home.join(".local/share/journeys")),
        _ => None,
    }
}

/// One run's folder on this Mac, resolved, with no link in its path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunFolder(PathBuf);

impl RunFolder {
    /// Returns the folder's path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Returns the bytes of the regular files in the folder itself. A link
    /// or a folder inside it adds nothing.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        fs::read_dir(&self.0)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter_map(|entry| fs::symlink_metadata(entry.path()).ok())
            .filter(fs::Metadata::is_file)
            .map(|metadata| metadata.len())
            .sum()
    }

    /// Returns whether the folder holds the picture `name`.
    #[must_use]
    pub fn has(&self, name: &ShotName) -> bool {
        self.inside(name).is_some()
    }

    /// Returns the bytes of the picture `name`, or `None` when the folder
    /// holds no such regular file, when it is a link, or when it resolves
    /// outside the folder.
    #[must_use]
    pub fn picture(&self, name: &ShotName) -> Option<Vec<u8>> {
        let path = self.inside(name)?;
        let mut bytes = Vec::new();
        fs::File::open(path)
            .ok()?
            .take(PICTURE_LIMIT)
            .read_to_end(&mut bytes)
            .ok()?;
        Some(bytes)
    }

    /// Returns the path of the picture `name` when it is a regular file in
    /// the folder itself.
    fn inside(&self, name: &ShotName) -> Option<PathBuf> {
        let path = self.0.join(name.as_str());
        let kind = fs::symlink_metadata(&path).ok()?.file_type();
        if !kind.is_file() {
            return None;
        }
        let resolved = fs::canonicalize(&path).ok()?;
        (resolved.parent() == Some(self.0.as_path())).then_some(resolved)
    }
}

/// The two fields of a run's `steps.json` that name the run.
#[derive(Deserialize)]
struct Named {
    journey: String,
    started: Option<String>,
}

/// Returns the folder under `root` of the run of the journey at
/// `journey_path`, `/journeys/<app>/<name>.md`, that started at `started`,
/// or `None` when this Mac holds none.
#[must_use]
pub fn find(root: &Path, journey_path: &str, started: &str) -> Option<RunFolder> {
    let (app, name) = journey_path
        .strip_prefix("/journeys/")?
        .strip_suffix(".md")?
        .split_once('/')?;
    if name.contains('/') || app.is_empty() || name.is_empty() {
        return None;
    }
    let root = fs::canonicalize(root).ok()?;
    let mut folders: Vec<(SystemTime, PathBuf)> = fs::read_dir(&root)
        .ok()?
        .filter_map(Result::ok)
        .flat_map(|board| {
            fs::read_dir(board.path().join(app).join(name))
                .into_iter()
                .flatten()
                .filter_map(Result::ok)
        })
        .filter_map(|entry| {
            let metadata = fs::symlink_metadata(entry.path()).ok()?;
            metadata.is_dir().then(|| {
                (
                    metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                    entry.path(),
                )
            })
        })
        .collect();
    folders.sort_by(|a, b| b.cmp(a));
    folders.into_iter().take(NEWEST).find_map(|(_, folder)| {
        let resolved = fs::canonicalize(&folder).ok()?;
        if !resolved.starts_with(&root) {
            return None;
        }
        let named = read_named(&resolved.join("steps.json"))?;
        (named.journey == journey_path && named.started.as_deref() == Some(started))
            .then_some(RunFolder(resolved))
    })
}

/// Returns the journey and start time that a `steps.json` names, or `None`
/// when it is no regular file or no run's.
fn read_named(path: &Path) -> Option<Named> {
    if !fs::symlink_metadata(path).ok()?.file_type().is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(STEPS_LIMIT)
        .read_to_end(&mut bytes)
        .ok()?;
    serde_json::from_slice(&bytes).ok()
}
