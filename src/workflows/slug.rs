//! A workflow graph's [`Slug`], the name that `flightdeck workflows show`
//! and the page's `/api/workflows/<slug>` take.

use std::fmt;

use crate::spawn::GRAPHS_UNDER;

/// A graph's slug: lowercase letters and digits in words joined by `-`,
/// such as `development-flow`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Slug(String);

/// Why a slug was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlugError {
    /// The slug is not lowercase words joined by `-`.
    Shape,
}

impl SlugError {
    /// Returns the reason's name, for the failure's field.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Shape => "shape",
        }
    }
}

impl fmt::Display for SlugError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a graph's slug is lowercase letters and digits in words joined by -, such as development-flow")
    }
}

impl std::error::Error for SlugError {}

impl Slug {
    /// Returns the slug `text`, or why it is refused.
    ///
    /// # Errors
    ///
    /// Returns [`SlugError::Shape`] unless `text` is lowercase letters and
    /// digits in words joined by single hyphens.
    pub fn new(text: &str) -> Result<Self, SlugError> {
        let words = text.split('-');
        let mut any = false;
        for word in words {
            if word.is_empty()
                || !word
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
            {
                return Err(SlugError::Shape);
            }
            any = true;
        }
        if any {
            Ok(Self(text.to_owned()))
        } else {
            Err(SlugError::Shape)
        }
    }

    /// Returns the slug as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns the graph's path, `/workflow-graphs/<slug>`.
    pub(super) fn path(&self) -> String {
        format!("{GRAPHS_UNDER}{}", self.0)
    }
}

impl std::str::FromStr for Slug {
    type Err = SlugError;

    fn from_str(text: &str) -> Result<Self, SlugError> {
        Self::new(text)
    }
}

impl fmt::Display for Slug {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
