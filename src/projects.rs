//! The projects of a board: the one library that `flightdeck projects
//! list`, `flightdeck projects show` and the page's projects routes call, so
//! each page is one Board call and prints the same document as its command.
//!
//! [`list`] reads `board projects list` into a
//! `flightdeck/projects-list/v1` document: one row per project, grouped by
//! realm, with each child project after its parent and its depth below the
//! realm. [`show`] reads `board projects show` of one project into a
//! `flightdeck/projects-show/v1` document: the project, each of its
//! sections as Board sent it, or `{"unavailable": "<code>"}` where Board
//! could not fill one, and the headline that says what waits on the owner.
//! [`act`] runs the one Board command that a page's button names.
//!
//! Flightdeck stores nothing about a project. Every count comes from
//! Board's reply, and everything else is derived on each read.

use std::collections::BTreeMap;
use std::fmt;

use crumbkit::{Code, Document, Failure, FieldValue, Listing, Prose, Recovery, Row};
use crumbkit_process::Cancel;
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;

use crate::spawn::{BoardPath, BoardQuery};
use crate::workflows::{Answer, Board, read};

mod act;
mod wire;

pub use self::act::{Action, ActionReply, Guarded, Preview, Step, act};
pub use self::wire::{
    Answered, Change, ChangeCounts, Child, Choice, Decision, Member, Mount, Named, Project,
    Question, Repository, SECTION_MISSING, Section, ShowCounts, Status, Task,
};

#[cfg(unix)]
#[cfg(test)]
mod tests;

/// The code of a Board that does not exist or will not start, which the
/// workflows pages share.
pub use crate::workflows::BOARD_NOT_FOUND;

/// The code of a Board call that failed or printed no document, which the
/// workflows pages share.
pub use crate::workflows::BOARD_FAILED;

/// The code of a Board without the projects plugin.
pub const NO_PLUGIN: Code = Code::from_spelling("flightdeck::projects::no_plugin");

/// The code of a name that holds no project.
pub const PROJECT_NOT_FOUND: Code = Code::from_spelling("flightdeck::projects::not_found");

/// The code of a project name or mount that flightdeck refuses before it
/// runs Board.
pub const PROJECT_NAME: Code = Code::from_spelling("flightdeck::projects::name");

/// The code of a button's request that flightdeck refuses before it runs
/// Board.
pub const ACTION_REFUSED: Code = Code::from_spelling("flightdeck::projects::action");

/// The code of a button that writes to the board, which a page served with
/// `--read-only` refuses before Board starts.
pub const READ_ONLY: Code = Code::from_spelling("flightdeck::projects::read_only");

/// The code of a Merge or Remove from project sent without the
/// confirmation id that a preview of its command line issues.
pub const NEEDS_CONFIRMATION: Code =
    Code::from_spelling("flightdeck::projects::needs_confirmation");

/// The code of a confirmation id that is unknown, used, expired or issued
/// for another command line.
pub const CONFIRMATION: Code = Code::from_spelling("flightdeck::projects::confirmation");

/// Board's code of a command line it cannot parse, which a Board without
/// the projects plugin prints for `board projects`.
const USAGE: &str = "board::cli::usage";

/// Board's codes of a project path that holds no project.
const PATH_NOT_FOUND: &[&str] = &["board::path::not_found", "projects::project::not_found"];

/// The document that `flightdeck projects list` prints.
pub(crate) const PROJECTS_LIST: Document<Listing<ProjectRow, ListSummary>> = Document::new(
    "flightdeck",
    "projects-list",
    1,
    "Each project of the board and its nested boards, grouped by realm with each child after its parent, and the counts of what waits on the owner.",
)
.when_empty("the board holds no project");

/// The document that `flightdeck projects show` prints.
pub(crate) const PROJECTS_SHOW: Document<Prose<ProjectShow>> = Document::new(
    "flightdeck",
    "projects-show",
    1,
    "One project with its repositories, task tree, questions, decisions, answers, changes and child projects as Board sends them, and the headline that says what waits on the owner.",
);

/// A project's name: lowercase letters and digits in words joined by `-`,
/// such as `projects-plugin`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ProjectName(String);

