//! The documents of the projects plugin that flightdeck reads: `board
//! projects list --json` and `board projects show --path <path> --json`.
//! Board wraps each in a `board/call-report/v2`, whose `data.output` holds
//! the plugin's answer. No struct denies unknown fields, so a field that
//! Board adds later is ignored.
//!
//! The structs named `Board...` read a part of Board's reply that differs
//! from the part of flightdeck's own document that carries it, and each
//! turns into that part: a field Board prints as null where the document
//! holds a value, a field Board names differently, or an actor, which the
//! document holds as a name. The contract tests in
//! `tests/board_contract.rs` check these against a real Board build.
//!
//! Version 1 of flightdeck's documents has fields for a project's changes,
//! evals, workspaces and mounts, for a task's summary and for the work that
//! a question blocks in words, which flightdeck reads from no Board. Each stays in the document as null, empty or
//! unavailable, until a version 2 drops it.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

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

/// The counts of changes that name a project, which flightdeck never reads.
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
    /// The questions waiting in the project's folder, or null when Board's
    /// plans plugin cannot answer.
    #[serde(default)]
    pub(super) questions: Option<usize>,
}

/// One row of `projects.list`.
#[derive(Clone, Debug, Deserialize)]
pub(super) struct Listed {
    pub(super) path: String,
    pub(super) name: String,
    pub(super) title: String,
    pub(super) status: Status,
    #[serde(default, alias = "reason")]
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
    // Board names the field `reason`; flightdeck's document keeps
    // `paused_reason`.
    #[serde(default, alias = "reason")]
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
        /// Board's code, such as `plans::open::timeout`.
        unavailable: String,
    },
}

/// The code of a section that Board's reply left out, which flightdeck
/// reads as unavailable so the page still shows it, and of the sections of
/// changes, evals and workspaces, which flightdeck reads from no reply.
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

    /// Returns the section with each item turned by `turn`.
    pub(super) fn map<U>(self, turn: impl FnMut(T) -> U) -> Section<U> {
        match self {
            Self::Items(items) => Section::Items(items.into_iter().map(turn).collect()),
            Self::Unavailable { unavailable } => Section::Unavailable { unavailable },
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
    /// Always empty: flightdeck reads no mount.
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
    /// The name of the person, or else the agent, program or session, that
    /// holds the task, or null.
    #[serde(default)]
    pub claimed_by: Option<String>,
    /// When the task is due, or null.
    #[serde(default)]
    pub due: Option<String>,
    /// Always null: flightdeck reads no summary.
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
    /// The plan revision of a change that choosing the option approves,
    /// such as `/changes/x/plans/r1.md`, or null when it approves none.
    #[serde(default)]
    pub approves: Option<String>,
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
    /// Always null: flightdeck reads only what the question `blocks`.
    #[serde(default)]
    pub blocked_work: Option<String>,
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
    /// The name of the person, or else the agent, program or session, that
    /// decided, or null.
    #[serde(default)]
    pub by: Option<String>,
}

/// One answer in the project's folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Answered {
    /// The answer's path.
    pub path: String,
    /// The question it answers, or `question not found` when Board finds no
    /// record for it.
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
    /// The task the change carries out, or null.
    #[serde(default)]
    pub task: Option<String>,
}

/// A repository as Board prints it: its remote is null, with the
/// reference's `code`, when Board cannot read the repository record.
#[derive(Clone, Debug, Deserialize)]
pub(super) struct BoardRepository {
    path: String,
    #[serde(default)]
    remote: Option<String>,
}

impl From<BoardRepository> for Repository {
    fn from(repository: BoardRepository) -> Self {
        let remote = repository
            .remote
            .unwrap_or_else(|| super::remote_of(&repository.path));
        Self {
            path: repository.path,
            remote,
            mounts: Vec::new(),
        }
    }
}

/// Who did something, as Board prints it: an object that names at least one
/// of a person, an agent, a program and a session. Flightdeck shows the
/// first of them in that order.
#[derive(Clone, Debug, Deserialize)]
#[serde(try_from = "ActorFields")]
pub(super) struct Actor(String);

/// The fields of an [`Actor`].
#[derive(Deserialize)]
struct ActorFields {
    #[serde(default)]
    person: Option<String>,
    #[serde(default)]
    agent: Option<String>,
    #[serde(default)]
    program: Option<String>,
    #[serde(default)]
    session: Option<String>,
}

impl TryFrom<ActorFields> for Actor {
    type Error = &'static str;

    fn try_from(fields: ActorFields) -> Result<Self, Self::Error> {
        fields
            .person
            .or(fields.agent)
            .or(fields.program)
            .or(fields.session)
            .map(Self)
            .ok_or("an actor names no person, agent, program or session")
    }
}

