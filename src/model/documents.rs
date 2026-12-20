//! crumbkit's JSON documents as flightdeck reads them: the listing envelope,
//! the documents of `commands list`, `schemas list` and `schemas show`, and
//! the failure document. Every type ignores the fields it leaves out, so a
//! newer crumbkit that adds a field still loads.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::command::CommandPath;
use super::day::{Day, day_or_none};
use super::wire::CommandRow;

/// Returns true when the document id `schema` ends with `/<name>/v1`, as
/// the id of the document `name` does whatever tool printed it, such as
/// `shelf/commands-list/v1` for `commands-list`.
pub(super) fn is_document(schema: &str, name: &str) -> bool {
    schema
        .strip_suffix("/v1")
        .and_then(|rest| rest.strip_suffix(name))
        .is_some_and(|rest| rest.ends_with('/'))
}

/// The envelope of a listing: one page of rows and what the tool knows
/// about the rows it left out.
#[derive(Clone, Debug, Deserialize)]
pub struct Listing<T> {
    schema: String,
    data: Vec<T>,
    truncated: bool,
    #[serde(default)]
    total: Option<u64>,
    #[serde(default, deserialize_with = "super::wire::null_as_empty")]
    next: Vec<NextStep>,
    #[serde(default)]
    summary: Option<Summary>,
}

/// The summary that a report of the tool's usage log, such as `self
/// figures list`, prints beside its rows.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Summary {
    /// The day the report's window starts, or `None` when the tool names
    /// no day or a text that is no day.
    #[serde(default, deserialize_with = "day_or_none")]
    since: Option<Day>,
}

impl Summary {
    /// Returns the day the report's window starts, such as 3 November 2026.
    #[must_use]
    pub const fn since(&self) -> Option<Day> {
        self.since
    }
}

impl<T> Listing<T> {
    /// Returns the document's id, such as `shelf/books-list/v1`.
    #[must_use]
    pub fn schema(&self) -> &str {
        &self.schema
    }

    /// Returns the rows of the page.
    #[must_use]
    pub fn data(&self) -> &[T] {
        &self.data
    }

    /// Returns true when the page leaves out rows that matched.
    #[must_use]
    pub const fn truncated(&self) -> bool {
        self.truncated
    }

    /// Returns the number of rows that matched, when the tool counted them.
    #[must_use]
    pub const fn total(&self) -> Option<u64> {
        self.total
    }

    /// Returns the listing's next steps, which crumbkit 0.1.1 prints and
    /// 0.1.0 does not, so a listing from 0.1.0 has none. crumbkit leaves the
    /// field out when it is empty, and a `null` reads as empty.
    #[must_use]
    pub fn next(&self) -> &[NextStep] {
        &self.next
    }

    /// Returns the summary of a report of the usage log, or `None` when the
    /// listing has none.
    #[must_use]
    pub const fn summary(&self) -> Option<&Summary> {
        self.summary.as_ref()
    }

    /// Returns the rows, consuming the listing.
    pub(super) fn into_data(self) -> Vec<T> {
        self.data
    }
}

/// One next step of a listing: a sentence and the commands that carry it
/// out.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct NextStep {
    text: String,
    commands: Vec<StepCommand>,
}

impl NextStep {
    /// Returns the step's sentence.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns the commands that carry the step out, in order.
    #[must_use]
    pub fn commands(&self) -> &[StepCommand] {
        &self.commands
    }
}

/// One command of a next step.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StepCommand {
    /// A command of the tool itself, such as `shelf books show <ID>...`.
    Call(String),
    /// A command of another program, such as `rm removed.txt`.
    Run(String),
}

/// The document of `commands list`.
#[derive(Debug, Deserialize)]
#[serde(transparent)]
pub struct CommandsList {
    listing: Listing<CommandRow>,
}

impl CommandsList {
    /// Returns the document's id, such as `shelf/commands-list/v1`.
    #[must_use]
    pub fn schema(&self) -> &str {
        self.listing.schema()
    }

    /// Returns true when the list leaves out commands.
    #[must_use]
    pub const fn truncated(&self) -> bool {
        self.listing.truncated()
    }

    /// Returns the rows, consuming the list.
    pub(super) fn into_rows(self) -> Vec<CommandRow> {
        self.listing.into_data()
    }
}

/// The document of `schemas list`.
#[derive(Debug, Deserialize)]
#[serde(transparent)]
pub struct SchemasList {
    listing: Listing<SchemaRow>,
}

impl SchemasList {
    /// Returns the document's id, such as `shelf/schemas-list/v1`.
    #[must_use]
    pub fn schema(&self) -> &str {
        self.listing.schema()
    }

    /// Returns true when the list leaves out documents.
    #[must_use]
    pub const fn truncated(&self) -> bool {
        self.listing.truncated()
    }

