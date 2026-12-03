//! `flightdeck compliance build`: one compliance document from the
//! `rules/report/v3` file that each repository's CI run publishes, or the
//! `rules/report/v2` file of a Board before 0.1.10, and a
//! config that names the repositories and the imposed rule set.
//! `flightdeck compliance fetch` ([`fetch()`]) writes those files from
//! GitHub.
//!
//! [`build`] reads the config, then the report of each repository at
//! `<reports>/<owner>/<repo>.json` and the fetch record beside it, when
//! there is one, and returns the `flightdeck/compliance/v1` document. A
//! missing or invalid report gives its column a code, and the other columns
//! still render. With `--out`,
//! [`write_out`] writes the document to `<out>/compliance.json` through a
//! temporary file that it renames only once the file is whole, so a failed
//! write leaves the earlier file as it was.
//!
//! The config is a file, or with `--config board:<path>` a record that the
//! build and the fetch read with `board get` from the board that
//! `FLIGHTDECK_BOARD` names, or the personal board. A config read from a
//! file needs no Board, network or token. A config record's `path` sources
//! and `board` directories are read from the directory flightdeck started
//! in, because a record has no directory of its own.

mod config;
mod document;
mod drift;
pub mod fetch;
mod groups;
mod joined;
mod report;
pub mod site;
mod state;

#[cfg(test)]
mod tests;

use std::fmt;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use crumbkit::help::FileFormat;
use crumbkit::{Code, Document, Failure, Prose};

pub use self::config::source::{BoardAccess, ConfigSource};
use self::config::source::{problem_error, read_config};
pub use self::document::{
    BuildRun, BuildWarning, Cell, ComplianceDocument, FetchFailure, INVALID_REPORT, ImposedSet,
    Machine, NO_REPORT, Place, REPORTS_DISAGREE, ReportCounts, ReportState, RepositoryColumn, Row,
    Section, SiteFiles, StateCounts,
};
pub use self::drift::Drift;
pub use self::fetch::record::{BoardFetchRecord, FetchRecord, FetchedRun};
pub use self::fetch::{FetchRequest, FetchRow, FetchState, fetch};
pub use self::groups::{Group, GroupCell};
pub use self::joined::{JoinedBy, JoinedCell, JoinedRow};
pub use self::report::{
    BrokenLink, Differs, FailedCase, FileOver, Finding, Lack, LevelOver, MeasureValue, Omitted,
    OwedBy, Pin, Refused, ResultCounts, RuleFacts, RuleResult, RuleSource, SourceRun, SuiteRun,
    Target, TooDeep, ZeroRead,
};
pub use self::state::CellState;

/// The code of a config that cannot be read or used.
pub const CONFIG_INVALID: Code = Code::from_spelling("flightdeck::compliance::config_invalid");

/// The code of a config whose `[imposed] trial` is not a folder under its
/// `[imposed] root`.
pub const TRIAL_OUTSIDE_ROOT: Code =
    Code::from_spelling("flightdeck::compliance::trial_outside_root");

/// The code of a config whose `[matrix] one_row` names a group that no
/// report carries.
pub const GROUP_UNKNOWN: Code = Code::from_spelling("flightdeck::compliance::group_unknown");

/// The code of a config whose `[matrix] one_row` names two groups that share
/// a rule or a suite.
pub const GROUP_OVERLAP: Code = Code::from_spelling("flightdeck::compliance::group_overlap");

/// The code of an `--out` directory that the document cannot be written
/// into.
pub const OUT_FAILED: Code = Code::from_spelling("flightdeck::compliance::out_failed");

/// The code of a binary whose embedded page has no place for the
/// document, so `--out` writes only `compliance.json`.
pub const NO_PAGE: Code = Code::from_spelling("flightdeck::compliance::no_page");

/// The code of a config record that the board does not hold, or that Board
/// refused to read.
pub const NO_CONFIG: Code = Code::from_spelling("flightdeck::compliance::no_config");