/// A task as Board prints it: a root that cannot be read has the `code` of
/// why, and nulls elsewhere.
#[derive(Clone, Debug, Deserialize)]
pub(super) struct BoardTask {
    path: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    parent: Option<String>,
    #[serde(default)]
    depth: usize,
    #[serde(default)]
    code: Option<String>,
    #[serde(default)]
    claimed_by: Option<Actor>,
    #[serde(default)]
    due: Option<String>,
}

impl From<BoardTask> for Task {
    fn from(task: BoardTask) -> Self {
        Self {
            missing: task.code.is_some(),
            path: task.path,
            title: task.title,
            status: task.status,
            parent: task.parent,
            depth: task.depth,
            claimed_by: task.claimed_by.map(|Actor(name)| name),
            due: task.due,
            summary: None,
        }
    }
}

/// A decision as Board prints it, whose text and time are null when the
/// record holds none.
#[derive(Clone, Debug, Deserialize)]
pub(super) struct BoardDecision {
    path: String,
    #[serde(default)]
    decision: Option<String>,
    #[serde(default)]
    decided: Option<String>,
    #[serde(default)]
    by: Option<Actor>,
}

impl From<BoardDecision> for Decision {
    fn from(decision: BoardDecision) -> Self {
        Self {
            path: decision.path,
            decision: decision.decision.unwrap_or_default(),
            decided: decision.decided.unwrap_or_default(),
            by: decision.by.map(|Actor(name)| name),
        }
    }
}

/// What flightdeck says in place of a question that Board finds no record
/// for.
const QUESTION_NOT_FOUND: &str = "question not found";

/// An answer as Board prints it, whose question is null when Board finds no
/// record for it.
#[derive(Clone, Debug, Deserialize)]
pub(super) struct BoardAnswer {
    path: String,
    #[serde(default)]
    question: Option<String>,
    #[serde(default)]
    option: Option<String>,
    #[serde(default)]
    text: Option<String>,
    answered: String,
}

impl From<BoardAnswer> for Answered {
    fn from(answer: BoardAnswer) -> Self {
        Self {
            path: answer.path,
            question: answer
                .question
                .unwrap_or_else(|| QUESTION_NOT_FOUND.to_owned()),
            option: answer.option,
            text: answer.text,
            answered: answer.answered,
        }
    }
}

/// The type flightdeck gives a Markdown file in a project's folder that is
/// no record, which Board prints with a null type.
const FILE: &str = "file";

/// A record in the project's folder as Board prints it, with a null type
/// for Markdown that is no record.
#[derive(Clone, Debug, Deserialize)]
pub(super) struct BoardMember {
    path: String,
    #[serde(default, rename = "type")]
    record_type: Option<String>,
}

impl From<BoardMember> for Member {
    fn from(member: BoardMember) -> Self {
        Self {
            path: member.path,
            record_type: member.record_type.unwrap_or_else(|| FILE.to_owned()),
        }
    }
}

/// The counts of `projects.show` as Board prints them: the task counts are
/// null when the tasks section is unavailable, and the question count when
/// the questions section is.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub(super) struct BoardShowCounts {
    #[serde(default)]
    tasks_open: Option<usize>,
    #[serde(default)]
    tasks_done: Option<usize>,
    #[serde(default)]
    questions: Option<usize>,
    #[serde(default)]
    decisions: usize,
}

impl From<BoardShowCounts> for ShowCounts {
    fn from(counts: BoardShowCounts) -> Self {
        Self {
            tasks_open: counts.tasks_open.unwrap_or_default(),
            tasks_done: counts.tasks_done.unwrap_or_default(),
            questions: counts.questions.unwrap_or_default(),
            decisions: counts.decisions,
            changes: None,
        }
    }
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
    /// Always null: flightdeck reads no change counts.
    #[serde(default)]
    pub changes: Option<ChangeCounts>,
}

/// The output of `projects.show`.
#[derive(Clone, Debug, Deserialize)]
pub(super) struct Show {
    pub(super) project: Project,
    #[serde(default, rename = "repositories")]
    pub(super) repos: Section<BoardRepository>,
    #[serde(default)]
    pub(super) children: Section<Child>,
    #[serde(default)]
    pub(super) tasks: Section<BoardTask>,
    #[serde(default)]
    pub(super) questions: Section<Question>,
    #[serde(default)]
    pub(super) decisions: Section<BoardDecision>,
    #[serde(default)]
    pub(super) answers: Section<BoardAnswer>,
    #[serde(default)]
    pub(super) records: Section<BoardMember>,
    #[serde(default)]
    pub(super) counts: BoardShowCounts,
    #[serde(default)]
    pub(super) last_activity: Option<String>,
}