/// Why a project's name or mount was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameError {
    /// The name is not lowercase words joined by `-`.
    Name,
    /// The mount is not `/` and lowercase words joined by `/`.
    Mount,
}

impl NameError {
    /// Returns the reason's name, for the failure's field.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Mount => "mount",
        }
    }
}

impl fmt::Display for NameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Name => {
                "a project's name is lowercase letters and digits in words joined by -, such as projects-plugin"
            }
            Self::Mount => {
                "a nested board's mount is / and lowercase words joined by /, such as /team"
            }
        })
    }
}

impl std::error::Error for NameError {}

/// Returns whether `text` is lowercase letters and digits in words joined
/// by single hyphens.
fn is_slug(text: &str) -> bool {
    !text.is_empty()
        && text.split('-').all(|word| {
            !word.is_empty()
                && word
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        })
}

impl ProjectName {
    /// Returns the name `text`, or why it is refused.
    ///
    /// # Errors
    ///
    /// Returns [`NameError::Name`] unless `text` is lowercase letters and
    /// digits in words joined by single hyphens.
    pub fn new(text: &str) -> Result<Self, NameError> {
        if is_slug(text) {
            Ok(Self(text.to_owned()))
        } else {
            Err(NameError::Name)
        }
    }

    /// Returns the name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::str::FromStr for ProjectName {
    type Err = NameError;

    fn from_str(text: &str) -> Result<Self, NameError> {
        Self::new(text)
    }
}

impl fmt::Display for ProjectName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The mount of the nested board that holds a project, such as `/team`, or
/// `/` for the board itself.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BoardMount(String);

impl BoardMount {
    /// Returns the board itself.
    #[must_use]
    pub fn root() -> Self {
        Self("/".to_owned())
    }

    /// Returns the mount `text`, or why it is refused.
    ///
    /// # Errors
    ///
    /// Returns [`NameError::Mount`] unless `text` is `/`, or `/` followed by
    /// lowercase words joined by `/`.
    pub fn new(text: &str) -> Result<Self, NameError> {
        if text == "/" {
            return Ok(Self::root());
        }
        let rest = text.strip_prefix('/').ok_or(NameError::Mount)?;
        if rest.split('/').all(is_slug) {
            Ok(Self(text.to_owned()))
        } else {
            Err(NameError::Mount)
        }
    }

    /// Returns the mount as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns the path of the project `name` in this board,
    /// `<mount>/projects/<name>.md`.
    #[must_use]
    pub fn project(&self, name: &ProjectName) -> String {
        let mount = if self.0 == "/" { "" } else { self.0.as_str() };
        format!("{mount}/projects/{}.md", name.0)
    }
}

impl std::str::FromStr for BoardMount {
    type Err = NameError;

    fn from_str(text: &str) -> Result<Self, NameError> {
        Self::new(text)
    }
}