/// The code of a config record, or a `board` source, whose Board cannot be
/// found or started.
pub const NO_BOARD: Code = Code::from_spelling("flightdeck::compliance::no_board");

/// The prefix of `--config` that names a record in the board.
pub const BOARD_CONFIG_PREFIX: &str = "board:";

/// The name of the document that `--out` writes.
pub const OUT_FILE: &str = "compliance.json";

/// The document that `flightdeck compliance build` prints.
pub(crate) const COMPLIANCE_BUILD: Document<Prose<ComplianceDocument>> = Document::new(
    "flightdeck",
    "compliance",
    1,
    "Each repository's report as a column and each rule and suite as a row, with each cell's state, each group's roll-up and where each repository differs from the imposed rule set.",
);

/// The config file that `flightdeck compliance build --config` reads.
pub(crate) const COMPLIANCE_CONFIG: FileFormat = FileFormat::new(
    Document::<config::ConfigFile>::new(
        "flightdeck",
        "compliance-config",
        1,
        "The TOML file that names the repositories a compliance build reads, the imposed rule set and how old a report or run may be before it reads stale.",
    ),
);

/// What `flightdeck compliance build` is given.
#[derive(Clone, Debug)]
pub struct BuildRequest {
    /// The config file or record.
    pub config: ConfigSource,
    /// The Board that reads a config record.
    pub board: BoardAccess,
    /// The directory that holds `<owner>/<repo>.json` for each repository.
    pub reports: PathBuf,
    /// When the build runs.
    pub built_at: jiff::Timestamp,
    /// The controls job's run's label.
    pub build_run: Option<String>,
    /// The controls job's run's address.
    pub build_url: Option<String>,
    /// The imposed set's current commit.
    pub rules_commit: Option<String>,
    /// The branch of the imposed set's repository that the build reads.
    pub rules_branch: Option<String>,
    /// The digest of the name of the machine the build runs on, which says
    /// whether a board's report was read on it; `None` when it cannot be
    /// read.
    pub host_digest: Option<String>,
}

