//! A `board` source's fetch: `board -C <board> rules report --path <path>`,
//! whose output is written as the repository's report, or, when Board does
//! not give one, a record of the code beside the report it keeps.

use std::path::Path;

use super::record::{self, BoardFetchRecord};
use super::{
    BOARD_FAILED, Failed, FetchRow, FetchState, OVER_BUDGET, Place, SOURCE_INVALID, Sources,
    last_line, remove, write_file,
};
use crate::compliance::NO_BOARD;
use crate::compliance::config::{RepositoryName, Source};
use crate::spawn::{
    BoardAt, BoardPath, Exit, Program, REPORT_STDOUT_LIMIT, ReportLimits, SpawnError, Stdout,
    run_board_report,
};

#[cfg(unix)]
#[cfg(test)]
mod tests;

/// The prefix of the line in which Board's refusal on standard error names
/// its code, such as `  code:  board::query::timeout`.
const CODE_LINE: &str = "code:";

/// The prefix of a rules report's `$type`, such as `rules/report/v2`.
const REPORT_TYPE: &str = "rules/report/";

/// Runs the board source's report within `limits` and writes it into
/// `place`, with a record beside it that names the machine it ran on. When
/// there is no report, the record says why and the old report is kept;
/// when that record cannot be written, the old report is removed too, so
/// the build reads no report rather than a current one.
pub(super) fn report(
    place: &Place,
    name: &RepositoryName,
    source: &Source,
    sources: &Sources<'_>,
    fetched_at: &str,
    limits: ReportLimits,
) -> Result<FetchRow, Failed> {
    let text = source.path.as_deref().unwrap_or("/");
    let record = |code: Option<String>| {
        let record = BoardFetchRecord {
            schema: record::BOARD_SCHEMA.to_owned(),
            repository: name.to_string(),
            fetched_at: fetched_at.to_owned(),
            path: text.to_owned(),
            code,
            host: sources.host.map(ToOwned::to_owned),
        };
        // serde_json fails only on a map key that is not a string, and the
        // record's keys are all strings.
        let mut bytes = serde_json::to_vec_pretty(&record).unwrap_or_default();
        bytes.push(b'\n');
        bytes
    };
    match fetch(place, source, text, sources, limits) {
        Ok(()) => {
            // A report without its record still reads current, and only
            // loses the name of the machine that read it.
            if write_file(&place.dir, &place.record, &record(None)).is_err() {
                remove(&place.record)?;
            }
            Ok(FetchRow {
                repository: name.to_string(),
                state: FetchState::Reported,
                newest_run: None,
                report_run: None,
                commits_since: None,
                code: None,
                message: None,
            })
        }
        Err(failed) => {
            let bytes = record(Some(failed.code.clone()));
            let written = place
                .create()
                .and_then(|()| write_file(&place.dir, &place.record, &bytes));
            match written {
                Ok(()) => Err(failed),
                Err(unwritten) => match remove(&place.report) {
                    Ok(()) => Err(Failed::owned(
                        failed.code,
                        format!(
                            "{}; the record of it cannot be written ({}), so the old report was removed",
                            failed.message, unwritten.message
                        ),
                    )),
                    Err(kept) => Err(Failed::owned(
                        failed.code,
                        format!(
                            "{}; neither the record of it ({}) nor the removal of the old report ({}) could be written",
                            failed.message, unwritten.message, kept.message
                        ),
                    )),
                },
            }
        }
    }
}

/// Runs the report of the board path `text` and writes it into `place`.
fn fetch(
    place: &Place,
    source: &Source,
    text: &str,
    sources: &Sources<'_>,
    limits: ReportLimits,
) -> Result<(), Failed> {
    // The config's checks refuse both before a fetch starts.
    let directory = source
        .board
        .as_deref()
        .ok_or_else(|| Failed::new(SOURCE_INVALID, "a board source names no board"))?;
    let path = BoardPath::new(text).ok_or_else(|| {
        Failed::new(
            SOURCE_INVALID,
            format!("the board path {text:?} does not start with / or holds a control character"),
        )
    })?;
    // `./` keeps a directory that starts with `-` from reading as a flag
    // when the base is empty.
    let base = if sources.base.as_os_str().is_empty() {
        Path::new(".")
    } else {
        sources.base
    };
    let at = BoardAt::Directory(base.join(directory));
    let bytes = read(sources.board, &at, &path, limits)?;
    place.create()?;
    write_file(&place.dir, &place.report, &bytes)
}

/// Runs the report and returns what Board printed, or the row's failure.
fn read(
    board: Option<&Program>,
    at: &BoardAt,
    path: &BoardPath,
    limits: ReportLimits,
) -> Result<Vec<u8>, Failed> {
    let no_board = |message: String| Failed::new(NO_BOARD, message);
    let program = board.ok_or_else(|| {
        no_board("PATH holds a relative directory, so board cannot be found the same way from every directory".to_owned())
    })?;
    let words = format!("board rules report --path {}", path.as_str());
    let finished = run_board_report(program, at, path, limits).map_err(|error| match error {
        SpawnError::Start(inner) => no_board(format!("{words}: {inner}")),
        SpawnError::Run(inner) => Failed::new(
            BOARD_FAILED,
            format!("flightdeck could not follow {words} to its end: {inner}"),
        ),
    })?;
    match (finished.exit(), finished.stdout()) {
        (Exit::TimedOut, _) => Err(Failed::new(
            BOARD_FAILED,
            format!("{words} did not end within {:?}", limits.time_limit()),
        )),
        (_, Stdout::OverLimit) => Err(Failed::new(
            OVER_BUDGET,
            format!(
                "{words} printed more than the {} MiB that flightdeck reads",
                REPORT_STDOUT_LIMIT / (1024 * 1024)
            ),
        )),
        (Exit::Code(0), Stdout::Whole(bytes)) => {
            let typed = serde_json::from_slice::<serde_json::Value>(bytes).is_ok_and(|value| {
                value
                    .get("$type")
                    .and_then(serde_json::Value::as_str)
                    .is_some_and(|kind| kind.starts_with(REPORT_TYPE))
            });
            if typed {
                Ok(bytes.clone())
            } else {
                Err(Failed::new(
                    BOARD_FAILED,
                    format!("{words} printed no rules report"),
                ))
            }
        }
        (exit, _) => {
            let stderr = finished.stderr();
            let message = format!("{words} ended with {exit:?}: {}", last_line(stderr));
            Err(match board_code(stderr) {
                Some(code) => Failed::owned(code, message),
                None => Failed::new(BOARD_FAILED, message),
            })
        }
    }
}

/// Returns the code that Board's refusal names on standard error, such as
/// `board::query::timeout`, when it names one of letters, digits, `_` and
/// `::`.
///
/// RUST-10: this reads the text form of Board's refusal, whose code line
/// starts with `code:`. It handles every refusal Board prints today and
/// misses one whose text form drops that line. Board prints the report
/// itself only without `--json`, so the code cannot come from a failure
/// document; a Board flag that prints the bare report with JSON failures
/// replaces this.
fn board_code(stderr: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(stderr);
    let code = text
        .lines()
        .rev()
        .find_map(|line| line.trim().strip_prefix(CODE_LINE))?
        .trim();
    let shaped = code.contains("::")
        && code
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b':');
    shaped.then(|| code.to_owned())
}
