//! The project pages' buttons. Each button sends one [`Action`], and
//! [`act`] turns it into the one Board command that the button's title names,
//! runs it, and answers with what Board printed. Board writes and commits
//! whatever the command changes; flightdeck writes nothing.
//!
//! Remove from project runs only with a confirmation id. The server's
//! preview route issues one for the action's argv, which
//! [`Action::guarded`] returns, and the action route runs the action only
//! when its `confirmation` names that id, as the runner's preview and
//! confirmation do for a destructive command.

use crumbkit_process::Cancel;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::ProjectsError;
use crate::spawn::{
    self, BoardPath, BoardWrite, Exit, Finished, OptionId, SpawnError, Stdout, Words,
};
use crate::workflows::Board;

/// One button's request, as the page sends it to `POST
/// /api/projects/actions`.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    /// Answer a question with an option and the owner's words.
    Answer {
        /// The question's path.
        question: String,
        /// The chosen option's id.
        option: String,
        /// the owner's words, kept with the answer.
        #[serde(default)]
        words: Option<String>,
    },
    /// Remove a task that no mount reaches from the project.
    RemoveTask {
        /// The project record's path.
        project: String,
        /// The task's path.
        task: String,
        /// The confirmation id that a preview of this action issued, or
        /// null for the preview itself.
        #[serde(default)]
        confirmation: Option<String>,
    },
    /// Claim a task.
    Claim {
        /// The task's path.
        task: String,
    },
}

/// What a button's command did.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct Step {
    /// The command, as a person would type it, such as `board tasks claim
    /// --path /tasks/x.md`. Board's words for the board and `--json
    /// --no-input` follow it when it runs.
    pub argv: Vec<String>,
    /// Whether the command succeeded.
    pub ok: bool,
    /// Board's code when it refused, or flightdeck's when the command
    /// printed no document, or null.
    pub code: Option<String>,
    /// What went wrong, or null.
    pub message: Option<String>,
    /// The document's `data.output`, or its `data`, when it succeeded, or
    /// null.
    pub output: Option<Value>,
}

/// The reply to a button: what its command did.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct ActionReply {
    /// The command that ran, the list's only item, or none when the server
    /// stopped before it started.
    pub steps: Vec<Step>,
}

/// The reply to a preview of Remove from project: the command that the
/// action runs and the id that confirms it.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct Preview {
    /// The command, as [`Step::argv`] will name it.
    pub argv: Vec<String>,
    /// The confirmation id, 32 lowercase hex digits, which works once, for
    /// this argv alone, within 10 minutes.
    pub confirmation: String,
}

impl Preview {
    /// Returns the reply as JSON.
    #[must_use]
    pub fn to_json(&self) -> Vec<u8> {
        // serde_json fails only on a map key that is not a string, and the
        // reply's keys are all strings.
        serde_json::to_vec(self).unwrap_or_default()
    }
}

/// What a confirmation binds for an action that runs only with one: the
/// argv that the action runs, and the id that the request carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Guarded<'a> {
    /// The command, as [`Step::argv`] names it.
    pub argv: Vec<String>,
    /// The confirmation id as the page sent it, or `None`.
    pub confirmation: Option<&'a str>,
}

impl ActionReply {
    /// Returns the reply as JSON.
    #[must_use]
    pub fn to_json(&self) -> Vec<u8> {
        // serde_json fails only on a map key that is not a string, and the
        // reply's keys are all strings.
        serde_json::to_vec(self).unwrap_or_default()
    }
}

/// The code of a write that printed no document flightdeck can read.
const NO_DOCUMENT: &str = "flightdeck::projects::no_document";

/// Returns `text` as a board path, or the refusal that names `what`.
fn board_path(text: &str, what: &'static str) -> Result<BoardPath, ProjectsError> {
    BoardPath::new(text).ok_or(ProjectsError::Action { reason: what })
}