/// Why a compliance build or fetch gave no document.
#[derive(Debug, Failure)]
pub enum ComplianceError {
    /// The config cannot be read, is not TOML, or breaks the config's
    /// rules.
    #[failure(
        code = CONFIG_INVALID,
        hint = "fix the config at the line named, then build again",
        field(line = line.map_or(crumbkit::FieldValue::Null, |line| crumbkit::FieldValue::from(u64::try_from(line).unwrap_or(u64::MAX)))),
    )]
    ConfigInvalid {
        /// The line, from 1, or `None` when the problem has no place.
        line: Option<usize>,
        /// What is wrong.
        message: String,
    },
    /// The config's `[imposed] trial` is not a folder under its `[imposed]
    /// root`.
    #[failure(
        code = TRIAL_OUTSIDE_ROOT,
        hint = "name a folder under [imposed] root in [imposed] trial, or leave it out for <root>/imposed/trial, then build again; nothing was written",
        field(line = line.map_or(crumbkit::FieldValue::Null, |line| crumbkit::FieldValue::from(u64::try_from(line).unwrap_or(u64::MAX)))),
    )]
    TrialOutsideRoot {
        /// The line, from 1, of the `trial` key.
        line: Option<usize>,
        /// What is wrong.
        message: String,
    },
    /// The config's `[matrix] one_row` names a group that no report
    /// carries.
    #[failure(
        code = GROUP_UNKNOWN,
        hint = "fix the group's path in the config, or write the group record, then build again; nothing was written",
        field(line = line.map_or(crumbkit::FieldValue::Null, |line| crumbkit::FieldValue::from(u64::try_from(line).unwrap_or(u64::MAX)))),
    )]
    GroupUnknown {
        /// The line, from 1, that names the group.
        line: Option<usize>,
        /// What is wrong.
        message: String,
    },
    /// The config's `[matrix] one_row` names two groups that share a rule
    /// or a suite.
    #[failure(
        code = GROUP_OVERLAP,
        hint = "narrow one group's members so each rule and suite draws in one row, then build again; nothing was written",
        field(line = line.map_or(crumbkit::FieldValue::Null, |line| crumbkit::FieldValue::from(u64::try_from(line).unwrap_or(u64::MAX)))),
    )]
    GroupOverlap {
        /// The line, from 1, that names the second group.
        line: Option<usize>,
        /// What is wrong.
        message: String,
    },
    /// The document cannot be written into the `--out` directory.
    #[failure(
        code = OUT_FAILED,
        hint = "create the directory or make it writable, then build again; the earlier file that failed to be replaced is unchanged",
    )]
    OutFailed {
        /// What failed.
        message: String,
    },
    /// The page embedded in the binary has no place for the document, so
    /// only `compliance.json` was written.
    #[failure(
        code = NO_PAGE,
        hint = "run `pnpm run build` in ui/, which writes the page with its marker, then build flightdeck again; compliance.json was written",
    )]
    NoPage,
    /// The board does not hold the config record, or Board refused to read
    /// it. Nothing was written.
    #[failure(
        code = NO_CONFIG,
        hint = "put the config record in the board, or name the one it holds, then run again; nothing was written",
        field(board_code = code.as_deref().map_or(crumbkit::FieldValue::Null, crumbkit::FieldValue::from)),
    )]
    NoConfig {
        /// Board's code, when it printed one.
        code: Option<String>,
        /// What is wrong.
        message: String,
    },
    /// Board, which reads the config record, cannot be found or started.
    /// Nothing was written.
    #[failure(
        code = NO_BOARD,
        hint = "install Board, or set FLIGHTDECK_BOARD_PROGRAM to its path, then run again; nothing was written",
    )]
    NoBoard {
        /// What failed.
        message: String,
    },
    /// gh, which the fetch reads GitHub through, does not start. Nothing
    /// was written.
    #[failure(
        code = fetch::NO_GH,
        hint = "install gh on PATH, give it a token with Actions read on each repository in GH_TOKEN, then fetch again; nothing was written",
    )]
    NoGh {
        /// What failed.
        message: String,
    },
}

impl fmt::Display for ComplianceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ConfigInvalid {
                line: Some(line),
                message,
            } => write!(f, "the config is invalid at line {line}: {message}"),
            Self::ConfigInvalid {
                line: None,
                message,
            } => write!(f, "the config is invalid: {message}"),
            Self::TrialOutsideRoot {
                line: Some(line),
                message,
            } => write!(f, "the config is invalid at line {line}: {message}"),
            Self::TrialOutsideRoot {
                line: None,
                message,
            }
            | Self::GroupUnknown {
                line: None,
                message,
            }
            | Self::GroupOverlap {
                line: None,
                message,
            } => write!(f, "the config is invalid: {message}"),
            Self::GroupUnknown {
                line: Some(line),
                message,
            }
            | Self::GroupOverlap {
                line: Some(line),
                message,
            } => write!(f, "the config is invalid at line {line}: {message}"),
            Self::OutFailed { message } => write!(f, "cannot write the site: {message}"),
            Self::NoPage => write!(
                f,
                "the page embedded in flightdeck has no place for the document, so only {OUT_FILE} was written"
            ),
            Self::NoGh { message } => write!(f, "gh does not start: {message}"),
            Self::NoConfig { message, .. } => f.write_str(message),
            Self::NoBoard { message } => write!(f, "Board does not start: {message}"),
        }
    }
}

impl std::error::Error for ComplianceError {}

