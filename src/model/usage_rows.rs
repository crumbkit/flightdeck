//! Which findings the loader asks the tool's `self usage` for.

use super::Tool;
use super::figures::USAGE_COMMAND;
use crate::spawn::UsageRows;

/// Returns how to ask the tool for its findings, or `None` when the tool
/// mounts no `self usage`. crumbkit 0.9.4 gave `self usage` the `--all`
/// that prints every finding, where `--json` alone prints the first 25, so
/// the loader passes it only when the tool's own row declares it.
pub(super) fn of(tool: &Tool) -> Option<UsageRows> {
    let command = tool.command(&USAGE_COMMAND)?;
    let takes_all = command
        .arguments()
        .iter()
        .any(|argument| argument.name() == "--all");
    Some(if takes_all {
        UsageRows::All
    } else {
        UsageRows::Default
    })
}