    /// Returns the id of each document.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.listing.data().iter().map(|row| row.id.as_str())
    }

    /// Returns the rows, consuming the list.
    pub(super) fn into_rows(self) -> Vec<SchemaRow> {
        self.listing.into_data()
    }
}

/// One row of `schemas list`.
#[derive(Debug, Deserialize)]
pub(super) struct SchemaRow {
    pub(super) id: String,
    pub(super) kind: DocumentKind,
    pub(super) form: DocumentForm,
    #[serde(default)]
    pub(super) description: Option<String>,
    /// The paths of the commands that print the document, with the tool's
    /// name first, such as `shelf books list`.
    #[serde(default)]
    pub(super) commands: Vec<String>,
}

/// The document of `schemas show`. A tool prints its `failures` only with
/// exit code 1, which fails the query before flightdeck reads the document,
/// so the type leaves them out.
#[derive(Debug, Deserialize)]
pub struct SchemasShow {
    schema: String,
    data: Vec<ShownSchema>,
}

impl SchemasShow {
    /// Returns the document's id, such as `shelf/schemas-show/v1`.
    #[must_use]
    pub fn schema(&self) -> &str {
        &self.schema
    }

    /// Returns the ids of the schemas that the document shows, in order.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.data.iter().map(|shown| shown.id.as_str())
    }

    /// Returns the schemas, consuming the document.
    pub(super) fn into_data(self) -> Vec<ShownSchema> {
        self.data
    }
}

/// One schema that `schemas show` printed.
#[derive(Debug, Deserialize)]
pub(super) struct ShownSchema {
    pub(super) id: String,
    pub(super) schema: Value,
}

/// One document that a tool prints, with its JSON Schema.
#[derive(Clone, Debug, Serialize)]
pub struct Document {
    id: String,
    kind: DocumentKind,
    form: DocumentForm,
    description: Option<String>,
    commands: Vec<CommandPath>,
    schema: Value,
}

impl Document {
    /// Returns the document of a `schemas list` row with its schema. A
    /// command path that does not parse is left out, because no command can
    /// have it once `commands list` has refused such paths.
    pub(super) fn new(row: SchemaRow, schema: Value) -> Self {
        Self {
            id: row.id,
            kind: row.kind,
            form: row.form,
            description: row.description,
            commands: row
                .commands
                .iter()
                .filter_map(|path| CommandPath::from_row(path).ok())
                .collect(),
            schema,
        }
    }

    /// Returns an output document with the id `id` and the schema `schema`,
    /// which no command lists.
    #[cfg(test)]
    pub(crate) fn output(id: &str, schema: Value) -> Self {
        Self {
            id: id.to_owned(),
            kind: DocumentKind::Output,
            form: DocumentForm::Document,
            description: None,
            commands: Vec::new(),
            schema,
        }
    }

    /// Returns true when an object of the document's schema lists `name`
    /// among its `properties`.
    pub(super) fn declares_property(&self, name: &str) -> bool {
        declares(&self.schema, name)
    }

    /// Returns the commands that print the document.
    #[must_use]
    pub fn commands(&self) -> &[CommandPath] {
        &self.commands
    }

    /// Returns the document's id, such as `shelf/books-list/v1`.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Returns what kind of document it is.
    #[must_use]
    pub const fn kind(&self) -> DocumentKind {
        self.kind
    }

    /// Returns whether the document prints once or once on each line.
    #[must_use]
    pub const fn form(&self) -> DocumentForm {
        self.form
    }

    /// Returns the document's one-line description.
    #[must_use]
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    /// Returns the document's JSON Schema, draft 2020-12.
    #[must_use]
    pub const fn schema(&self) -> &Value {
        &self.schema
    }
}

/// What kind of document a tool lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DocumentKind {
    /// A document that a command prints in its envelope.
    Output,
    /// A document that a command prints without the envelope.
    Unwrapped,
    /// A file that the tool reads, such as a settings file.
    File,
}

/// Whether a listed document prints once or once on each line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DocumentForm {
    /// One JSON document.
    Document,
    /// One JSON document on each line.
    Stream,
}

/// The failure document that a crumbkit tool prints with `--json`, and each
/// failure of a batch. It serializes as it was read, without its `schema`
/// and with each step of a kind flightdeck does not know as
/// [`Recovery::Other`], for the page.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct ToolFailure {
    code: String,
    message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cause: Option<String>,
    #[serde(default, skip_serializing_if = "serde_json::Map::is_empty")]
    fields: serde_json::Map<String, Value>,
    recovery: Recovery,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    alternatives: Vec<Recovery>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    index: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    url: Option<String>,
}

impl ToolFailure {
    /// Returns the failure's code in the tool's spelling, such as
    /// `shelf::cli::usage`.
    #[must_use]
    pub fn code(&self) -> &str {
        &self.code
    }

    /// Returns the failure's message.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Returns the failure's causes joined into one line.
    #[must_use]
    pub fn cause(&self) -> Option<&str> {
        self.cause.as_deref()
    }

