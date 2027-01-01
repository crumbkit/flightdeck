//! Each run in the tool's usage log, in order within its session, read
//! directly from `usage.jsonl`.

use serde::Serialize;

/// One run in the usage log, as the page reads it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Run {
    session: u64,
    step: u64,
    at: u64,
    caller: String,
    command: String,
    flags: Vec<String>,
    help: bool,
    exit: Option<u8>,
    code: Option<String>,
    ms: u64,
    out_bytes: Option<u64>,
}

impl Run {
    #[expect(
        clippy::too_many_arguments,
        reason = "constructs Run directly from parsed usage.jsonl fields"
    )]
    pub(super) const fn from_parts(
        session: u64,
        step: u64,
        at: u64,
        caller: String,
        command: String,
        flags: Vec<String>,
        help: bool,
        exit: Option<u8>,
        code: Option<String>,
        ms: u64,
        out_bytes: Option<u64>,
    ) -> Self {
        Self {
            session,
            step,
            at,
            caller,
            command,
            flags,
            help,
            exit,
            code,
            ms,
            out_bytes,
        }
    }

    #[must_use]
    pub const fn session(&self) -> u64 {
        self.session
    }

    #[must_use]
    pub const fn step(&self) -> u64 {
        self.step
    }

    #[must_use]
    pub const fn at(&self) -> u64 {
        self.at
    }

    #[must_use]
    pub fn caller(&self) -> &str {
        &self.caller
    }

    #[must_use]
    pub fn command(&self) -> &str {
        &self.command
    }

    #[must_use]
    pub fn flags(&self) -> &[String] {
        &self.flags
    }

    #[must_use]
    pub const fn help(&self) -> bool {
        self.help
    }

    #[must_use]
    pub const fn exit(&self) -> Option<u8> {
        self.exit
    }

    #[must_use]
    pub fn code(&self) -> Option<&str> {
        self.code.as_deref()
    }

    #[must_use]
    pub const fn ms(&self) -> u64 {
        self.ms
    }

    #[must_use]
    pub const fn out_bytes(&self) -> Option<u64> {
        self.out_bytes
    }
}

/// Each run in the tool's usage log, grouped by session and in order within
/// each session.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct History {
    runs: Vec<Run>,
}

impl History {
    pub(super) const fn from_runs(runs: Vec<Run>) -> Self {
        Self { runs }
    }

    #[must_use]
    pub fn runs(&self) -> &[Run] {
        &self.runs
    }
}
