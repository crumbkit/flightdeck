//! The types of `flightdeck projects list`: one row per project in the
//! Projects page's order, the counts of its headline, and the listing and
//! JSON that the command and the page's route print.

use std::collections::BTreeMap;
use std::fmt;

use crumbkit::{Listing, Page, Row};
use crumbkit_process::Cancel;
use schemars::JsonSchema;
use serde::Serialize;

use super::{Board, ProjectsError, Status, call, counted, remote_of, wire};
use crate::screen::{self, PAGE};
use crate::spawn::BoardQuery;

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
    /// Always null: flightdeck reads no change counts.
    pub changes: Option<usize>,
    /// Always null, as `changes` is.
    pub landing: Option<usize>,
    /// When something in the project last changed, or null.
    pub last_activity: Option<String>,
}

impl Row for ProjectRow {
    // `changes` is always null, and a reader of `projects-list/v1` without
    // `--full` still finds it, because its released shape requires it.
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
    /// The projects with a question for the owner.
    pub waiting: usize,
    /// The questions waiting on the owner across every project.
    pub questions: usize,
    /// Always null: flightdeck reads no change counts.
    pub landing: Option<usize>,
    /// The number of projects of each status.
    pub statuses: BTreeMap<String, usize>,
    /// The mount of each board that holds a project, `/` first.
    pub boards: Vec<String>,
    /// The sentence that says what waits on the owner, such as `3 projects wait
    /// on you: 5 questions to answer`.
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
    /// prints with `page`, in JSON when `json` is true. Text without
    /// `--limit` or `--all` fits one screen in the page's order, because a
    /// project holds no problem to put first.
    #[must_use]
    pub fn listing(self, page: &Page<PAGE>, json: bool) -> Listing<ProjectRow, ListSummary> {
        screen::shown(self.rows, page, json, |_| false)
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

/// Returns the list's headline from its counts.
fn list_headline(waiting: usize, questions: usize) -> String {
    let questions = counted(questions, "question to answer", "questions to answer");
    match waiting {
        0 => "No project waits on you".to_owned(),
        1 => format!("1 project waits on you: {questions}"),
        _ => format!("{waiting} projects wait on you: {questions}"),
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
            changes: None,
            landing: None,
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
    let waiting = rows.iter().filter(|row| row.questions > 0).count();
    let questions = rows.iter().map(|row| row.questions).sum();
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
            landing: None,
            statuses,
            boards,
            headline: list_headline(waiting, questions),
        },
        rows,
    })
}
