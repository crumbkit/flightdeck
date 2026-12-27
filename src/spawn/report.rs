//! How a query of the tool's usage log asks for its rows: whether it leaves
//! out flightdeck's own runs, and whether `self usage` prints every finding.

use super::OWN_PROGRAM;

/// Whether a report of the tool's usage log keeps flightdeck's own runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnRuns {
    /// The report keeps every run, because the tool cannot leave out a
    /// named program's runs, as on a crumbkit before 0.3.2.
    Kept,
    /// The report passes `--exclude-program flightdeck`, so it leaves out
    /// the runs that the tool recorded as flightdeck's.
    Excluded,
}

impl OwnRuns {
    /// Returns `words` followed by `--exclude-program flightdeck` when the
    /// report leaves out flightdeck's own runs.
    pub(super) fn after(self, mut words: Vec<&str>) -> Vec<&str> {
        if self == Self::Excluded {
            words.extend(["--exclude-program", OWN_PROGRAM]);
        }
        words
    }
}

/// Which findings `self usage --json` prints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsageRows {
    /// The query passes no `--all`, because the tool's `self usage` does
    /// not take it. A tool on a crumbkit before 0.9.4 prints every finding
    /// without it.
    Default,
    /// The query passes `--all`, so a tool on crumbkit 0.9.4 or later
    /// prints every finding and not only the first 25.
    All,
}

impl UsageRows {
    /// Returns `words` followed by `--all` when the query asks for every
    /// finding.
    pub(super) fn after(self, mut words: Vec<&str>) -> Vec<&str> {
        if self == Self::All {
            words.push("--all");
        }
        words
    }
}
