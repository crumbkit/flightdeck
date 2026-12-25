//! The shape comparison of a recorded reply and the search of a recording
//! for a secret, which tests/replies.rs uses.
//!
//! A reply keeps its shape when every field of the recorded reply is still
//! there with the same JSON type. A new field passes, because the page
//! ignores a field it does not read. Values do not count, so a recording
//! holds the fixed words of the fake tools and the fixed placeholders that
//! stand for the secrets and ids of one run.

use std::fmt;

use serde_json::Value;

/// One field of a recorded reply that a new reply breaks.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Break {
    /// The JSON Pointer of the field, which is empty for the whole reply.
    pub(crate) pointer: String,
    /// What the new reply does to the field.
    pub(crate) what: String,
}

impl Break {
    /// Returns the break of the field at `pointer`.
    pub(crate) fn at(pointer: &str, what: String) -> Self {
        Self {
            pointer: pointer.to_owned(),
            what,
        }
    }
}

impl fmt::Display for Break {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.pointer.is_empty() {
            write!(formatter, "the reply {}", self.what)
        } else {
            write!(formatter, "{} {}", self.pointer, self.what)
        }
    }
}

/// Returns where `now` breaks the shape of `recorded`: each field that is
/// missing or has another type. An empty list means `now` keeps the shape.
///
/// A recorded `null` admits any value, because the field may be absent from
/// the page's point of view; a recorded value that is now `null` breaks the
/// shape. Two arrays are compared item by item for as many items as both
/// hold, and a recorded array with items breaks when the new one is empty,
/// because nothing is left to compare.
pub(crate) fn breaks(recorded: &Value, now: &Value) -> Vec<Break> {
    let mut found = Vec::new();
    walk(recorded, now, "", &mut found);
    found
}

/// Appends to `found` each break of `recorded` by `now` at `pointer`.
fn walk(recorded: &Value, now: &Value, pointer: &str, found: &mut Vec<Break>) {
    match (recorded, now) {
        (Value::Null, _) => {}
        (Value::Object(fields), Value::Object(now_fields)) => {
            for (name, value) in fields {
                let at = format!("{pointer}/{}", escaped(name));
                match now_fields.get(name) {
                    Some(now_value) => walk(value, now_value, &at, found),
                    None => found.push(Break::at(&at, "is missing".to_owned())),
                }
            }
        }
        (Value::Array(items), Value::Array(now_items)) => {
            if !items.is_empty() && now_items.is_empty() {
                found.push(Break::at(
                    pointer,
                    "is empty, and the recording holds items".to_owned(),
                ));
            }
            for (index, (item, now_item)) in items.iter().zip(now_items).enumerate() {
                walk(item, now_item, &format!("{pointer}/{index}"), found);
            }
        }
        _ if kind(recorded) == kind(now) => {}
        _ => found.push(Break::at(
            pointer,
            format!("is {} and was {}", kind(now), kind(recorded)),
        )),
    }
}

/// Returns the JSON type of `value`.
fn kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    }
}

/// Returns `name` escaped for a JSON Pointer.
fn escaped(name: &str) -> String {
    name.replace('~', "~0").replace('/', "~1")
}

/// The number of hex digits in a token or a launch code: 32 random bytes,
/// written as lowercase hex.
pub(crate) const SECRET_DIGITS: usize = 64;

/// Whether `text` holds a run of at least [`SECRET_DIGITS`] lowercase hex
/// digits, the form of the server's token and launch code. A recording
/// holds the placeholders TOKEN and LAUNCH-CODE in their place, and the
/// fake tools hold no value of that form.
pub(crate) fn holds_a_secret(text: &str) -> bool {
    let mut run = 0;
    for character in text.chars() {
        if matches!(character, '0'..='9' | 'a'..='f') {
            run += 1;
            if run >= SECRET_DIGITS {
                return true;
            }
        } else {
            run = 0;
        }
    }
    false
}
