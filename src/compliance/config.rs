//! The `flightdeck/compliance-config/v1` file: the TOML that names the
//! repositories a compliance build reads, the imposed rule set they are
//! compared with, and how old a run may be before it reads stale.
//!
//! [`Config::parse`] reads the text into the typed config, or returns a
//! [`ConfigProblem`] that names the line of the first thing it refuses. The
//! config holds no token: a source names where a report comes from, and
//! the command that fetches it reads its credential elsewhere.

use std::collections::BTreeSet;
use std::fmt;

use schemars::JsonSchema;
use serde::Deserialize;
use toml::Spanned;

use super::report::RuleSource;

mod checks;
pub(super) mod source;

/// The id that the config's `schema` key must hold.
pub(crate) const SCHEMA: &str = "flightdeck/compliance-config/v1";

/// The imposed set's root when the config names none.
const DEFAULT_ROOT: &str = "/rules";

/// The trial folder under the imposed set's root when the config names
/// none, as answered on 28 November.
const DEFAULT_TRIAL: &str = "imposed/trial";

/// The board path a `board` source reports on when it names none: the
/// board itself.
const DEFAULT_BOARD_PATH: &str = "/";

/// The age in days after which a run reads stale when the config names
/// none, as answered on 23 November.
const DEFAULT_STALE_AFTER_DAYS: u32 = 7;

/// A `flightdeck/compliance-config/v1` file, as a person writes it.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(title = "flightdeck/compliance-config/v1")]
pub(crate) struct ConfigFile {
    /// `flightdeck/compliance-config/v1`.
    #[schemars(with = "String")]
    schema: Spanned<String>,
    /// The pages' title, such as `Compliance`.
    title: String,
    /// The most whole days since a report or a suite's run before it reads
    /// stale, 7 when left out.
    #[serde(default)]
    #[schemars(with = "Option<u32>", range(min = 1))]
    stale_after_days: Option<Spanned<u32>>,
    /// Where each repository's report comes from, unless the repository
    /// names its own source. `flightdeck compliance fetch` reads it, and
    /// the build reads only its `every_hours`.
    #[serde(default)]
    source: Option<Source>,
    /// Where the suites' runs come from, which the build checks and does
    /// not read.
    #[serde(default, rename = "audits")]
    _audits: Option<Audits>,
    /// How often the controls job builds the pages.
    #[serde(default)]
    build: Option<Build>,
    /// The imposed rule set that every repository's rules are compared
    /// with.
    imposed: ImposedFile,
    /// Each repository whose report the build reads, in the order the
    /// pages show them.
    #[schemars(with = "Vec<RepositoryFile>")]
    repositories: Vec<Spanned<RepositoryFile>>,
    /// How the Compliance page's matrix draws groups of rules; each group's
    /// rule draws in a row of its own when left out.
    #[serde(default)]
    matrix: Option<MatrixFile>,
}

/// How the matrix draws groups of rules, as a person writes it.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct MatrixFile {
    /// The paths of the groups whose members draw as one row, such as
    /// `/rules/groups/toolchains`, in the order the matrix lists them. A
    /// report must carry each group, and no rule may be in two of them.
    #[serde(default)]
    #[schemars(with = "Vec<String>")]
    one_row: Vec<Spanned<String>>,
    /// `per-rule`, the default, draws each written rule in a row of its
    /// own; `per-group` draws the written rules of each group as one row.
    #[serde(default)]
    #[schemars(with = "Option<Written>")]
    written: Option<Spanned<String>>,
}

/// How the matrix draws written rules.
#[derive(Clone, Copy, Debug, Default, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Written {
    /// Each written rule in a row of its own.
    #[default]
    PerRule,
    /// The written rules of each group as one row.
    PerGroup,
}

/// How the matrix draws groups of rules, once read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Matrix {
    /// The groups whose members draw as one row, in the config's order.
    pub(crate) one_row: Vec<OneRow>,
    /// How the written rules draw.
    pub(crate) written: Written,
}

