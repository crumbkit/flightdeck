//! A `board` source's fetch: `board -C <board> rules report --path <path>`,
//! whose output is written as the repository's report, or, when Board does
//! not give one, a record of the code beside the report it keeps.

use std::path::Path;

use super::record::{self, BoardFetchRecord};
use super::{
    BOARD_FAILED, Failed, FetchRow, FetchState, OVER_BUDGET, Place, SOURCE_INVALID, last_line,
    remove, write_file,
};
use crate::compliance::NO_BOARD;
use crate::compliance::config::{RepositoryName, Source};
use crate::spawn::{
    BoardAt, BoardPath, Exit, Program, REPORT_STDOUT_LIMIT, REPORT_TIME_LIMIT, ReportLimits,
    SpawnError, Stdout, run_board_report,
};

/// The prefix of the line in which Board's refusal on standard error names
/// its code, such as `  code:  board::query::timeout`.
const CODE_LINE: &str = "code:";

/// Runs the board source's report and writes it into `place`, or writes a
/// record of why there is none beside the old report, which it keeps.
pub(super) fn report(
    place: &Place,
    name: &RepositoryName,
    source: &Source,
    base: &Path,
    board: Option<&Program>,
    fetched_at: &str,
) -> Result<FetchRow, Failed> {
    let directory = source
        .board
        .as_deref()
        .ok_or_else(|| Failed::new(SOURCE_INVALID, "a board source names no board"))?;
    let text = source.path.as_deref().unwrap_or("/");
    let path = BoardPath::new(text).ok_or_else(|| {
        Failed::new(
            SOURCE_INVALID,
            format!("the board path {text:?} does not start with / or holds a control character"),
        )
    })?;
    let at = BoardAt::Directory(base.join(directory));
    match read(board, &at, &path) {
        Ok(bytes) => {
            place.create()?;
            write_file(&place.dir, &place.report, &bytes)?;
            remove(&place.record)?;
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
            let refused = BoardFetchRecord {
                schema: record::BOARD_SCHEMA.to_owned(),
                repository: name.to_string(),
                fetched_at: fetched_at.to_owned(),
                path: path.as_str().to_owned(),
                code: failed.code.clone(),
            };
            place.create()?;
            // serde_json fails only on a map key that is not a string, and
            // the record's keys are all strings.
            let mut bytes = serde_json::to_vec_pretty(&refused).unwrap_or_default();
            bytes.push(b'\n');
            write_file(&place.dir, &place.record, &bytes)?;
            Err(failed)
        }
    }
}

/// Runs the report and returns what Board printed, or the row's failure.
fn read(board: Option<&Program>, at: &BoardAt, path: &BoardPath) -> Result<Vec<u8>, Failed> {
    let no_board = |message: String| Failed::new(NO_BOARD, message);
    let program = board.ok_or_else(|| {
        no_board("PATH holds a relative directory, so board cannot be found the same way from every directory".to_owned())
    })?;
    let words = format!("board rules report --path {}", path.as_str());
    let finished =
        run_board_report(program, at, path, ReportLimits::new()).map_err(|error| match error {
            SpawnError::Start(inner) => no_board(format!("{words}: {inner}")),
            SpawnError::Run(inner) => Failed::new(
                BOARD_FAILED,
                format!("flightdeck could not follow {words} to its end: {inner}"),
            ),
        })?;
    match (finished.exit(), finished.stdout()) {
        (Exit::TimedOut, _) => Err(Failed::new(
            BOARD_FAILED,
            format!(
                "{words} did not end within {} seconds",
                REPORT_TIME_LIMIT.as_secs()
            ),
        )),
        (_, Stdout::OverLimit) => Err(Failed::new(
            OVER_BUDGET,
            format!(
                "{words} printed more than the {} MiB that flightdeck reads",
                REPORT_STDOUT_LIMIT / (1024 * 1024)
            ),
        )),
        (Exit::Code(0), Stdout::Whole(bytes)) => {
            if serde_json::from_slice::<serde_json::Value>(bytes)
                .is_ok_and(|value| value.is_object())
            {
                Ok(bytes.clone())
            } else {
                Err(Failed::new(
                    BOARD_FAILED,
                    format!("{words} printed no JSON document"),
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