/// Returns the digest of the name of the machine flightdeck runs on, which
/// a board fetch records and a build compares with its own, or `None` when
/// the name cannot be read. The digest keeps the name, which often holds
/// its owner's name, out of the reports directory.
///
/// RUST-10: this reads `uname`'s node name on Unix only. On Windows it
/// returns `None`, so a page built there never says where a board's report
/// was read; reading the computer name through the Windows API replaces
/// this when a Windows build needs it.
#[must_use]
pub fn host_digest() -> Option<String> {
    #[cfg(unix)]
    {
        rustix::system::uname()
            .nodename()
            .to_str()
            .ok()
            .filter(|name| !name.is_empty())
            .map(host_digest_of)
    }
    #[cfg(not(unix))]
    {
        None
    }
}

/// Returns the first 16 hex digits of the SHA-256 of `name`. Only Unix
/// reads a machine name, so other builds compile it for the tests alone.
#[cfg(any(unix, test))]
fn host_digest_of(name: &str) -> String {
    use sha2::Digest as _;

    sha2::Sha256::digest(name.as_bytes())
        .iter()
        .take(8)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Builds the compliance document that `request` asks for.
///
/// # Errors
///
/// Returns [`ComplianceError::ConfigInvalid`] when the config cannot be
/// read or used, and [`ComplianceError::TrialOutsideRoot`] when its trial
/// folder is not under its root. Returns [`ComplianceError::GroupUnknown`]
/// when its `[matrix] one_row` names a group no report carries, and
/// [`ComplianceError::GroupOverlap`] when it names two groups that share a
/// rule. A report that is missing or invalid gives its column a code and is
/// no error.
pub fn build(request: &BuildRequest) -> Result<ComplianceDocument, ComplianceError> {
    let loaded = read_config(&request.config, &request.board)?;
    let config = loaded.config;
    let reads: Vec<_> = config
        .repositories
        .iter()
        .map(|repository| {
            let name = repository.name.to_string();
            let dir = request.reports.join(repository.name.owner());
            let report = dir.join(format!("{}.json", repository.name.repo()));
            let record = dir.join(format!("{}.fetch.json", repository.name.repo()));
            document::Read {
                report: report::read(&report, &name),
                fetch: fetch::record::read(&record, &name),
            }
        })
        .collect();
    let reports: Vec<&report::Report> = reads
        .iter()
        .filter_map(|read| read.report.as_ref().ok())
        .collect();
    // A missing report carries nothing, but one that is present and
    // unreadable may carry a group the config names.
    let unreadable = reads.iter().any(|read| {
        matches!(
            read.report,
            Err(report::Unread::Older { .. } | report::Unread::Invalid { .. })
        )
    });
    joined::check(&config.matrix, &reports, unreadable).map_err(problem_error)?;
    let inputs = document::Inputs {
        built_at: request.built_at,
        build_run: request.build_run.clone(),
        build_url: request.build_url.clone(),
        rules_commit: request.rules_commit.clone(),
        rules_branch: request.rules_branch.clone(),
        config: loaded.record,
        host_digest: request.host_digest.clone(),
    };
    Ok(document::build(&config, &reads, &inputs))
}

impl ComplianceDocument {
    /// Returns a line for each of the document's warnings, as the text
    /// output prints them on standard error.
    #[must_use]
    pub fn warning_lines(&self) -> Vec<String> {
        self.warnings
            .iter()
            .map(|warning| format!("Warning {}: {}", warning.code, warning.message))
            .collect()
    }

    /// Returns the document as the JSON that `flightdeck compliance build
    /// --json` prints, which `--out` writes to `compliance.json`.
    #[must_use]
    pub fn to_json(&self) -> Vec<u8> {
        /// The prose document, with no failures.
        #[derive(serde::Serialize)]
        struct Whole<'a> {
            schema: String,
            data: &'a ComplianceDocument,
            failures: [(); 0],
        }
        // serde_json fails only on a map key that is not a string, and the
        // document's keys are all strings.
        let mut bytes = serde_json::to_vec(&Whole {
            schema: format!(
                "{}/{}/v{}",
                COMPLIANCE_BUILD.component(),
                COMPLIANCE_BUILD.name(),
                COMPLIANCE_BUILD.version()
            ),
            data: self,
            failures: [],
        })
        .unwrap_or_default();
        bytes.push(b'\n');
        bytes
    }
}