/// Why a projects call gave no document.
#[derive(Debug, Failure)]
pub enum ProjectsError {
    /// Board does not exist or will not start.
    #[failure(
        code = BOARD_NOT_FOUND,
        hint = "install Board, or set FLIGHTDECK_BOARD_PROGRAM to its path",
        field(program = program.as_str()),
    )]
    BoardMissing {
        /// The program that flightdeck tried to start.
        program: String,
    },
    /// The Board that runs has no projects plugin.
    #[failure(
        code = NO_PLUGIN,
        hint = "upgrade Board to a release that has the projects plugin",
        field(board_code = code.as_str()),
    )]
    NoPlugin {
        /// Board's own code, such as `board::cli::usage`.
        code: String,
    },
    /// A Board call failed, outlasted its time or printed no document.
    #[failure(
        code = BOARD_FAILED,
        recovery = Recovery::Retry,
        field(command = *command, board_code = code.as_deref().map_or(FieldValue::Null, FieldValue::from)),
    )]
    BoardFailed {
        /// The Board command that failed, such as `projects show`.
        command: &'static str,
        /// Board's own code, when it printed a failure document.
        code: Option<String>,
        /// What went wrong, in Board's words when it printed a failure.
        message: String,
    },
    /// The board holds no project at this path.
    #[failure(
        code = PROJECT_NOT_FOUND,
        recovery = Recovery::Run(crumbkit::Call::new(&["projects", "list"])),
        field(path = path.as_str()),
    )]
    NotFound {
        /// The path that was asked for.
        path: String,
    },
    /// The name or mount is not one that flightdeck reads.
    #[failure(
        code = PROJECT_NAME,
        hint = "give a name that `flightdeck projects list` prints",
        field(reason = reason.name()),
    )]
    Name {
        /// Why the name or mount was refused.
        reason: NameError,
    },
    /// A button's request names something that no Board command takes.
    #[failure(
        code = ACTION_REFUSED,
        hint = "send one of the actions that the project pages send",
        field(reason = *reason),
    )]
    Action {
        /// What was wrong with the request.
        reason: &'static str,
    },
    /// A button that writes to the board, on a page served read-only.
    #[failure(
        code = READ_ONLY,
        hint = "start flightdeck open without --read-only to run this button",
        field(action = *action),
    )]
    ReadOnly {
        /// The action the button named, such as `merge`.
        action: &'static str,
    },
    /// A Merge or Remove from project sent without a confirmation id.
    #[failure(
        code = NEEDS_CONFIRMATION,
        hint = "preview the action at POST /api/projects/previews, then send it with the confirmation id that the preview returns",
        field(action = *action),
    )]
    NeedsConfirmation {
        /// The action the button named, such as `merge`.
        action: &'static str,
    },
    /// The confirmation id does not confirm this action's command line.
    #[failure(
        code = CONFIRMATION,
        hint = "preview the action again for a new confirmation id",
        field(reason = problem.name()),
    )]
    Confirmation {
        /// What is wrong with the id.
        problem: crate::runner::ConfirmationProblem,
    },
}

impl fmt::Display for ProjectsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BoardMissing { program } => write!(
                f,
                "cannot start {program}: install Board, or set FLIGHTDECK_BOARD_PROGRAM to its path"
            ),
            Self::NoPlugin { code } => write!(
                f,
                "this Board has no projects plugin ({code}): upgrade Board to a release that has it"
            ),
            Self::BoardFailed {
                command,
                code,
                message,
            } => match code {
                Some(code) => write!(f, "board {command} failed with {code}: {message}"),
                None => write!(f, "board {command} failed: {message}"),
            },
            Self::NotFound { path } => write!(f, "the board holds no project at {path}"),
            Self::Name { reason } => reason.fmt(f),
            Self::Action { reason } => write!(f, "flightdeck sends no such command: {reason}"),
            Self::ReadOnly { action } => write!(
                f,
                "this page is read-only, so flightdeck runs no {action}, which writes to the board"
            ),
            Self::NeedsConfirmation { action } => write!(
                f,
                "{action} runs only after a preview and a confirmation with the id it issued"
            ),
            Self::Confirmation { problem } => f.write_str(match problem {
                crate::runner::ConfirmationProblem::Unknown => {
                    "the confirmation id is unknown or already used"
                }
                crate::runner::ConfirmationProblem::Expired => "the confirmation id has expired",
                crate::runner::ConfirmationProblem::Mismatch => {
                    "the confirmation id was issued for another command line"
                }
            }),
        }
    }
}

impl std::error::Error for ProjectsError {}

impl ProjectsError {
    /// Returns the error of `answer` to the Board call `command`, which
    /// read `path` when it is a show.
    fn of(answer: Answer, board: &Board, command: &'static str, path: Option<&str>) -> Self {
        match answer {
            Answer::Missing => Self::BoardMissing {
                program: board.shown(),
            },
            Answer::Failed(error) => match (error.code.as_deref(), path) {
                (Some(USAGE), _) => Self::NoPlugin {
                    code: USAGE.to_owned(),
                },
                (Some(code), Some(path)) if PATH_NOT_FOUND.contains(&code) => Self::NotFound {
                    path: path.to_owned(),
                },
                _ => Self::BoardFailed {
                    command,
                    code: error.code,
                    message: error.message,
                },
            },
        }
    }
}