/// A group the config names in `[matrix] one_row`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OneRow {
    /// The group's path.
    pub(crate) group: String,
    /// The line of the config that names it, from 1.
    pub(crate) line: usize,
}

/// Where a report comes from, which `flightdeck compliance fetch` reads.
#[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Source {
    /// `github-artifact`, `path`, `board` or `url`.
    pub(crate) kind: SourceKind,
    /// The workflow file whose newest finished run on the branch holds the
    /// artifact, such as `ci.yml`.
    #[serde(default)]
    pub(crate) workflow: Option<String>,
    /// The artifact's name, such as `rules-report`.
    #[serde(default)]
    pub(crate) artifact: Option<String>,
    /// The branch whose runs count, such as `main`.
    #[serde(default)]
    pub(crate) branch: Option<String>,
    /// The report's path, for the `path` kind, from the config's directory;
    /// or for the `board` kind the board path to report on, such as `/` for
    /// the board itself, `/` when left out.
    #[serde(default)]
    pub(crate) path: Option<String>,
    /// The board's directory, for the `board` kind, from the config's
    /// directory, which `board -C` opens.
    #[serde(default)]
    pub(crate) board: Option<String>,
    /// The report's address, for the `url` kind, which `fetch` does not
    /// read yet.
    #[serde(default)]
    pub(crate) url: Option<String>,
    /// The hours between two runs of the repository's job that makes the
    /// report, such as 24 for a daily job, which the pages word as "runs
    /// daily".
    #[serde(default)]
    #[schemars(with = "Option<u32>", range(min = 1))]
    every_hours: Option<Spanned<u32>>,
}

/// The kinds of place a report comes from.
#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum SourceKind {
    /// An artifact of a GitHub Actions run.
    GithubArtifact,
    /// A file.
    Path,
    /// A board, whose `board rules report` the fetch runs.
    Board,
    /// An address that serves the report.
    Url,
}

/// Where the suites' runs come from.
#[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Audits {
    /// `board`, for suites in the controls repository's own board, or
    /// `github-artifact`.
    kind: AuditsKind,
    /// The board's directory, for the `board` kind.
    #[serde(default)]
    path: Option<String>,
    /// The artifact's name, for the `github-artifact` kind.
    #[serde(default)]
    artifact: Option<String>,
}

/// The kinds of place the suites' runs come from.
#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum AuditsKind {
    /// The controls repository's own board.
    Board,
    /// An artifact of a GitHub Actions run.
    GithubArtifact,
}

/// How often the controls job builds the pages.
#[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Build {
    /// The hours between two builds, which give the next build's time.
    #[schemars(with = "u32", range(min = 1))]
    every_hours: Spanned<u32>,
}

/// The imposed rule set, as the config names it.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ImposedFile {
    /// The set's name for people, such as `platform-controls`.
    name: String,
    /// The rules board's origin in identity form, such as
    /// `owner/controls`, which each report's `board.rules_from` must name.
    from: String,
    /// The set's root in the rules board, `/rules` when left out, which
    /// each report's `imposed.root` must name.
    #[serde(default)]
    root: Option<String>,
    /// The folder of rules in trial, which the pages list and leave out of
    /// every count, `<root>/imposed/trial` when left out. It must sit under
    /// `root`.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    trial: Option<Spanned<String>>,
}

/// One repository, as the config names it.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct RepositoryFile {
    /// The repository's name, `owner/repo`. Its report is
    /// `<reports>/<owner>/<repo>.json`.
    name: String,
    /// The heading the pages show the repository under.
    #[serde(default)]
    group: Option<String>,
    /// Where this repository's report comes from, in place of the
    /// config's `[source]`.
    #[serde(default)]
    source: Option<Source>,
}

/// A config the build can use: every default applied and every repository
/// named once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Config {
    /// The pages' title.
    pub(crate) title: String,
    /// The most whole days before a report or a run reads stale.
    pub(crate) stale_after_days: u32,
    /// The hours between two builds, when the config names them.
    pub(crate) every_hours: Option<u32>,
    /// The imposed rule set.
    pub(crate) imposed: Imposed,
    /// Each repository, in the config's order.
    pub(crate) repositories: Vec<Repository>,
    /// How the matrix draws groups of rules.
    pub(crate) matrix: Matrix,
}