/// The files that [`write_out`] wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    /// The path of `compliance.json`.
    pub document: PathBuf,
    /// The path of `compliance.html`.
    pub page: PathBuf,
    /// How many bytes `compliance.html` holds.
    pub page_bytes: u64,
}

impl Written {
    /// Whether the page is over the most bytes a Flare share holds.
    #[must_use]
    pub const fn over_flare_cap(&self) -> bool {
        self.page_bytes > site::FLARE_CAP
    }

    /// Returns the codes of the warnings about the page.
    #[must_use]
    pub fn warnings(&self) -> Vec<Code<'static>> {
        if self.over_flare_cap() {
            vec![site::OVER_FLARE_CAP]
        } else {
            Vec::new()
        }
    }

    /// Returns the files as the printed document's `site` names them.
    #[must_use]
    pub fn files(&self) -> SiteFiles {
        SiteFiles {
            document: self.document.display().to_string(),
            page: self.page.display().to_string(),
            page_bytes: self.page_bytes,
            warnings: self
                .warnings()
                .iter()
                .map(|code| code.as_str().to_owned())
                .collect(),
        }
    }

    /// Returns the line that the text output prints after a build with
    /// `--out`: both files, the page's size and, for a page over Flare's
    /// cap, the warning.
    #[must_use]
    pub fn note(&self) -> String {
        let mut note = format!(
            "Wrote {} and {}, {} bytes",
            self.document.display(),
            self.page.display(),
            self.page_bytes
        );
        if self.over_flare_cap() {
            note.push_str(&format!(
                ". Warning {}: {} is over Flare's 4 MiB cap, so publish it as a workflow artifact only",
                site::OVER_FLARE_CAP.as_str(),
                site::PAGE_FILE
            ));
        }
        note
    }
}

/// Writes `document` to `compliance.json` in `out`, then the page that
/// draws it, built from the page embedded in the binary, to
/// `compliance.html`. Each goes through a temporary file in `out` that is
/// renamed over the old file only once it is whole.
///
/// # Errors
///
/// Returns [`ComplianceError::OutFailed`] when `out` is missing or a file
/// cannot be written or renamed; the file that failed is then unchanged.
/// Returns [`ComplianceError::NoPage`] when the embedded page has no place
/// for the document, after `compliance.json` is written.
pub fn write_out(out: &Path, document: &ComplianceDocument) -> Result<Written, ComplianceError> {
    write_out_with(out, document, site::BUNDLE)
}

/// Writes as [`write_out`] does, with `template` in place of the page
/// embedded in the binary.
///
/// # Errors
///
/// As [`write_out`].
pub fn write_out_with(
    out: &Path,
    document: &ComplianceDocument,
    template: &[u8],
) -> Result<Written, ComplianceError> {
    let json = document.to_json();
    let document_path = write_file(out, OUT_FILE, &json)?;
    let page = site::page(template, &json).ok_or(ComplianceError::NoPage)?;
    let page_path = write_file(out, site::PAGE_FILE, &page)?;
    Ok(Written {
        document: document_path,
        page: page_path,
        page_bytes: u64::try_from(page.len()).unwrap_or(u64::MAX),
    })
}

/// Writes `bytes` to `name` in `out` through a temporary file that is
/// renamed over the old file only once it is whole.
fn write_file(out: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf, ComplianceError> {
    let failed = |error: std::io::Error| ComplianceError::OutFailed {
        message: format!("{}: {error}", out.join(name).display()),
    };
    let mut temporary = tempfile::Builder::new()
        .prefix(".compliance-")
        .tempfile_in(out)
        .map_err(failed)?;
    temporary.write_all(bytes).map_err(failed)?;
    temporary.as_file().sync_all().map_err(failed)?;
    let path = out.join(name);
    temporary
        .persist(&path)
        .map_err(|error| failed(error.error))?;
    Ok(path)
}
