//! The documents of the projects plugin that flightdeck reads: `board
//! projects list --json` and `board projects show --path <path> --json`.
//! Board wraps each in a `board/call-report/v2`, whose `data.output` holds
//! the plugin's answer. No struct denies unknown fields, so a field that
//! Board adds later is ignored.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The schema id of the report of a plugin's call.
pub(super) const CALL: &str = "board/call-report/v2";

/// A plugin call's report: the capability's output.
#[derive(Deserialize)]
pub(super) struct Call<T> {
    pub(super) data: CallData<T>,
}

/// The part of a call's report that holds the output.
#[derive(Deserialize)]
pub(super) struct CallData<T> {
    pub(super) output: T,
}

/// The output of `projects.list`.
#[derive(Deserialize)]
pub(super) struct List {
    pub(super) projects: Vec<Listed>,
}

/// A project's status: the owner's intent, which Board never computes.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Work goes on.
    Active,
    /// Work waits, for the reason the record gives.
    Paused,
    /// The project reached its outcome.
    Done,
    /// The project stopped, for the reason the record gives.
    Dropped,
}

impl Status {
    /// Returns the status as a word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Paused => "paused",
            Self::Done => "done",
            Self::Dropped => "dropped",
        }
    }
}

/// The counts of changes that name a project.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ChangeCounts {
    /// The changes not yet merged.
    pub open: usize,
    /// The open changes whose every gate passes, so they are ready to land.
    pub landing: usize,
}

/// The counts that Board derives for a project.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub(super) struct Counts {
    #[serde(default)]
    pub(super) tasks_open: usize,
    #[serde(default)]
    pub(super) tasks_done: usize,
    #[serde(default)]
    pub(super) questions: usize,
    /// The change counts, or `None` until changes name their project.
    #[serde(default)]
    pub(super) changes: Option<ChangeCounts>,
}

/// One row of `projects.list`.
#[derive(Clone, Debug, Deserialize)]
pub(super) struct Listed {
    pub(super) path: String,
    pub(super) name: String,
    pub(super) title: String,
    pub(super) status: Status,
    #[serde(default)]
    pub(super) paused_reason: Option<String>,
    pub(super) board: String,
    pub(super) realm: String,
    #[serde(default)]
    pub(super) parent: Option<String>,
    #[serde(default)]
    pub(super) repos: Vec<String>,
    #[serde(default)]
    pub(super) counts: Counts,
    #[serde(default)]
    pub(super) last_activity: Option<String>,
}

/// A project that the shown project names, such as an ancestor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Named {
    /// The project record's path.
    pub path: String,
    /// The project's name, the last part of its path without `.md`.
    pub name: String,
    /// The project's title.
    #[serde(default)]
    pub title: Option<String>,
}

/// The `project` part of `projects.show`: the stored fields plus what
/// Board derives from the path and the `parent` chain.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Project {
    /// The project record's path, such as `/projects/board.md`.
    pub path: String,
    /// The project's name.
    pub name: String,
    /// What the project is for, in one line.
    pub title: String,
    /// the owner's intent.
    pub status: Status,
    /// Why the project is paused or dropped, or null.
    #[serde(default)]
    pub paused_reason: Option<String>,
    /// The enclosing project's path, or null for a realm.
    #[serde(default)]
    pub parent: Option<String>,
    /// The mount of the board that holds the project, `/` for the board
    /// itself.
    pub board: String,
    /// The realm's path: the root of the `parent` chain.
    pub realm: String,
    /// The enclosing projects, the realm first.
    #[serde(default)]
    pub ancestors: Vec<Named>,
    /// The record's body, the brief and its steps, or null when Board sends
    /// none.
    #[serde(default)]
    pub body: Option<String>,
}

/// A section of `projects.show`: its items, or the code of why Board could
/// not fill it, as `{"unavailable": "<code>"}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Section<T> {
    /// Board filled the section.
    Items(Vec<T>),
    /// Board could not fill the section, for the reason the code names.
    Unavailable {
        /// Board's code, such as `projects::changes::unlinked`.
        unavailable: String,
    },
}

/// The code of a section that Board's reply left out, which flightdeck
/// reads as unavailable so the page still shows it.
pub const SECTION_MISSING: &str = "flightdeck::projects::section_missing";

impl<T> Default for Section<T> {
    fn default() -> Self {
        Self::Unavailable {
            unavailable: SECTION_MISSING.to_owned(),
        }
    }
}

impl<T> Section<T> {
    /// Returns the items, or `None` when the section is unavailable.
    #[must_use]
    pub fn items(&self) -> Option<&[T]> {
        match self {
            Self::Items(items) => Some(items),
            Self::Unavailable { .. } => None,
        }
    }

    /// Returns Board's code of an unavailable section, or `None`.
    #[must_use]
    pub fn unavailable(&self) -> Option<&str> {
        match self {
            Self::Items(_) => None,
            Self::Unavailable { unavailable } => Some(unavailable),
        }
    }
}

/// One mount in this board that names a repository.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Mount {
    /// The mount's path, such as `/repos/board`.
    pub path: String,
    /// The directory of the clone on this machine, or null.
    #[serde(default)]
    pub checkout: Option<String>,
    /// The ref the mount follows, such as `origin/main`, or null.
    #[serde(default)]
    pub follow: Option<String>,
}

/// One repository that the project changes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Repository {
    /// The repository record's path, such as
    /// `/repositories/crumbkit/board`.
    pub path: String,
    /// The repository's remote, such as `crumbkit/board`.
    pub remote: String,
    /// The mounts in this board that name it, none when this machine has no
    /// checkout.
    #[serde(default)]
    pub mounts: Vec<Mount>,
}