/// The imposed rule set that drift is measured against.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Imposed {
    /// The set's name for people.
    pub(crate) name: String,
    /// The rules board's origin in identity form.
    pub(crate) from: String,
    /// The set's root in the rules board.
    pub(crate) root: String,
    /// The folder of the rules in trial, under `root`, with no trailing
    /// slash.
    pub(crate) trial: String,
}

impl Imposed {
    /// Whether the rule `id` of `source` is in trial: an imposed rule
    /// under the trial folder. A repository's own rule at such a path is
    /// not.
    pub(crate) fn in_trial(&self, id: &str, source: Option<RuleSource>) -> bool {
        source == Some(RuleSource::Imposed)
            && id
                .strip_prefix(self.trial.as_str())
                .is_some_and(|rest| rest.starts_with('/'))
    }
}

/// One repository that the build reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Repository {
    /// The repository's name, `owner/repo`.
    pub(crate) name: RepositoryName,
    /// The heading the pages show it under.
    pub(crate) group: Option<String>,
    /// Where its report comes from: its own source, or else the config's.
    pub(crate) source: Option<Source>,
    /// The hours between two runs of its job, from that source.
    pub(crate) every_hours: Option<u32>,
}

/// A repository's name, `owner/repo`, whose two parts are safe to join
/// onto the reports directory.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct RepositoryName {
    owner: String,
    repo: String,
}

impl Repository {
    /// Returns the board path its report covers when its source is a board,
    /// `/` when the source names none, or `None` for any other source.
    pub(crate) fn board_path(&self) -> Option<&str> {
        self.source
            .as_ref()
            .filter(|source| source.kind == SourceKind::Board)
            .map(|source| source.path.as_deref().unwrap_or(DEFAULT_BOARD_PATH))
    }
}

impl RepositoryName {
    /// Returns the name, or `None` when it is not `owner/repo` with an
    /// owner of letters, digits and dashes and a repository of letters,
    /// digits, dots, dashes and underscores that is not `.` or `..`.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let (owner, repo) = text.split_once('/')?;
        let owner_ok =
            !owner.is_empty() && owner.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        let repo_ok = !repo.is_empty()
            && repo != "."
            && repo != ".."
            && repo
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
        (owner_ok && repo_ok).then(|| Self {
            owner: owner.to_owned(),
            repo: repo.to_owned(),
        })
    }

    /// Returns the owner's part.
    pub(crate) fn owner(&self) -> &str {
        &self.owner
    }

    /// Returns the repository's part.
    pub(crate) fn repo(&self) -> &str {
        &self.repo
    }
}

impl fmt::Display for RepositoryName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.owner, self.repo)
    }
}

/// Where a config's text comes from, which decides what its sources may
/// name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Origin {
    /// A local file, whose sources may name any path.
    File,
    /// A record in a board, which is shared, so its `path` and `board`
    /// values stay under the directory flightdeck started in.
    Record,
}

/// Why a config cannot be used, with the line of the text it concerns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ConfigProblem {
    /// What kind of problem it is.
    pub(crate) kind: ProblemKind,
    /// The line, from 1, or `None` when the problem has no place.
    pub(crate) line: Option<usize>,
    /// What is wrong.
    pub(crate) message: String,
}

/// The kinds of problem a config can have, each with its own code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProblemKind {
    /// The config is not TOML, or breaks one of its other rules.
    Invalid,
    /// `[imposed] trial` is not a folder under `[imposed] root`.
    TrialOutsideRoot,
    /// `[matrix] one_row` names a group that no report carries.
    GroupUnknown,
    /// A rule is in two of the groups `[matrix] one_row` names.
    GroupOverlap,
}

impl ConfigProblem {
    /// An invalid config at `line`.
    const fn invalid(line: Option<usize>, message: String) -> Self {
        Self {
            kind: ProblemKind::Invalid,
            line,
            message,
        }
    }
}

