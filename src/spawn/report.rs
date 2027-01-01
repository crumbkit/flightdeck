//! Whether a tool's usage report leaves out flightdeck's own runs.

/// Whether a report of the tool's usage log keeps flightdeck's own runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnRuns {
    /// The report keeps every run.
    Kept,
    /// The report leaves out flightdeck's own runs.
    Excluded,
}
