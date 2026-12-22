//! Where `flightdeck workflows show` places a graph's live records, and
//! whether the graph's subject changed since the graph was read.

use std::collections::BTreeMap;

use serde_json::Value;

use super::{BindingState, BoardError, FLOWS, Freshness, PLACED_LIMIT, Placed, read, wire};
use crate::spawn::{BoardPath, BoardQuery, Commit, Finished, SpawnError};
use crate::workflow_graph::{Binding, Op};

/// Returns the queries that tell whether the subject at `reference`
/// changed after `commit`: the newest commit that changed it from the
/// head, and, except for a flow, the newest from `commit`.
pub(super) fn freshness_queries(reference: &str, commit: &str) -> Vec<BoardQuery> {
    let Some(path) = BoardPath::new(reference) else {
        return Vec::new();
    };
    let mut queries = vec![BoardQuery::Log {
        path: path.clone(),
        at: None,
        every: false,
    }];
    if !reference.starts_with(FLOWS)
        && let Some(commit) = Commit::new(commit)
    {
        queries.push(BoardQuery::Log {
            path,
            at: Some(commit),
            every: false,
        });
    }
    queries
}

/// Returns whether the subject at `reference` changed since the reading at
/// `commit`, from the answers of [`freshness_queries`].
pub(super) fn freshness(
    reference: &str,
    commit: &str,
    answers: &mut impl Iterator<Item = Result<Finished, SpawnError>>,
) -> Freshness {
    if BoardPath::new(reference).is_none() {
        return Freshness::Unchecked {
            reason: "the subject is not a board path".to_owned(),
        };
    }
    let newest = |answer: Option<Result<Finished, SpawnError>>| {
        read::<wire::Log>(answer, wire::LOG).map(|log| log.data.into_iter().next())
    };
    let head = match newest(answers.next()) {
        Ok(Some(version)) if version.blob.is_some() => version,
        Ok(_) => return Freshness::Gone,
        Err(answer) if answer.code() == Some(PATH_NOT_FOUND) => return Freshness::Gone,
        Err(answer) => {
            return Freshness::Unchecked {
                reason: answer.into_board_error().message,
            };
        }
    };
    if reference.starts_with(FLOWS) {
        return Freshness::Unchecked {
            reason: "Board cannot name the running version of a flow yet".to_owned(),
        };
    }
    if Commit::new(commit).is_none() {
        return Freshness::Unchecked {
            reason: "the reading's commit is not a full commit id".to_owned(),
        };
    }
    match newest(answers.next()) {
        Ok(Some(read_at)) if read_at.commit == head.commit => Freshness::Current,
        Ok(_) => Freshness::Changed,
        Err(answer) => Freshness::Unchecked {
            reason: answer.into_board_error().message,
        },
    }
}

/// Board's code of a path that names nothing.
const PATH_NOT_FOUND: &str = "board::path::not_found";

/// Returns the live records that `binding` places, from the records of
/// each type in `by_type`, marking those on another version than
/// `subject`.
pub(super) fn place(
    binding: &Binding,
    subject: &str,
    by_type: &BTreeMap<String, Result<Vec<wire::Row>, BoardError>>,
) -> BindingState {
    let mut state = BindingState {
        target: binding.target.clone(),
        records: Vec::new(),
        left_out: 0,
        skipped: 0,
        error: None,
    };
    let rows = match by_type.get(&binding.record_type) {
        Some(Ok(rows)) => rows,
        Some(Err(error)) => {
            state.error = Some(error.clone());
            return state;
        }
        None => {
            state.error = Some(BoardError {
                code: None,
                message: format!("{} is not a record type", binding.record_type),
            });
            return state;
        }
    };
    for row in rows
        .iter()
        .filter(|row| under(&row.logical, &binding.under))
    {
        let record = if row.status == "ok" { row.json() } else { None };
        let Some(record) = record else {
            state.skipped += 1;
            continue;
        };
        match matches(binding, &record) {
            Matched::No => {}
            Matched::Unreadable => state.skipped += 1,
            Matched::Yes { version } => {
                if state.records.len() == PLACED_LIMIT {
                    state.left_out += 1;
                    continue;
                }
                let title = record.get("title").and_then(Value::as_str).map_or_else(
                    || {
                        row.logical
                            .rsplit('/')
                            .next()
                            .unwrap_or_default()
                            .to_owned()
                    },
                    str::to_owned,
                );
                state.records.push(Placed {
                    current: version.as_deref().is_none_or(|version| version == subject),
                    path: row.logical.clone(),
                    title,
                    version,
                });
            }
        }
    }
    state
}

/// Whether a record matches a binding.
enum Matched {
    /// Every condition holds, and the record follows this version.
    Yes {
        /// The version, or `None` when the binding names no version field.
        version: Option<String>,
    },
    /// A condition does not hold.
    No,
    /// A field that the binding reads is not a string.
    Unreadable,
}

/// Returns whether `record` matches every condition of `binding`.
fn matches(binding: &Binding, record: &Value) -> Matched {
    for condition in &binding.conditions {
        let holds = match record.pointer(&condition.field) {
            None => false,
            Some(Value::String(text)) => match condition.op {
                Op::Equals => *text == condition.value,
                Op::Under => under(text, &condition.value),
            },
            Some(_) => return Matched::Unreadable,
        };
        if !holds {
            return Matched::No;
        }
    }
    let version = match binding
        .version
        .as_deref()
        .map(|field| record.pointer(field))
    {
        None | Some(None) => None,
        Some(Some(Value::String(text))) => Some(text.clone()),
        Some(Some(_)) => return Matched::Unreadable,
    };
    Matched::Yes { version }
}

/// Returns whether the board path `path` is `parent` or below it.
fn under(path: &str, parent: &str) -> bool {
    let parent = parent.trim_end_matches('/');
    path == parent
        || path
            .strip_prefix(parent)
            .is_some_and(|rest| rest.starts_with('/'))
}
