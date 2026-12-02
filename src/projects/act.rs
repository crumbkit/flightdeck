//! The project pages' buttons. Each button sends one [`Action`], and
//! [`act`] turns it into the Board command that the button's title names,
//! runs it, and answers with what Board printed. Board writes and commits
//! whatever the command changes; flightdeck writes nothing.
//!
//! An answer whose option approves a change's plan, as the option's typed
//! `approves` field says, sends that change in `approves`. Before anything
//! runs, flightdeck reads the question with `board get` and refuses an
//! `approves` that is not the change the chosen option's own `approves`
//! field names; words in an option's text never count. Once `board plans
//! answer` succeeds, flightdeck runs `board changes approve` of it, which
//! asks the owner for Touch ID. Flightdeck never approves a change itself,
//! and writes no decision.
//!
//! Merge and Remove from project run only with a confirmation id. The
//! server's preview route issues one for the action's argv, which
//! [`Action::guarded`] returns, and the action route runs the action only
//! when its `confirmation` names that id, as the runner's preview and
//! confirmation do for a destructive command.

use std::path::Path;

use crumbkit_process::Cancel;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::ProjectsError;
use crate::spawn::{
    self, BoardPath, BoardQuery, BoardWrite, Exit, Finished, OptionId, SpawnError, Stdout, Words,
};
use crate::workflows::{Board, read};

/// One button's request, as the page sends it to `POST
/// /api/projects/actions`.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    /// Answer a question with an option and the owner's words, then ask the owner to
    /// approve the change the option names, when it names one.
    Answer {
        /// The question's path.
        question: String,
        /// The chosen option's id.
        option: String,
        /// the owner's words, kept with the answer.
        #[serde(default)]
        words: Option<String>,
        /// The change that the chosen option approves, or null.
        #[serde(default)]
        approves: Option<String>,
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
    /// Merge a change whose every gate passes.
    Merge {
        /// The change's path.
        change: String,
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
    /// Start a change that carries out a task.
    StartChange {
        /// The mount of the repository the change edits.
        mount: String,
        /// The task's path.
        task: String,
        /// The change's title.
        title: String,
    },
    /// Mount a repository that no mount in this board names.
    Mount {
        /// The repository record's path.
        repository: String,
    },
    /// Show the next step of a change.
    Next {
        /// The change's path.
        change: String,
    },
    /// Open a mounted repository's checkout in the system's file browser.
    OpenCheckout {
        /// The checkout's directory.
        checkout: String,
    },
}

/// What one command of a button did.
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

/// The reply to a button: what each of its commands did, in order. A
/// command that fails stops the ones after it.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct ActionReply {
    /// Each command that ran.
    pub steps: Vec<Step>,
}

/// The reply to a preview of Merge or Remove from project: the command
/// that the action runs and the id that confirms it.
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

/// The schema id of `board get --json`.
const GET: &str = "board/get-report/v2";

/// What `board get --json` of a question prints, as far as the answer
/// button reads it: each option's id and the plan revision it approves.
#[derive(Deserialize)]
struct Got {
    data: Vec<GotRecord>,
}

/// One record that `board get` read.
#[derive(Deserialize)]
struct GotRecord {
    #[serde(default)]
    record: Option<GotQuestion>,
}

/// The options of a question record.
#[derive(Deserialize)]
struct GotQuestion {
    #[serde(default)]
    options: Vec<GotOption>,
}

/// One option of a question record.
#[derive(Deserialize)]
struct GotOption {
    id: String,
    #[serde(default)]
    approves: Option<String>,
}

/// Returns the change whose plan revision `approves` names, such as
/// `/changes/x` for `/changes/x/plans/r1.md`, or `approves` itself when it
/// names no revision.
#[must_use]
pub(super) fn change_of(approves: &str) -> &str {
    approves
        .split_once("/plans/")
        .map_or(approves, |(change, _)| change)
}