/// Returns the trial folder that `trial` names under `root`, or `<root>/
/// imposed/trial` when it names none.
///
/// # Errors
///
/// Returns a [`ProblemKind::TrialOutsideRoot`] problem at the key's line
/// when the folder is not under `root`, or names `.` or `..`.
fn trial_folder(
    text: &str,
    root: &str,
    trial: Option<&Spanned<String>>,
) -> Result<String, ConfigProblem> {
    // A root of `/` holds every folder, so it is the empty prefix.
    let base = root.trim_end_matches('/');
    let Some(trial) = trial else {
        return Ok(format!("{base}/{DEFAULT_TRIAL}"));
    };
    let folder = trial.get_ref().trim_end_matches('/');
    let under = folder
        .strip_prefix(base)
        .and_then(|rest| rest.strip_prefix('/'))
        .is_some_and(|rest| {
            !rest.is_empty() && rest.split('/').all(|part| !matches!(part, "" | "." | ".."))
        });
    if under {
        Ok(folder.to_owned())
    } else {
        Err(ConfigProblem {
            kind: ProblemKind::TrialOutsideRoot,
            line: Some(line_of(text, trial.span().start)),
            message: format!(
                "[imposed] trial is {}, which is not a folder under the root {root}",
                trial.get_ref()
            ),
        })
    }
}

impl Config {
    /// Reads `text`, a `flightdeck/compliance-config/v1` file.
    ///
    /// # Errors
    ///
    /// Returns a [`ConfigProblem`] when the text is not TOML, a key is
    /// unknown or of the wrong type, `schema` names another id, a
    /// repository's name is not `owner/repo`, a repository is named
    /// twice, one repository's report is another's fetch record, as for
    /// `owner/app` and `owner/app.fetch`, or `[imposed] trial` is not under
    /// `[imposed] root`.
    #[cfg(test)]
    pub(crate) fn parse(text: &str) -> Result<Self, ConfigProblem> {
        Self::parse_from(text, Origin::File)
    }

