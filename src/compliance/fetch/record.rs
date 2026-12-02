//! The records that `flightdeck compliance fetch` writes beside a
//! repository's report as `<owner>/<repo>.fetch.json`, which the build
//! reads. A `flightdeck/compliance-fetch/v1` record says what the fetch
//! learned of the repository's GitHub runs. A
//! `flightdeck/compliance-board-fetch/v1` record says that Board refused the
//! newest report of a `board` source, so the report beside it, when there is
//! one, is the last one a fetch read.
//!
//! The first record names runs by their number, address, commit and time.
//! Neither holds a token or a person: GitHub's run records name the actor
//! who started a run, and the fetch drops that field, and a board record
//! keeps Board's code and not its message, which can name a directory of
//! the machine that fetched.

use std::io::Read as _;
use std::path::Path;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::compliance::report::Unread;

/// The id that a record of GitHub runs holds in `schema`.
pub(crate) const SCHEMA: &str = "flightdeck/compliance-fetch/v1";

/// The id that a record of a refused board report holds in `schema`.
pub(crate) const BOARD_SCHEMA: &str = "flightdeck/compliance-board-fetch/v1";

/// The start of every run's address that a record may hold: a page on
/// GitHub, which the pages link to.
pub(crate) const RUN_URL_PREFIX: &str = "https://github.com/";

/// The most bytes of a record that the build reads. A record is under a
/// kilobyte.
const RECORD_LIMIT: u64 = 1024 * 1024;

/// What one fetch learned of a repository's runs on its branch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(title = "flightdeck/compliance-fetch/v1")]
pub struct FetchRecord {
    /// `flightdeck/compliance-fetch/v1`.
    pub schema: String,
    /// The repository, `owner/repo`.
    pub repository: String,
    /// When the fetch ran, in UTC.
    pub fetched_at: String,
    /// The workflow file whose runs the fetch listed, such as `ci.yml`.
    pub workflow: String,
    /// The branch whose runs the fetch listed, such as `main`.
    pub branch: String,
    /// The artifact that holds the report, such as `rules-report`.
    pub artifact: String,
    /// The newest finished run of the workflow on the branch; null when the
    /// workflow has none.
    pub newest_run: Option<FetchedRun>,
    /// The run that the report beside the record came from, which is the
    /// newest run or an earlier one; null when no listed run holds the
    /// artifact, and then no report is beside the record.
    pub report_run: Option<FetchedRun>,
    /// Commits on the branch since the report's commit, as GitHub's compare
    /// counts them; null when there is no report or they could not be
    /// counted.
    pub commits_since: Option<u64>,
    /// Why a report's `commits_since` is null:
    /// `flightdeck::compliance::no_commit` for a report that names no
    /// commit, or `flightdeck::compliance::compare_failed` when GitHub
    /// refused the compare. Null otherwise.
    pub commits_since_code: Option<String>,
}

/// A board fetch, written beside the report: one that read the report, or
/// one that Board refused or whose report flightdeck could not take, beside
/// the report it kept.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(title = "flightdeck/compliance-board-fetch/v1")]
pub struct BoardFetchRecord {
    /// `flightdeck/compliance-board-fetch/v1`.
    pub schema: String,
    /// The repository, `owner/repo`, whose name the board's origin gives.
    pub repository: String,
    /// When the fetch ran, in UTC.
    pub fetched_at: String,
    /// The board path the report covers, such as `/`.
    pub path: String,
    /// Board's code, such as `board::query::timeout`, or flightdeck's own,
    /// such as `flightdeck::output::over_budget`; left out when the fetch
    /// read the report.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// The first 16 hex digits of the SHA-256 of the name of the machine
    /// the fetch ran on, which the build compares with its own; left out
    /// when the name could not be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_digest: Option<String>,
    /// For a fetch with a code, the digest of the machine that read the
    /// report it kept, from that fetch's record; left out otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report_host_digest: Option<String>,
}

/// A record beside a report: of GitHub runs, or of a refused board report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Record {
    /// What the fetch learned of the repository's GitHub runs.
    Runs(Box<FetchRecord>),
    /// Board refused the newest report of a board source.
    BoardRefused(BoardFetchRecord),
    /// The fetch read the newest report of a board source.
    BoardReported(BoardFetchRecord),
}

impl From<FetchRecord> for Record {
    fn from(record: FetchRecord) -> Self {
        Self::Runs(Box::new(record))
    }
}

