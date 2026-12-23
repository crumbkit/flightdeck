//! The boards that the Journeys page may show: the board flightdeck
//! started on, and each board that Board's own list of known boards,
//! `$XDG_CONFIG_HOME/board/config.json`, names.
//!
//! The file lists folders without names, so a board's name is its folder's
//! last component, such as `harbour`, and the folder under the file's
//! `personal` key is named `personal`. [`list`] reads the file again on
//! every request, so a change to it shows on the next one. The file is
//! small, and [`CONFIG_LIMIT`] bounds what is read.
//!
//! A request names a board only by its name. [`BoardName::find`] compares
//! the name for exact equality against the names it read and, when exactly
//! one matches, gives the folder that the file holds. No part of the
//! request is joined onto a path, so a request cannot make flightdeck read
//! a folder that the file does not name.

use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::spawn::BoardAt;

#[cfg(test)]
mod tests;

/// The schema id of the reply of `GET /api/journeys/boards`.
pub const JOURNEY_BOARDS: &str = "flightdeck/journey-boards/v1";

/// The most bytes of the known boards file that [`list`] reads. A file
/// that lists a hundred boards is under 8 KiB.
pub const CONFIG_LIMIT: u64 = 64 * 1024;

/// The name of the board under the file's `personal` key.
const PERSONAL: &str = "personal";

/// Returns the known boards file: `$XDG_CONFIG_HOME/board/config.json`, or
/// `$HOME/.config/board/config.json` when `XDG_CONFIG_HOME` is unset or
/// relative, as Board reads it, or `None` when neither names an absolute
/// directory.
#[must_use]
pub fn config_of(config_home: Option<&Path>, home: Option<&Path>) -> Option<PathBuf> {
    let base = match (config_home, home) {
        (Some(config), _) if config.is_absolute() => config.to_path_buf(),
        (_, Some(home)) if home.is_absolute() => home.join(".config"),
        _ => return None,
    };
    Some(base.join("board/config.json"))
}

/// The two keys of the known boards file that name boards. Any other key,
/// such as `day_start`, is Board's own and is ignored.
#[derive(Default, Deserialize)]
struct Raw {
    #[serde(default)]
    boards: Vec<PathBuf>,
    #[serde(default)]
    personal: Option<PathBuf>,
}

/// One board the page may show.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Listed {
    /// The board's name: its folder's last component, or `personal`.
    pub name: String,
    /// The board's folder, with the home directory shown as `~`, or null
    /// for the personal board when the file names none.
    pub folder: Option<String>,
    /// Whether this is the board flightdeck started on, which the page
    /// shows when its address names no board.
    pub start: bool,
    /// The folder itself, which the server runs Board in.
    #[serde(skip)]
    at: BoardAt,
}

/// The reply of `GET /api/journeys/boards`: the boards the page may show,
/// the start board first, and whether the known boards file could be read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Boards {
    /// The schema id, [`JOURNEY_BOARDS`].
    pub schema: &'static str,
    /// Each board, the start board first, then the file's personal board
    /// and its other boards in the file's order.
    pub boards: Vec<Listed>,
    /// Why the file could not be read, or null. When it is set, only the
    /// start board is listed.
    pub config: Option<String>,
}

impl Boards {
    /// Returns the reply as JSON.
    #[must_use]
    pub fn to_json(&self) -> Vec<u8> {
        // serde_json fails only on a map key that is not a string.
        serde_json::to_vec(self).unwrap_or_default()
    }
}

/// A board that a request named and the list holds once. Only
/// [`BoardName::find`] makes one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoardName {
    name: String,
    folder: Option<PathBuf>,
    at: BoardAt,
    start: bool,
}

/// Why a request's board name names no board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unnamed {
    /// No board in the list has the name.
    Unknown,
    /// More than one board in the list has the name.
    Ambiguous,
}

impl BoardName {
    /// Returns the board in `boards` whose name is exactly `name`.
    ///
    /// # Errors
    ///
    /// Returns [`Unnamed::Unknown`] when no board has the name, and
    /// [`Unnamed::Ambiguous`] when more than one has it.
    pub fn find(boards: &Boards, name: &str) -> Result<Self, Unnamed> {
        let mut matching = boards.boards.iter().filter(|each| each.name == name);
        let found = matching.next().ok_or(Unnamed::Unknown)?;
        if matching.next().is_some() {
            return Err(Unnamed::Ambiguous);
        }
        Ok(Self {
            name: found.name.clone(),
            folder: match &found.at {
                BoardAt::Directory(folder) => Some(folder.clone()),
                BoardAt::Personal => None,
            },
            at: found.at.clone(),
            start: found.start,
        })
    }