    /// Returns the values at fault, by name.
    #[must_use]
    pub const fn fields(&self) -> &serde_json::Map<String, Value> {
        &self.fields
    }

    /// Returns the step that repairs the failure.
    #[must_use]
    pub const fn recovery(&self) -> &Recovery {
        &self.recovery
    }

    /// Returns the other steps that can repair the failure.
    #[must_use]
    pub fn alternatives(&self) -> &[Recovery] {
        &self.alternatives
    }

    /// Returns the key that a batch's failure failed on, such as a book id.
    #[must_use]
    pub fn key(&self) -> Option<&str> {
        self.key.as_deref()
    }

    /// Returns the index of the key among a batch's keys.
    #[must_use]
    pub const fn index(&self) -> Option<u64> {
        self.index
    }

    /// Returns a page that explains the failure.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }
}

/// A step that repairs a failure. A `terminal`, `program` or `after` step
/// that lacks a field it needs reads as [`Recovery::Other`], as every step
/// of those kinds did before flightdeck read them, so the failure's code,
/// message and other steps still reach the page.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(remote = "Self", tag = "kind", rename_all = "lowercase")]
pub enum Recovery {
    /// Run this command of the tool.
    Run {
        /// The command line, such as `shelf books list`.
        call: String,
        /// The list field of the failure whose every value the call takes in
        /// place of its placeholder, such as `left_out`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        all: Option<String>,
    },
    /// A person must run this command of the tool in a terminal.
    Terminal {
        /// The command line, such as `board upgrade apply`.
        call: String,
    },
    /// Run this command of another program.
    Program {
        /// The program, such as `rm`.
        program: String,
        /// The program's arguments.
        args: Vec<String>,
        /// The quoted command line that the tool's text output prints.
        run: String,
    },
    /// Run the same command again.
    Retry,
    /// Make this repair, then take the step `then`.
    After {
        /// The repair, such as `sync the clone`.
        repair: String,
        /// The step that follows the repair.
        then: Then,
    },
    /// Follow this advice.
    Hint {
        /// The advice.
        text: String,
    },
    /// No step repairs the failure.
    None {
        /// Why no step repairs it.
        reason: String,
    },
    /// A step of a kind that flightdeck does not know. It keeps none of the
    /// step's content and serializes as kind `other`, which the page drops,
    /// so the failure's code, message and other steps still reach the page.
    #[serde(other)]
    Other,
}

/// The step that follows the repair of a [`Recovery::After`]. A step that
/// lacks a field it needs reads as [`Then::Other`], so the `after` step
/// keeps its repair.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(remote = "Self", tag = "kind", rename_all = "lowercase")]
pub enum Then {
    /// Run this command of the tool.
    Run {
        /// The command line, such as `shelf books list`.
        call: String,
        /// The list field of the failure whose every value the call takes in
        /// place of its placeholder.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        all: Option<String>,
    },
    /// A person must run this command of the tool in a terminal.
    Terminal {
        /// The command line.
        call: String,
    },
    /// Run the same command again.
    Retry,
    /// A step of a kind that flightdeck does not know, which serializes as
    /// kind `other` and which the page drops.
    #[serde(other)]
    Other,
}

impl<'de> Deserialize<'de> for Recovery {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        lenient(
            Value::deserialize(deserializer)?,
            &["terminal", "program", "after"],
            Self::deserialize,
            Self::Other,
        )
    }
}

impl Serialize for Recovery {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Self::serialize(self, serializer)
    }
}

impl<'de> Deserialize<'de> for Then {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        lenient(
            Value::deserialize(deserializer)?,
            &["run", "terminal", "retry"],
            Self::deserialize,
            Self::Other,
        )
    }
}

impl Serialize for Then {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Self::serialize(self, serializer)
    }
}

/// Reads `step` with `read`, and returns `other` when `read` refuses a step
/// whose kind is one of `kinds`. A refused step of any other kind stays an
/// error.
fn lenient<T, E: serde::de::Error>(
    step: Value,
    kinds: &[&str],
    read: fn(Value) -> Result<T, serde_json::Error>,
    other: T,
) -> Result<T, E> {
    let forgiven = step
        .get("kind")
        .and_then(Value::as_str)
        .is_some_and(|kind| kinds.contains(&kind));
    match read(step) {
        Ok(read) => Ok(read),
        Err(_) if forgiven => Ok(other),
        Err(error) => Err(E::custom(error)),
    }
}

/// Returns true when `schema`, or a schema inside it, lists `name` among its
/// `properties`.
fn declares(schema: &Value, name: &str) -> bool {
    match schema {
        Value::Object(object) => {
            object
                .get("properties")
                .and_then(Value::as_object)
                .is_some_and(|properties| properties.contains_key(name))
                || object.values().any(|value| declares(value, name))
        }
        Value::Array(items) => items.iter().any(|item| declares(item, name)),
        _ => false,
    }
}