impl From<BoardFetchRecord> for Record {
    fn from(record: BoardFetchRecord) -> Self {
        if record.code.is_some() {
            Self::BoardRefused(record)
        } else {
            Self::BoardReported(record)
        }
    }
}

/// The part of a record that says which kind it is.
#[derive(Deserialize)]
struct Head {
    schema: Option<String>,
}

/// One finished run of a repository's workflow.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FetchedRun {
    /// The run's id.
    pub run_id: u64,
    /// The run's number in its workflow.
    pub run_number: u64,
    /// The commit the run checked out.
    pub commit: String,
    /// The branch the run ran on.
    pub branch: String,
    /// When the run started, in UTC.
    pub started_at: String,
    /// The run's page on GitHub.
    pub url: String,
    /// Whether the run holds the report's artifact, unexpired.
    pub uploaded: bool,
}

/// Reads the record of the repository `expected` at `path`, or `None` when
/// no file is there.
///
/// # Errors
///
/// Returns [`Unread::Invalid`] when the file cannot be read, is larger than
/// the build reads, or [`parse`] refuses it.
pub(crate) fn read(path: &Path, expected: &str) -> Result<Option<Record>, Unread> {
    let invalid = |message: String| Unread::Invalid {
        field: None,
        message,
    };
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(invalid(format!("the fetch record cannot be read: {error}")));
        }
    };
    let mut bytes = Vec::new();
    file.take(RECORD_LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| invalid(format!("the fetch record cannot be read: {error}")))?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > RECORD_LIMIT {
        return Err(invalid(format!(
            "the fetch record is larger than {RECORD_LIMIT} bytes"
        )));
    }
    parse(&bytes, expected).map(Some)
}

/// Reads the record of the repository `expected` from `bytes`, of either
/// kind, by its `schema`.
///
/// # Errors
///
/// Returns [`Unread::Invalid`], whose message starts "the fetch record",
/// when the bytes are not JSON, a field is missing or of the wrong type,
/// `schema` names neither id, the record names another repository, or a
/// run's `url` does not start with [`RUN_URL_PREFIX`].
pub(crate) fn parse(bytes: &[u8], expected: &str) -> Result<Record, Unread> {
    let head: Option<Head> = serde_json::from_slice(bytes).ok();
    let record = if head.and_then(|head| head.schema).as_deref() == Some(BOARD_SCHEMA) {
        let record: BoardFetchRecord = typed(bytes)?;
        check_repository(&record.repository, expected)?;
        Record::from(record)
    } else {
        Record::Runs(Box::new(parse_runs(bytes, expected)?))
    };
    Ok(record)
}

/// Reads `bytes` as `T`, or says which field is wrong.
fn typed<T: for<'de> Deserialize<'de>>(bytes: &[u8]) -> Result<T, Unread> {
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    serde_path_to_error::deserialize(&mut deserializer).map_err(|error| {
        let path = error.path().to_string();
        Unread::Invalid {
            field: (path != ".").then_some(path),
            message: format!("the fetch record is invalid: {}", error.into_inner()),
        }
    })
}

/// Refuses a record of `repository` at the path of `expected`.
fn check_repository(repository: &str, expected: &str) -> Result<(), Unread> {
    if repository.eq_ignore_ascii_case(expected) {
        Ok(())
    } else {
        Err(Unread::Invalid {
            field: Some("repository".to_owned()),
            message: format!(
                "the fetch record is of {repository}, and its path is that of {expected}"
            ),
        })
    }
}

/// Reads a record of GitHub runs of the repository `expected` from `bytes`.
fn parse_runs(bytes: &[u8], expected: &str) -> Result<FetchRecord, Unread> {
    let record: FetchRecord = typed(bytes)?;
    if record.schema != SCHEMA {
        return Err(Unread::Invalid {
            field: Some("schema".to_owned()),
            message: format!(
                "the fetch record's schema is {}, and flightdeck reads {SCHEMA} or {BOARD_SCHEMA}",
                record.schema
            ),
        });
    }
    check_repository(&record.repository, expected)?;
    for (field, run) in [
        ("newest_run.url", record.newest_run.as_ref()),
        ("report_run.url", record.report_run.as_ref()),
    ] {
        if let Some(run) = run
            && !run.url.starts_with(RUN_URL_PREFIX)
        {
            return Err(Unread::Invalid {
                field: Some(field.to_owned()),
                message: format!(
                    "the fetch record's {field} is {:?}, which is not a page under {RUN_URL_PREFIX}",
                    run.url
                ),
            });
        }
    }
    Ok(record)
}
