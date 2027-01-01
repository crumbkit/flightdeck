//! The environment variables that flightdeck reads itself: `PATH` and
//! `FLIGHTDECK_PORT`. `main` reads the process environment once, and
//! [`Environment::from_vars`] reads these two variables from that snapshot.

use std::ffi::{OsStr, OsString};
use std::fmt;

#[cfg(test)]
mod tests;

/// Why reading flightdeck's environment failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvironmentError {
    message: String,
}

impl fmt::Display for EnvironmentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for EnvironmentError {}

/// The variables that flightdeck reads itself.
#[derive(Debug, Default)]
pub(crate) struct Environment {
    /// The search path that finds a tool given by a bare name, or `None`
    /// when `PATH` is absent. An empty `PATH` is a value.
    path: Option<OsString>,
    /// The port that the server listens on, or `None` when the system picks
    /// one.
    port: Option<u16>,
}

impl Environment {
    /// Parses flightdeck's environment variables from `vars`.
    pub(crate) fn from_vars(
        vars: impl IntoIterator<Item = (OsString, OsString)>,
    ) -> Result<Self, EnvironmentError> {
        let mut path = None;
        let mut port_raw = None;
        for (key, value) in vars {
            if key == OsStr::new("PATH") {
                path = Some(value);
            } else if key == OsStr::new("FLIGHTDECK_PORT") {
                port_raw = Some(value);
            }
        }
        let port = match port_raw {
            None => None,
            Some(raw) => {
                let text = raw.to_str().ok_or_else(|| EnvironmentError {
                    message: "FLIGHTDECK_PORT must be a TCP port number from 1 to 65535".to_owned(),
                })?;
                let parsed: u16 = text.parse().map_err(|_| EnvironmentError {
                    message: format!(
                        "FLIGHTDECK_PORT must be a TCP port number from 1 to 65535, got `{text}`"
                    ),
                })?;
                if parsed == 0 {
                    return Err(EnvironmentError {
                        message:
                            "FLIGHTDECK_PORT must be a TCP port number from 1 to 65535, got `0`"
                                .to_owned(),
                    });
                }
                Some(parsed)
            }
        };
        Ok(Self { path, port })
    }

    /// Returns the search path, or `None` when `PATH` is absent.
    pub(crate) fn path(&self) -> Option<&OsStr> {
        self.path.as_deref()
    }

    /// Returns the port that `FLIGHTDECK_PORT` names, or `None` when it is
    /// absent.
    pub(crate) const fn port(&self) -> Option<u16> {
        self.port
    }
}