impl Action {
    /// Returns the action's name. Every action writes to the board, so a
    /// read-only page refuses each one by this name.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Answer { .. } => "answer",
            Self::RemoveTask { .. } => "remove_task",
            Self::Claim { .. } => "claim",
        }
    }

    /// Returns the argv and the confirmation id of Remove from project,
    /// which runs only with an id that a preview of the same argv issued, or
    /// `None` for every other action.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectsError::Action`] when the action names a path that
    /// no Board command takes.
    pub fn guarded(&self) -> Result<Option<Guarded<'_>>, ProjectsError> {
        let Self::RemoveTask { confirmation, .. } = self else {
            return Ok(None);
        };
        Ok(Some(Guarded {
            argv: argv_of(&self.write()?),
            confirmation: confirmation.as_deref(),
        }))
    }

    /// Returns the command that the action runs, or why it is refused.
    fn write(&self) -> Result<BoardWrite, ProjectsError> {
        Ok(match self {
            Self::Answer {
                question,
                option,
                words,
            } => BoardWrite::Answer {
                question: board_path(question, "the question is no board path")?,
                option: OptionId::new(option).ok_or(ProjectsError::Action {
                    reason: "the option is no option id",
                })?,
                words: match words.as_deref().filter(|words| !words.trim().is_empty()) {
                    None => None,
                    Some(words) => Some(Words::new(words).ok_or(ProjectsError::Action {
                        reason: "the words are too long or hold a NUL",
                    })?),
                },
            },
            Self::RemoveTask { project, task, .. } => BoardWrite::RemoveTask {
                project: board_path(project, "the project is no board path")?,
                task: board_path(task, "the task is no board path")?,
            },
            Self::Claim { task } => BoardWrite::Claim {
                task: board_path(task, "the task is no board path")?,
            },
        })
    }
}

/// Returns the command of `write` as a person would type it, such as
/// `board tasks claim --path /tasks/x.md`.
fn argv_of(write: &BoardWrite) -> Vec<String> {
    let mut argv = vec!["board".to_owned()];
    argv.extend(write.words());
    argv
}

/// Returns the step of `write`, which ended as `result`.
fn step_of(write: &BoardWrite, result: Option<Result<Finished, SpawnError>>) -> Step {
    let argv = argv_of(write);
    let failed = |code: &str, message: String| Step {
        argv: argv.clone(),
        ok: false,
        code: Some(code.to_owned()),
        message: Some(message),
        output: None,
    };
    let finished = match result {
        None | Some(Err(SpawnError::Start(_))) => {
            return failed(
                super::BOARD_NOT_FOUND.as_str(),
                "Board did not start".to_owned(),
            );
        }
        Some(Err(SpawnError::Run(_))) => {
            return failed(
                NO_DOCUMENT,
                "flightdeck could not follow Board to its end".to_owned(),
            );
        }
        Some(Ok(finished)) => finished,
    };
    let bytes = match (finished.exit(), finished.stdout()) {
        (Exit::TimedOut, _) => {
            return failed(
                NO_DOCUMENT,
                format!(
                    "Board did not finish within {} seconds",
                    spawn::WRITE_TIME_LIMIT.as_secs()
                ),
            );
        }
        (_, Stdout::OverLimit) => {
            return failed(
                NO_DOCUMENT,
                "Board printed more than flightdeck reads".to_owned(),
            );
        }
        (_, Stdout::Whole(bytes)) => bytes,
    };
    let Ok(document) = serde_json::from_slice::<Value>(bytes) else {
        return failed(NO_DOCUMENT, "Board printed no JSON document".to_owned());
    };
    let text = |key: &str| document.get(key).and_then(Value::as_str).map(str::to_owned);
    if text("schema").as_deref() == Some("board/failure/v1") {
        return Step {
            code: text("code"),
            message: text("message"),
            argv,
            ok: false,
            output: None,
        };
    }
    let data = document.get("data").cloned().unwrap_or(Value::Null);
    let output = data.get("output").cloned().unwrap_or(data);
    Step {
        ok: matches!(finished.exit(), Exit::Code(0)),
        code: None,
        message: None,
        output: Some(output),
        argv,
    }
}

/// Runs the command of `action` on `board`, unless `stop` is already
/// cancelled, until it ends or `stop` cancels it.
///
/// # Errors
///
/// Returns [`ProjectsError::Action`] before the command runs when the
/// action names a path, an option or text that no Board command takes.
pub fn act(board: &Board, action: &Action, stop: &Cancel) -> Result<ActionReply, ProjectsError> {
    let write = action.write()?;
    if stop.is_cancelled() {
        return Ok(ActionReply { steps: Vec::new() });
    }
    Ok(ActionReply {
        steps: vec![step_of(&write, board.write(&write, stop))],
    })
}