/// Reads the plugin's output of one Board call.
fn call<T: serde::de::DeserializeOwned>(
    board: &Board,
    query: BoardQuery,
    command: &'static str,
    path: Option<&str>,
    stop: &Cancel,
) -> Result<T, ProjectsError> {
    let budget = board.budget();
    let mut answers = board
        .run(&[query], budget, stop)
        .map_err(|_| ProjectsError::BoardMissing {
            program: board.shown(),
        })?
        .into_iter();
    read::<wire::Call<T>>(answers.next(), wire::CALL)
        .map(|report| report.data.output)
        .map_err(|answer| ProjectsError::of(answer, board, command, path))
}

/// Returns `count` and the word `one`, or its plural `many` when `count`
/// is not 1, such as `2 questions`.
fn counted(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

/// Joins `parts` as English does: `a`, `a and b`, `a, b and c`.
fn joined(parts: &[String]) -> String {
    match parts {
        [] => String::new(),
        [only] => only.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// One project, as a row of the Projects page's realm cards.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ProjectRow {
    /// The project's name.
    pub name: String,
    /// The project record's path.
    pub path: String,
    /// What the project is for.
    pub title: String,
    /// the owner's intent.
    pub status: Status,
    /// Why the project is paused or dropped, or null.
    pub paused_reason: Option<String>,
    /// The mount of the board that holds it, `/` for the board itself.
    pub board: String,
    /// The realm's path, which heads the project's card.
    pub realm: String,
    /// The enclosing project's path, or null.
    pub parent: Option<String>,
    /// How far below the realm the row sits: 0 for the realm itself.
    pub depth: usize,
    /// The remotes of the repositories the project changes, such as
    /// `crumbkit/board`.
    pub repositories: Vec<String>,
    /// The open tasks.
    pub open_tasks: usize,
    /// The done tasks.
    pub done_tasks: usize,
    /// The questions waiting on the owner.
    pub questions: usize,
    /// The open changes, or null until changes name their project.
    pub changes: Option<usize>,
    /// The open changes ready to land, or null.
    pub landing: Option<usize>,
    /// When something in the project last changed, or null.
    pub last_activity: Option<String>,
}

impl Row for ProjectRow {
    const COLUMNS: &'static [&'static str] = &[
        "name",
        "status",
        "open_tasks",
        "questions",
        "changes",
        "title",
    ];
    const LONG_COLUMNS: &'static [&'static str] = &["board", "realm", "depth", "last_activity"];
    // A person copies the name into `flightdeck projects show`.
    const UNCUT_COLUMNS: &'static [&'static str] = &["name"];
}

/// The counts of the Projects page's headline and filters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ListSummary {
    /// The number of projects.
    pub projects: usize,
    /// The projects with a question for the owner or a change ready to land.
    pub waiting: usize,
    /// The questions waiting on the owner across every project.
    pub questions: usize,
    /// The changes ready to land across every project, or null when Board
    /// lists no project's changes.
    pub landing: Option<usize>,
    /// The number of projects of each status.
    pub statuses: BTreeMap<String, usize>,
    /// The mount of each board that holds a project, `/` first.
    pub boards: Vec<String>,
    /// The sentence that says what waits on the owner, such as `3 projects wait
    /// on you: 5 questions to answer and 1 change ready to land`.
    pub headline: String,
}

impl fmt::Display for ListSummary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.headline)
    }
}

/// The document of the Projects page and the rail's count.
#[derive(Clone, Debug)]
pub struct ProjectsList {
    /// One row per project, by realm, each child after its parent.
    pub rows: Vec<ProjectRow>,
    /// The counts.
    pub summary: ListSummary,
}

impl ProjectsList {
    /// Returns the list as the listing that `flightdeck projects list`
    /// prints.
    #[must_use]
    pub fn listing(self) -> Listing<ProjectRow, ListSummary> {
        let total = self.rows.len();
        Listing::new(self.rows, total)
            .described("projects")
            .singular("project")
            .summary(self.summary)
    }