/// Checks that option `option` of `question`, as Board reads it, approves
/// the plan of `change`.
///
/// # Errors
///
/// Returns [`ProjectsError::Action`] when it does not, and the failure of
/// the read when Board cannot read the question.
fn check_approves(
    board: &Board,
    question: &BoardPath,
    option: &str,
    change: &str,
    stop: &Cancel,
) -> Result<(), ProjectsError> {
    let mut answers = board
        .run(&[BoardQuery::Get(question.clone())], board.budget(), stop)
        .map_err(|_| ProjectsError::BoardMissing {
            program: board.shown(),
        })?
        .into_iter();
    let got: Got = read(answers.next(), GET)
        .map_err(|answer| ProjectsError::of(answer, board, "get", Some(question.as_str())))?;
    let approved = got
        .data
        .into_iter()
        .filter_map(|each| each.record)
        .flat_map(|record| record.options)
        .find(|each| each.id == option)
        .and_then(|each| each.approves);
    if approved.as_deref().map(change_of) == Some(change) {
        Ok(())
    } else {
        Err(ProjectsError::Action {
            reason: "the chosen option does not approve that change",
        })
    }
}

/// Board's code of an approval the owner refused, which `changes approve`
/// reports as `state: refused` with exit code 0.
const APPROVE_REFUSED: &str = "board::settings::refused";

/// The code of an approval whose state flightdeck does not know, or that
/// has no state, so the change may not be approved.
const APPROVE_STATE: &str = "flightdeck::projects::approve_state";

/// The code of a write that printed no document flightdeck can read.
const NO_DOCUMENT: &str = "flightdeck::projects::no_document";

/// Returns `text` as a board path, or the refusal that names `what`.
fn board_path(text: &str, what: &'static str) -> Result<BoardPath, ProjectsError> {
    BoardPath::new(text).ok_or(ProjectsError::Action { reason: what })
}

/// The commands of an action, or the directory it opens.
enum Plan {
    /// Board commands, run in order until one fails.
    Board(Vec<BoardWrite>),
    /// A checkout to open.
    Open(String),
}

impl Action {
    /// Returns the action's name when it writes to the board, which a
    /// read-only page refuses, or `None` for showing a change's next step
    /// and opening a checkout, which write nothing.
    #[must_use]
    pub const fn write_name(&self) -> Option<&'static str> {
        match self {
            Self::Answer { approves: None, .. } => Some("answer"),
            Self::Answer {
                approves: Some(_), ..
            } => Some("answer and approve"),
            Self::RemoveTask { .. } => Some("remove_task"),
            Self::Merge { .. } => Some("merge"),
            Self::Claim { .. } => Some("claim"),
            Self::StartChange { .. } => Some("start_change"),
            Self::Mount { .. } => Some("mount"),
            Self::Next { .. } | Self::OpenCheckout { .. } => None,
        }
    }

    /// Returns the argv and the confirmation id of Merge and Remove from
    /// project, which run only with an id that a preview of the same argv
    /// issued, or `None` for every other action.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectsError::Action`] when the action names a path that
    /// no Board command takes.
    pub fn guarded(&self) -> Result<Option<Guarded<'_>>, ProjectsError> {
        let confirmation = match self {
            Self::Merge { confirmation, .. } | Self::RemoveTask { confirmation, .. } => {
                confirmation.as_deref()
            }
            _ => return Ok(None),
        };
        let Plan::Board(writes) = self.plan()? else {
            return Ok(None);
        };
        let argv = writes.iter().flat_map(argv_of).collect();
        Ok(Some(Guarded { argv, confirmation }))
    }

    /// Returns the commands that the action runs, or why it is refused.
    fn plan(&self) -> Result<Plan, ProjectsError> {
        Ok(Plan::Board(match self {
            Self::Answer {
                question,
                option,
                words,
                approves,
            } => {
                let words = match words.as_deref().map(str::trim) {
                    None | Some("") => None,
                    Some(_) => Some(words.as_deref().and_then(Words::new).ok_or(
                        ProjectsError::Action {
                            reason: "the words are too long or hold a NUL",
                        },
                    )?),
                };
                let mut writes = vec![BoardWrite::Answer {
                    question: board_path(question, "the question is no board path")?,
                    option: OptionId::new(option).ok_or(ProjectsError::Action {
                        reason: "the option is no option id",
                    })?,
                    words,
                }];
                if let Some(change) = approves {
                    writes.push(BoardWrite::Approve {
                        change: board_path(change, "the change is no board path")?,
                    });
                }
                writes
            }
            Self::RemoveTask { project, task, .. } => vec![BoardWrite::RemoveTask {
                project: board_path(project, "the project is no board path")?,
                task: board_path(task, "the task is no board path")?,
            }],
            Self::Merge { change, .. } => vec![BoardWrite::Merge {
                change: board_path(change, "the change is no board path")?,
            }],
            Self::Claim { task } => vec![BoardWrite::Claim {
                task: board_path(task, "the task is no board path")?,
            }],
            Self::StartChange { mount, task, title } => vec![BoardWrite::StartChange {
                mount: board_path(mount, "the mount is no board path")?,
                task: board_path(task, "the task is no board path")?,
                title: Words::new(title).ok_or(ProjectsError::Action {
                    reason: "the title is empty, too long or holds a NUL",
                })?,
            }],
            Self::Mount { repository } => vec![BoardWrite::Mount {
                repository: board_path(repository, "the repository is no board path")?,
            }],
            Self::Next { change } => vec![BoardWrite::Next {
                change: board_path(change, "the change is no board path")?,
            }],
            Self::OpenCheckout { checkout } => return Ok(Plan::Open(checkout.clone())),
        }))
    }
}