    /// Reads `text`, a `flightdeck/compliance-config/v1` file or record
    /// from `origin`.
    ///
    /// # Errors
    ///
    /// As [`Config::parse`], and also when a `board` source names no board
    /// or a path that is not a board path, or a record's `path` or `board`
    /// is absolute or holds `..`.
    pub(crate) fn parse_from(text: &str, origin: Origin) -> Result<Self, ConfigProblem> {
        let file: ConfigFile = toml::from_str(text).map_err(|error| {
            ConfigProblem::invalid(
                error.span().map(|span| line_of(text, span.start)),
                error.message().trim_end().to_owned(),
            )
        })?;
        if file.schema.get_ref() != SCHEMA {
            return Err(ConfigProblem::invalid(
                Some(line_of(text, file.schema.span().start)),
                format!(
                    "schema is {}, and flightdeck reads {SCHEMA}",
                    file.schema.get_ref()
                ),
            ));
        }
        let at_least_1 = |value: &Spanned<u32>, key: &str| {
            if *value.get_ref() == 0 {
                Err(ConfigProblem::invalid(
                    Some(line_of(text, value.span().start)),
                    format!("{key} is 0, and it must be at least 1"),
                ))
            } else {
                Ok(*value.get_ref())
            }
        };
        let stale_after_days = file
            .stale_after_days
            .as_ref()
            .map(|days| at_least_1(days, "stale_after_days"))
            .transpose()?
            .unwrap_or(DEFAULT_STALE_AFTER_DAYS);
        let every_hours = file
            .build
            .as_ref()
            .map(|build| at_least_1(&build.every_hours, "[build] every_hours"))
            .transpose()?;
        if let Some(hours) = file
            .source
            .as_ref()
            .and_then(|source| source.every_hours.as_ref())
        {
            at_least_1(hours, "[source] every_hours")?;
        }
        let mut seen = BTreeSet::new();
        let mut repositories = Vec::with_capacity(file.repositories.len());
        for spanned in file.repositories {
            let line = Some(line_of(text, spanned.span().start));
            let repository = spanned.into_inner();
            let name = RepositoryName::parse(&repository.name).ok_or_else(|| {
                ConfigProblem::invalid(
                    line,
                    format!(
                        "repository {} is not a name of the form owner/repo",
                        repository.name
                    ),
                )
            })?;
            // The fetch removes every file in the owner's directory whose
            // name starts with its temporary prefix, which would be this
            // repository's report and record.
            if name
                .repo()
                .to_ascii_lowercase()
                .starts_with(super::fetch::TEMPORARY_PREFIX)
            {
                return Err(ConfigProblem::invalid(
                    line,
                    format!(
                        "repository {name} starts with {}, the prefix of the fetch's temporary files, which the fetch removes",
                        super::fetch::TEMPORARY_PREFIX
                    ),
                ));
            }
            // GitHub names differ only in case for one repository.
            let lower = name.to_string().to_ascii_lowercase();
            // The report of `<repo>.fetch` would be the fetch record of
            // `<repo>`, at `<owner>/<repo>.fetch.json`.
            let clash = lower
                .strip_suffix(".fetch")
                .filter(|stem| seen.contains(*stem))
                .map(ToOwned::to_owned)
                .or_else(|| {
                    let with = format!("{lower}.fetch");
                    seen.contains(&with).then_some(with)
                });
            if let Some(other) = clash {
                return Err(ConfigProblem::invalid(
                    line,
                    format!(
                        "repository {name} and repository {other} would share one file, because one's report is the other's fetch record"
                    ),
                ));
            }
            if !seen.insert(lower) {
                return Err(ConfigProblem::invalid(
                    line,
                    format!("repository {name} is named twice"),
                ));
            }
            let source = repository.source.or_else(|| file.source.clone());
            if let Some(message) = source
                .as_ref()
                .and_then(|source| checks::problem(source, origin))
            {
                return Err(ConfigProblem::invalid(line, message));
            }
            let every_hours = source
                .as_ref()
                .and_then(|source| source.every_hours.as_ref())
                .map(|hours| at_least_1(hours, "every_hours"))
                .transpose()?;
            repositories.push(Repository {
                name,
                group: repository.group,
                source,
                every_hours,
            });
        }
        let root = file.imposed.root.unwrap_or_else(|| DEFAULT_ROOT.to_owned());
        let trial = trial_folder(text, &root, file.imposed.trial.as_ref())?;
        let matrix = file
            .matrix
            .map(|matrix| matrix_of(text, matrix))
            .transpose()?
            .unwrap_or_default();
        Ok(Self {
            title: file.title,
            stale_after_days,
            every_hours,
            imposed: Imposed {
                name: file.imposed.name,
                from: file.imposed.from,
                root,
                trial,
            },
            repositories,
            matrix,
        })
    }
}

/// Reads the `[matrix]` table of `text`.
///
/// # Errors
///
/// Returns an invalid config at the key's line when `written` is neither
/// `per-rule` nor `per-group`.
fn matrix_of(text: &str, matrix: MatrixFile) -> Result<Matrix, ConfigProblem> {
    let written = match matrix.written {
        None => Written::PerRule,
        Some(word) => match word.get_ref().as_str() {
            "per-rule" => Written::PerRule,
            "per-group" => Written::PerGroup,
            other => {
                return Err(ConfigProblem::invalid(
                    Some(line_of(text, word.span().start)),
                    format!("[matrix] written is {other}, and it must be per-rule or per-group"),
                ));
            }
        },
    };
    let one_row = matrix
        .one_row
        .into_iter()
        .map(|group| OneRow {
            line: line_of(text, group.span().start),
            group: group.into_inner(),
        })
        .collect();
    Ok(Matrix { one_row, written })
}

/// Returns the line, from 1, that holds the byte at `offset` of `text`.
fn line_of(text: &str, offset: usize) -> usize {
    let before = text.get(..offset).unwrap_or(text);
    before.bytes().filter(|byte| *byte == b'\n').count() + 1
}