    /// Returns the list as the JSON that `flightdeck projects list --json
    /// --full` prints, which the page's route sends.
    #[must_use]
    pub fn to_json(&self) -> Vec<u8> {
        /// The listing's document with every field.
        #[derive(Serialize)]
        struct Whole<'a> {
            schema: &'static str,
            data: &'a [ProjectRow],
            total: usize,
            truncated: bool,
            summary: &'a ListSummary,
        }
        // serde_json fails only on a map key that is not a string, and the
        // document's keys are all strings.
        serde_json::to_vec(&Whole {
            schema: "flightdeck/projects-list/v1",
            data: &self.rows,
            total: self.rows.len(),
            truncated: false,
            summary: &self.summary,
        })
        .unwrap_or_default()
    }
}

/// Returns the remote of the repository record `path`, such as
/// `crumbkit/board` for `/repositories/crumbkit/board`.
fn remote_of(path: &str) -> String {
    path.strip_prefix("/repositories/")
        .unwrap_or(path)
        .to_owned()
}

/// Returns the list's headline from its counts.
fn list_headline(waiting: usize, questions: usize, landing: Option<usize>) -> String {
    let mut parts = Vec::new();
    if questions > 0 {
        parts.push(counted(
            questions,
            "question to answer",
            "questions to answer",
        ));
    }
    if let Some(landing) = landing.filter(|&landing| landing > 0) {
        parts.push(counted(
            landing,
            "change ready to land",
            "changes ready to land",
        ));
    }
    match waiting {
        0 => "No project waits on you".to_owned(),
        1 => format!("1 project waits on you: {}", joined(&parts)),
        _ => format!("{waiting} projects wait on you: {}", joined(&parts)),
    }
}

/// Puts `listed` in the order of the Projects page: realms by path, and
/// below each project its children, the most recently active first, each
/// with its depth below the realm. A project whose parent is not listed
/// sits at the top of its own realm's card.
fn ordered(listed: Vec<wire::Listed>) -> Vec<ProjectRow> {
    let paths: std::collections::BTreeSet<String> =
        listed.iter().map(|project| project.path.clone()).collect();
    let mut children: BTreeMap<Option<String>, Vec<wire::Listed>> = BTreeMap::new();
    for project in listed {
        let parent = project
            .parent
            .clone()
            .filter(|parent| paths.contains(parent));
        children.entry(parent).or_default().push(project);
    }
    for siblings in children.values_mut() {
        // The most recent activity first; a timestamp sorts as text.
        siblings.sort_by(|a, b| {
            b.last_activity
                .cmp(&a.last_activity)
                .then_with(|| a.path.cmp(&b.path))
        });
    }
    let mut roots = children.remove(&None).unwrap_or_default();
    roots.sort_by(|a, b| a.realm.cmp(&b.realm).then_with(|| a.path.cmp(&b.path)));
    let mut rows = Vec::new();
    let mut stack: Vec<(wire::Listed, usize)> =
        roots.into_iter().rev().map(|root| (root, 0)).collect();
    while let Some((project, depth)) = stack.pop() {
        if let Some(below) = children.remove(&Some(project.path.clone())) {
            stack.extend(below.into_iter().rev().map(|child| (child, depth + 1)));
        }
        rows.push(ProjectRow {
            name: project.name,
            path: project.path,
            title: project.title,
            status: project.status,
            paused_reason: project.paused_reason,
            board: project.board,
            realm: project.realm,
            parent: project.parent,
            depth,
            repositories: project.repos.iter().map(|repo| remote_of(repo)).collect(),
            open_tasks: project.counts.tasks_open,
            done_tasks: project.counts.tasks_done,
            questions: project.counts.questions.unwrap_or_default(),
            changes: project.counts.changes.map(|changes| changes.open),
            landing: project.counts.changes.map(|changes| changes.landing),
            last_activity: project.last_activity,
        });
    }
    rows
}

