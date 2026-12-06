//! The subcommand word of a crumbkit tool that cargo runs as a subcommand.
//!
//! cargo runs a program named `cargo-<word>` as `cargo-<word> <word> ...`,
//! so such a tool, such as cargo-crumbkit, has `<word>` as the first word of
//! its command tree and refuses a query without it. [`words`] puts the word
//! before each query that [`super::describe`] runs, and leaves the words of
//! every other program unchanged. [`Program::query_words`] returns the same
//! words, so a failure names the words that flightdeck ran.

use std::env::consts::EXE_SUFFIX;
use std::ffi::OsStr;
use std::path::Path;

use super::{Program, Query};

/// The start of the file name of a cargo subcommand.
const PREFIX: &str = "cargo-";

/// Returns `words` after the subcommand word of `program` when its file
/// name is `cargo-<word>` with a non-empty `<word>`, and `words` unchanged
/// otherwise.
pub(super) fn words<'a>(program: &'a OsStr, words: Vec<&'a str>) -> Vec<&'a str> {
    match subcommand(program) {
        Some(word) => std::iter::once(word).chain(words).collect(),
        None => words,
    }
}

impl Program {
    /// Returns the words that [`super::describe`] passes to the program
    /// for `query`.
    pub(crate) fn query_words<'a>(&'a self, query: &Query<'a>) -> Vec<&'a str> {
        words(self.name(), query.words())
    }
}

/// Returns the `<word>` of a program whose file name, without the
/// platform's executable suffix, is `cargo-<word>` with a non-empty
/// `<word>`.
fn subcommand(program: &OsStr) -> Option<&str> {
    let name = Path::new(program).file_name()?.to_str()?;
    let name = name.strip_suffix(EXE_SUFFIX).unwrap_or(name);
    name.strip_prefix(PREFIX).filter(|word| !word.is_empty())
}
