//! The checks of a repository's source that its kind and the config's
//! origin call for: a `board` source names a board and a board path, and a
//! config record's `path` and `board` stay under the directory flightdeck
//! started in.

use std::path::{Component, Path};

use super::{Origin, Source, SourceKind};
use crate::spawn::BoardPath;

#[cfg(test)]
mod tests;

/// Returns what is wrong with `source` in a config from `origin`, or
/// `None` when it can be used.
pub(super) fn problem(source: &Source, origin: Origin) -> Option<String> {
    if source.kind == SourceKind::Board {
        if source.board.as_deref().is_none_or(str::is_empty) {
            return Some("a board source names no board".to_owned());
        }
        if let Some(path) = source.path.as_deref()
            && BoardPath::new(path).is_none()
        {
            return Some(format!(
                "a board source's path is {path:?}, and a board path starts with / and holds no control character"
            ));
        }
    }
    if origin == Origin::Record {
        let (key, value) = match source.kind {
            SourceKind::Path => ("path", source.path.as_deref()),
            SourceKind::Board => ("board", source.board.as_deref()),
            SourceKind::GithubArtifact | SourceKind::Url => return None,
        };
        if let Some(value) = value
            && escapes(value)
        {
            return Some(format!(
                "a config record's {key} is {value:?}, which is absolute or holds .., and a record's {key} names a place under the directory flightdeck started in"
            ));
        }
    }
    None
}

/// Whether `value` is absolute or climbs out with `..`.
fn escapes(value: &str) -> bool {
    Path::new(value)
        .components()
        .any(|part| !matches!(part, Component::Normal(_) | Component::CurDir))
}