/// Lists every project of the board and its nested boards.
///
/// # Errors
///
/// Returns [`ProjectsError::BoardMissing`] when Board will not start,
/// [`ProjectsError::NoPlugin`] when it has no projects plugin, and
/// [`ProjectsError::BoardFailed`] when its call fails.
pub fn list(board: &Board, stop: &Cancel) -> Result<ProjectsList, ProjectsError> {
    let output: wire::List = call(board, BoardQuery::Projects, "projects list", None, stop)?;
    let rows = ordered(output.projects);
    let waiting = rows
        .iter()
        .filter(|row| row.questions > 0 || row.landing.is_some_and(|landing| landing > 0))
        .count();
    let questions = rows.iter().map(|row| row.questions).sum();
    let landing = rows
        .iter()
        .filter_map(|row| row.landing)
        .reduce(|total, landing| total + landing);
    let mut statuses = BTreeMap::new();
    for row in &rows {
        *statuses.entry(row.status.word().to_owned()).or_insert(0) += 1;
    }
    let mut boards: Vec<String> = rows.iter().map(|row| row.board.clone()).collect();
    boards.sort_by(|a, b| (a != "/").cmp(&(b != "/")).then_with(|| a.cmp(b)));
    boards.dedup();
    Ok(ProjectsList {
        summary: ListSummary {
            projects: rows.len(),
            waiting,
            questions,
            landing,
            statuses,
            boards,
            headline: list_headline(waiting, questions, landing),
        },
        rows,
    })
}

/// One repository of the shown project, with the count of its open
/// changes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct RepositoryState {
    /// The repository as Board sent it.
    #[serde(flatten)]
    pub repository: Repository,
    /// The open changes that name the project and this repository, or null
    /// until changes name their project.
    pub open_changes: Option<usize>,
}

/// The document of the One project page and its section pages.
#[derive(Clone, Debug, Serialize, JsonSchema)]
pub struct ProjectShow {
    /// The project.
    pub project: Project,
    /// The sentence that says what waits on the owner, such as `board has 2
    /// questions for you, 1 change ready to land and 14 open tasks`.
    pub headline: String,
    /// The repositories the project changes.
    pub repos: Section<RepositoryState>,
    /// The child projects.
    pub children: Section<Child>,
    /// Every task of the project's task trees, in tree order.
    pub tasks: Section<Task>,
    /// The questions waiting on the owner, the oldest first.
    pub questions: Section<Question>,
    /// The decisions in the project's folder, the newest first.
    pub decisions: Section<Decision>,
    /// The answers in the project's folder, the newest first.
    pub answers: Section<Answered>,
    /// The folder's other records.
    pub records: Section<Member>,
    /// The changes that name the project.
    pub changes: Section<Change>,
    /// The evals that name the project.
    pub evals: Section<Value>,
    /// The workspaces that build the project.
    pub workspaces: Section<Value>,
    /// Board's counts.
    pub counts: ShowCounts,
    /// When something in the project last changed, or null.
    pub last_activity: Option<String>,
}

impl ProjectShow {
    /// Returns the project as the JSON that `flightdeck projects show
    /// --json` prints, which the page's route sends.
    #[must_use]
    pub fn to_json(&self) -> Vec<u8> {
        /// The prose document, with no failures.
        #[derive(Serialize)]
        struct Whole<'a> {
            schema: &'static str,
            data: &'a ProjectShow,
            failures: [(); 0],
        }
        // serde_json fails only on a map key that is not a string, and the
        // document's keys are all strings.
        serde_json::to_vec(&Whole {
            schema: "flightdeck/projects-show/v1",
            data: self,
            failures: [],
        })
        .unwrap_or_default()
    }
}

/// Returns the shown project's headline: its questions for the owner, its
/// changes ready to land and its open tasks, and whether Board can list its
/// changes, all from Board's counts.
#[must_use]
pub fn show_headline(name: &str, counts: &ShowCounts) -> String {
    let mut parts = Vec::new();
    if counts.questions > 0 {
        parts.push(counted(
            counts.questions,
            "question for you",
            "questions for you",
        ));
    }
    if let Some(landing) = counts
        .changes
        .map(|changes| changes.landing)
        .filter(|&n| n > 0)
    {
        parts.push(counted(
            landing,
            "change ready to land",
            "changes ready to land",
        ));
    }
    parts.push(counted(counts.tasks_open, "open task", "open tasks"));
    let mut headline = format!("{name} has {}", joined(&parts));
    if counts.changes.is_none() {
        headline.push_str("; Board cannot list its changes yet");
    }
    headline
}