    /// Returns the board's name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.name
    }

    /// Returns where Board finds the board.
    #[must_use]
    pub const fn at(&self) -> &BoardAt {
        &self.at
    }

    /// Returns whether this is the board flightdeck started on.
    #[must_use]
    pub const fn is_start(&self) -> bool {
        self.start
    }

    /// Returns whether the board's folder is missing from this Mac, as
    /// when the drive that holds it is not attached.
    #[must_use]
    pub fn missing(&self) -> bool {
        self.folder
            .as_deref()
            .is_some_and(|folder| !folder.is_dir())
    }
}

/// Returns the boards the page may show, read from the known boards `file`
/// for flightdeck started on the board `start`, with the home directory
/// `home` shown as `~`. A missing file names no other board; an unreadable
/// or malformed one lists the start board alone and says why.
#[must_use]
pub fn list(file: Option<&Path>, start: &BoardAt, home: Option<&Path>) -> Boards {
    let (raw, config) = match file.map(read) {
        Some(Ok(raw)) => (raw, None),
        Some(Err(why)) => (Raw::default(), Some(why)),
        None => (Raw::default(), None),
    };
    let against = |folder: &Path| {
        file.and_then(Path::parent)
            .map_or_else(|| folder.to_path_buf(), |parent| parent.join(folder))
    };
    let personal = raw.personal.as_deref().map(against);
    let mut boards: Vec<Listed> = Vec::new();
    if let Some(folder) = &personal {
        boards.push(listed(PERSONAL.to_owned(), folder, home));
    }
    for folder in raw.boards.iter().map(|folder| against(folder)) {
        let seen = boards
            .iter()
            .any(|each| each.at == BoardAt::Directory(folder.clone()));
        let name = folder.file_name().and_then(|name| name.to_str());
        if let (false, Some(name)) = (seen, name) {
            boards.push(listed(name.to_owned(), &folder, home));
        }
    }
    let at_start = |each: &Listed| match start {
        BoardAt::Personal => each.name == PERSONAL && personal.is_some(),
        BoardAt::Directory(folder) => each.at == BoardAt::Directory(folder.clone()),
    };
    match boards.iter().position(at_start) {
        Some(index) => {
            let mut first = boards.remove(index);
            first.start = true;
            boards.insert(0, first);
        }
        None => boards.insert(0, unlisted(start, home)),
    }
    Boards {
        schema: JOURNEY_BOARDS,
        boards,
        config,
    }
}

/// Returns the listing of the board in `folder` named `name`.
fn listed(name: String, folder: &Path, home: Option<&Path>) -> Listed {
    Listed {
        name,
        folder: Some(shown(folder, home)),
        start: false,
        at: BoardAt::Directory(folder.to_path_buf()),
    }
}

/// Returns the listing of a start board that the file does not name.
fn unlisted(start: &BoardAt, home: Option<&Path>) -> Listed {
    match start {
        BoardAt::Personal => Listed {
            name: PERSONAL.to_owned(),
            folder: None,
            start: true,
            at: BoardAt::Personal,
        },
        BoardAt::Directory(folder) => Listed {
            name: folder.file_name().map_or_else(
                || shown(folder, home),
                |name| name.to_string_lossy().into_owned(),
            ),
            folder: Some(shown(folder, home)),
            start: true,
            at: BoardAt::Directory(folder.clone()),
        },
    }
}

/// Returns `folder` with the home directory `home` shown as `~`.
fn shown(folder: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| folder.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => folder.display().to_string(),
    }
}

/// Returns the two keys of the file, or why it cannot be read. A missing
/// or empty file names no board, as Board reads it.
fn read(file: &Path) -> Result<Raw, String> {
    let mut bytes = Vec::new();
    match fs::File::open(file) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Raw::default()),
        Err(error) => return Err(format!("cannot read {}: {error}", file.display())),
        Ok(opened) => {
            let mut limited = opened.take(CONFIG_LIMIT + 1);
            limited
                .read_to_end(&mut bytes)
                .map_err(|error| format!("cannot read {}: {error}", file.display()))?;
        }
    }
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > CONFIG_LIMIT {
        return Err(format!(
            "{} is larger than {CONFIG_LIMIT} bytes",
            file.display()
        ));
    }
    if bytes.trim_ascii().is_empty() {
        return Ok(Raw::default());
    }
    serde_json::from_slice(&bytes)
        .map_err(|error| format!("{} is not a list of known boards: {error}", file.display()))
}