/// Returns the command of `write` as a person would type it, such as
/// `board github merge --change /changes/x`.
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
    // `changes approve` exits 0 with the approval's `state`. Only `asked`
    // and `approved` are a success: a refusal, a state flightdeck does not
    // know and no state are not.
    if matches!(write, BoardWrite::Approve { .. }) {
        let refused = |code: &str, message: String| Step {
            argv: argv.clone(),
            ok: false,
            code: Some(code.to_owned()),
            message: Some(message),
            output: Some(output.clone()),
        };
        match output.get("state").and_then(Value::as_str) {
            Some("asked" | "approved") => {}
            Some("refused") => {
                return refused(APPROVE_REFUSED, "the owner refused the approval".to_owned());
            }
            Some(state) => {
                return refused(
                    APPROVE_STATE,
                    format!("Board answered with state {state}, which flightdeck does not know"),
                );
            }
            None => {
                return refused(APPROVE_STATE, "Board answered with no state".to_owned());
            }
        }
    }
    Step {
        ok: matches!(finished.exit(), Exit::Code(0)),
        code: None,
        message: None,
        output: Some(output),
        argv,
    }
}

/// Runs the commands of `action` on `board` until one fails or `stop`
/// cancels them.
///
/// # Errors
///
/// Returns [`ProjectsError::Action`] before any command runs when the
/// action names a path, an option or text that no Board command takes.
pub fn act(board: &Board, action: &Action, stop: &Cancel) -> Result<ActionReply, ProjectsError> {
    let writes = match action.plan()? {
        Plan::Board(writes) => writes,
        Plan::Open(checkout) => {
            let opened = spawn::open_checkout(Path::new(&checkout));
            let argv = vec!["open".to_owned(), checkout];
            let step = match opened {
                Ok(Exit::Code(0)) => Step {
                    argv,
                    ok: true,
                    code: None,
                    message: None,
                    output: None,
                },
                Err(SpawnError::Start(error))
                    if error.kind() == std::io::ErrorKind::InvalidInput =>
                {
                    return Err(ProjectsError::Action {
                        reason: "the checkout is no git checkout's directory",
                    });
                }
                Ok(_) | Err(_) => Step {
                    argv,
                    ok: false,
                    code: Some(NO_DOCUMENT.to_owned()),
                    message: Some("the system's opener did not open the checkout".to_owned()),
                    output: None,
                },
            };
            return Ok(ActionReply { steps: vec![step] });
        }
    };
    if let Action::Answer {
        option,
        approves: Some(change),
        ..
    } = action
        && let Some(BoardWrite::Answer { question, .. }) = writes.first()
    {
        check_approves(board, question, option, change, stop)?;
    }
    let mut steps = Vec::new();
    for write in &writes {
        if stop.is_cancelled() {
            break;
        }
        let step = step_of(write, board.write(write, stop));
        let ok = step.ok;
        steps.push(step);
        if !ok {
            break;
        }
    }
    Ok(ActionReply { steps })
}