/// Writes one line per item of `section` with `line`, or the line that
/// says why Board could not fill it.
fn section_lines<T>(
    f: &mut fmt::Formatter<'_>,
    heading: &str,
    section: &Section<T>,
    line: impl Fn(&T) -> String,
) -> fmt::Result {
    match section {
        Section::Unavailable { unavailable } => {
            writeln!(f, "{heading}: not available ({unavailable})")
        }
        Section::Items(items) if items.is_empty() => writeln!(f, "{heading}: none"),
        Section::Items(items) => {
            writeln!(f, "{heading}: {}", items.len())?;
            for item in items {
                writeln!(f, "  {}", line(item))?;
            }
            Ok(())
        }
    }
}

impl fmt::Display for ProjectShow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{} ({})", self.project.title, self.project.path)?;
        writeln!(f, "{}", self.headline)?;
        writeln!(f, "status: {}", self.project.status.word())?;
        section_lines(f, "repositories", &self.repos, |repo| {
            let place = repo.repository.mounts.first().map_or_else(
                || "no checkout on this Mac".to_owned(),
                |mount| format!("mounted at {}", mount.path),
            );
            format!("{}: {place}", repo.repository.remote)
        })?;
        section_lines(f, "questions", &self.questions, |question| {
            format!("{} ({})", question.question, question.path)
        })?;
        section_lines(f, "changes", &self.changes, |change| {
            format!("{} [{}] ({})", change.title, change.phase, change.path)
        })?;
        section_lines(f, "tasks", &self.tasks, |task| {
            let indent = "  ".repeat(task.depth);
            if task.missing {
                format!("{indent}not readable: {} (missing)", task.path)
            } else {
                format!(
                    "{indent}{} [{}]",
                    task.title.as_deref().unwrap_or(&task.path),
                    task.status.as_deref().unwrap_or("unknown")
                )
            }
        })?;
        section_lines(f, "children", &self.children, |child| {
            format!("{} [{}] ({})", child.title, child.status.word(), child.path)
        })?;
        section_lines(f, "decisions", &self.decisions, |decision| {
            decision.decision.clone()
        })?;
        section_lines(f, "evals", &self.evals, |_| "an eval".to_owned())?;
        section_lines(f, "workspaces", &self.workspaces, |_| {
            "a workspace".to_owned()
        })
    }
}

/// Shows the project `name` of the board at `mount`.
///
/// # Errors
///
/// Returns [`ProjectsError::BoardMissing`] when Board will not start,
/// [`ProjectsError::NoPlugin`] when it has no projects plugin,
/// [`ProjectsError::NotFound`] when the board holds no such project, and
/// [`ProjectsError::BoardFailed`] when its call fails.
pub fn show(
    board: &Board,
    mount: &BoardMount,
    name: &ProjectName,
    stop: &Cancel,
) -> Result<ProjectShow, ProjectsError> {
    let path = mount.project(name);
    let query = BoardQuery::Project(BoardPath::new(&path).ok_or(ProjectsError::Name {
        reason: NameError::Name,
    })?);
    let output: wire::Show = call(board, query, "projects show", Some(&path), stop)?;
    let counts = ShowCounts::from(output.counts);
    let open_changes = |repository: &str| {
        output.changes.items().map(|changes| {
            changes
                .iter()
                .filter(|change| change.repository == repository && change.phase != "done")
                .count()
        })
    };
    let repos = output.repos.map(|repository| {
        let repository = Repository::from(repository);
        RepositoryState {
            open_changes: open_changes(&repository.path),
            repository,
        }
    });
    Ok(ProjectShow {
        headline: show_headline(&output.project.name, &counts),
        project: output.project,
        repos,
        children: output.children,
        tasks: output.tasks.map(Task::from),
        questions: output.questions,
        decisions: output.decisions.map(Decision::from),
        answers: output.answers,
        records: output.records.map(Member::from),
        changes: output.changes,
        evals: output.evals,
        workspaces: output.workspaces,
        counts,
        last_activity: output.last_activity,
    })
}