/// One child project.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Child {
    /// The child's path.
    pub path: String,
    /// The child's name, or null when Board sends none.
    #[serde(default)]
    pub name: Option<String>,
    /// The child's title.
    pub title: String,
    /// The child's status.
    pub status: Status,
    /// The child's open tasks, or null.
    #[serde(default)]
    pub tasks_open: Option<usize>,
    /// The child's questions waiting on the owner, or null.
    #[serde(default)]
    pub questions: Option<usize>,
}

/// One task of the project's task trees, in tree order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Task {
    /// The task's path, which keeps its mount, such as
    /// `/repos/notes-personal/tasks/x.md`.
    pub path: String,
    /// The task's title, or null when it cannot be read.
    #[serde(default)]
    pub title: Option<String>,
    /// The task's status, such as `open`, `claimed`, `blocked` or `done`,
    /// or null when it cannot be read.
    #[serde(default)]
    pub status: Option<String>,
    /// The parent task's path, or null for a root task.
    #[serde(default)]
    pub parent: Option<String>,
    /// How deep the task sits: 0 for a root task.
    #[serde(default)]
    pub depth: usize,
    /// Whether the project lists the task and no mount reaches it.
    #[serde(default)]
    pub missing: bool,
    /// Who holds the task, or null.
    #[serde(default)]
    pub claimed_by: Option<String>,
    /// When the task is due, or null.
    #[serde(default)]
    pub due: Option<String>,
    /// The first line of the task's body, or null.
    #[serde(default)]
    pub summary: Option<String>,
}

/// One option of a question.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Choice {
    /// The option's id, which `board plans answer --option` takes.
    pub id: String,
    /// What the option says.
    pub text: String,
}

/// One question waiting on the owner.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Question {
    /// The question's path.
    pub path: String,
    /// The question.
    pub question: String,
    /// When it was asked.
    pub asked: String,
    /// The record it blocks, or null.
    #[serde(default)]
    pub blocks: Option<String>,
    /// The session that asked it, or null.
    #[serde(default)]
    pub session: Option<String>,
    /// The options, in their order.
    #[serde(default)]
    pub options: Vec<Choice>,
    /// The id of the recommended option, or null.
    #[serde(default)]
    pub recommendation: Option<String>,
    /// Why, or null.
    #[serde(default)]
    pub why: Option<String>,
}

/// One decision in the project's folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Decision {
    /// The decision's path.
    pub path: String,
    /// What was decided.
    pub decision: String,
    /// When.
    pub decided: String,
    /// Who decided, such as `owner`, or null.
    #[serde(default)]
    pub by: Option<String>,
}

/// One answer in the project's folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Answered {
    /// The answer's path.
    pub path: String,
    /// The question it answers.
    pub question: String,
    /// The chosen option's id, or null.
    #[serde(default)]
    pub option: Option<String>,
    /// The chosen option's text or the owner's words.
    #[serde(default)]
    pub text: Option<String>,
    /// When it was answered.
    pub answered: String,
}

/// Another record in the project's folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Member {
    /// The record's path.
    pub path: String,
    /// The record's type.
    #[serde(rename = "type")]
    pub record_type: String,
}

/// One change that names the project.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Change {
    /// The change's path.
    pub path: String,
    /// The change's title.
    pub title: String,
    /// The change's phase, such as `plan`, `build`, `review`, `land` or
    /// `done`.
    pub phase: String,
    /// The repository record's path.
    pub repository: String,
    /// The pull request's number, or null.
    #[serde(default)]
    pub pull_request: Option<u64>,
    /// The first check that `changes next` finds missing, or null when
    /// nothing is missing.
    #[serde(default)]
    pub waits_on: Option<String>,
    /// Whether that check waits on the owner.
    #[serde(default)]
    pub owner: bool,
    /// The mxv workspace that builds it, or null.
    #[serde(default)]
    pub workspace: Option<String>,
    /// When the change last moved.
    #[serde(default)]
    pub touched: Option<String>,
}

/// The counts in `projects.show`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ShowCounts {
    /// The open tasks.
    #[serde(default)]
    pub tasks_open: usize,
    /// The done tasks.
    #[serde(default)]
    pub tasks_done: usize,
    /// The questions waiting on the owner.
    #[serde(default)]
    pub questions: usize,
    /// The decisions.
    #[serde(default)]
    pub decisions: usize,
    /// The change counts, or null until changes name their project.
    #[serde(default)]
    pub changes: Option<ChangeCounts>,
}

/// The output of `projects.show`.
#[derive(Clone, Debug, Deserialize)]
pub(super) struct Show {
    pub(super) project: Project,
    #[serde(default)]
    pub(super) repos: Section<Repository>,
    #[serde(default)]
    pub(super) children: Section<Child>,
    #[serde(default)]
    pub(super) tasks: Section<Task>,
    #[serde(default)]
    pub(super) questions: Section<Question>,
    #[serde(default)]
    pub(super) decisions: Section<Decision>,
    #[serde(default)]
    pub(super) answers: Section<Answered>,
    #[serde(default)]
    pub(super) records: Section<Member>,
    #[serde(default)]
    pub(super) changes: Section<Change>,
    #[serde(default)]
    pub(super) evals: Section<Value>,
    #[serde(default)]
    pub(super) workspaces: Section<Value>,
    #[serde(default)]
    pub(super) counts: ShowCounts,
    #[serde(default)]
    pub(super) last_activity: Option<String>,
}
