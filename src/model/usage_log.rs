//! Direct reader for a crumbkit tool's `<state_dir>/<tool>/usage.jsonl`.
//!
//! Reads the JSONL usage log that `crumbkit-usage` writes (7-day window,
//! skipping flightdeck's own runs) and computes the per-command [`Figures`],
//! [`Finding`]s, and [`History`] directly without spawning `self *`
//! subcommands.

use std::collections::{BTreeMap, HashMap};
use std::ffi::OsStr;
use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::day::Day;
use super::figures::{
    Figures, FiguresList, Finding, FindingKind, Usage, is_safe, tool_prefix, without_tool,
};
use super::runs::{History, Run};
use crate::spawn::{OWN_PROGRAM, Program};

/// Seven days in seconds: the rolling window that the Usage view covers.
const WINDOW_SECS: i64 = 7 * 24 * 60 * 60;

/// Maximum log size read into memory (matches crumbkit-usage's 10 MB trim cap
/// plus headroom).
const MAX_LOG_BYTES: u64 = 16 * 1024 * 1024;

/// A parsed line of `<tool>/usage.jsonl` (`<tool>/usage/v1`).
#[derive(Debug, Deserialize)]
struct LogLine {
    at: String,
    ms: u64,
    caller: String,
    #[serde(default)]
    program: Option<String>,
    session: String,
    #[serde(default)]
    args: Option<String>,
    #[serde(default)]
    command: Option<String>,
    #[serde(default)]
    help: Option<String>,
    #[serde(default)]
    flags: Vec<String>,
    #[serde(default)]
    exit: Option<u8>,
    #[serde(default)]
    code: Option<String>,
    #[serde(default)]
    out_bytes: Option<u64>,
}

/// Everything the Usage view needs, computed from one read of `usage.jsonl`.
pub(super) struct UsageSnapshot {
    pub(super) history: History,
    pub(super) figures: FiguresList,
    pub(super) usage: Usage,
}

/// Reads `<tool>/usage.jsonl` for `tool` (honoring `XDG_STATE_HOME` set on
/// `program`, or falling back to `crumbkit_usage::log_path`). Returns `None`
/// when the log does not exist, cannot be read, or holds no valid runs in the
/// 7-day window.
pub(super) fn load(program: &Program, tool: &str) -> Option<UsageSnapshot> {
    let path = resolve_log_path(program, tool)?;
    let text = read_capped(&path, MAX_LOG_BYTES)?;
    let now = jiff::Timestamp::try_from(std::time::SystemTime::now())
        .ok()?
        .as_second();
    parse_jsonl(&text, tool, now)
}

/// Reads `path` as UTF-8, returning `None` if it cannot be read, is not valid
/// UTF-8, or exceeds `limit` bytes. Reads at most `limit + 1` bytes so a
/// concurrently growing file cannot bypass the cap.
fn read_capped(path: &Path, limit: u64) -> Option<String> {
    let file = fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .ok()?;
    if u64::try_from(bytes.len()).ok()? > limit {
        return None;
    }
    String::from_utf8(bytes).ok()
}

fn resolve_log_path(program: &Program, tool: &str) -> Option<PathBuf> {
    if let Some(dir) = program.env_value(OsStr::new("XDG_STATE_HOME")) {
        let p = Path::new(dir);
        if !dir.is_empty() && p.is_absolute() {
            return Some(p.join(tool).join("usage.jsonl"));
        }
    }
    crumbkit_usage::log_path(tool)
}

/// Parses `usage.jsonl` text into a [`UsageSnapshot`] over the 7-day window
/// ending at `now_secs`.
pub(super) fn parse_jsonl(text: &str, tool: &str, now_secs: i64) -> Option<UsageSnapshot> {
    let cutoff = now_secs.saturating_sub(WINDOW_SECS);
    let prefix = tool_prefix(tool);

    let mut session_ids: HashMap<String, u64> = HashMap::new();
    let mut session_steps: HashMap<u64, u64> = HashMap::new();
    let mut session_help_pending: HashMap<u64, u64> = HashMap::new();
    let mut parsed_runs: Vec<(Run, Option<String>, u64)> = Vec::new();
    let mut earliest_day: Option<Day> = None;

    for raw in text.lines() {
        let raw = raw.trim();
        if raw.is_empty() {
            continue;
        }
        let Ok(line) = serde_json::from_str::<LogLine>(raw) else {
            continue;
        };
        if line.program.as_deref() == Some(OWN_PROGRAM) {
            continue;
        }
        let Ok(ts) = line.at.parse::<jiff::Timestamp>() else {
            continue;
        };
        let secs = ts.as_second();
        if secs < cutoff {
            continue;
        }
        let Ok(at) = u64::try_from(secs) else {
            continue;
        };
        if !is_safe(line.ms) || line.out_bytes.is_some_and(|b| !is_safe(b)) {
            continue;
        }
        if let Some(day_str) = line.at.get(..10)
            && let Some(day) = Day::parse(day_str)
        {
            earliest_day = Some(match earliest_day {
                Some(prev)
                    if (prev.year(), prev.month(), prev.day())
                        <= (day.year(), day.month(), day.day()) =>
                {
                    prev
                }
                _ => day,
            });
        }

        let next_session = u64::try_from(session_ids.len()).ok()?.checked_add(1)?;
        let session = *session_ids.entry(line.session).or_insert(next_session);
        let step_entry = session_steps.entry(session).or_insert(0);
        *step_entry = step_entry.saturating_add(1);
        let step = *step_entry;

        let help = line.help.is_some();
        let command = line.command.unwrap_or_else(|| tool.to_owned());
        let help_before = if help {
            let pending = session_help_pending.entry(session).or_insert(0);
            *pending = pending.saturating_add(1);
            0
        } else {
            session_help_pending.remove(&session).unwrap_or(0)
        };

        let run = Run::from_parts(
            session,
            step,
            at,
            line.caller,
            command,
            line.flags,
            help,
            line.exit,
            line.code.map(|c| without_tool(c, &prefix)),
            line.ms,
            line.out_bytes,
        );
        parsed_runs.push((run, line.args, help_before));
    }

    if parsed_runs.is_empty() {
        return None;
    }

    let (figures, usage) = aggregate(&parsed_runs, earliest_day);
    let runs: Vec<Run> = parsed_runs.into_iter().map(|(r, _, _)| r).collect();
    Some(UsageSnapshot {
        history: History::from_runs(runs),
        figures,
        usage,
    })
}

#[derive(Default)]
struct CommandStats {
    runs: u64,
    help_pages: u64,
    help_before: u64,
    refused: u64,
    failed: u64,
    ms: Vec<u64>,
    out_bytes: Vec<u64>,
}

fn aggregate(entries: &[(Run, Option<String>, u64)], since: Option<Day>) -> (FiguresList, Usage) {
    let mut stats: HashMap<String, CommandStats> = HashMap::new();
    let mut retry_counts: BTreeMap<(String, Option<String>), u64> = BTreeMap::new();
    let mut repeat_counts: HashMap<String, u64> = HashMap::new();
    let mut help_loop_counts: HashMap<String, u64> = HashMap::new();

    // Per-session previous run state for retry/repeat detection.
    struct Prev<'a> {
        at: u64,
        command: &'a str,
        args: Option<&'a str>,
        failed_code: Option<Option<&'a str>>,
    }
    let mut prev_by_session: HashMap<u64, Prev<'_>> = HashMap::new();

    for (run, args, help_before) in entries {
        let entry = stats.entry(run.command().to_owned()).or_default();
        if run.help() {
            entry.help_pages = entry.help_pages.saturating_add(1);
        } else {
            entry.runs = entry.runs.saturating_add(1);
            entry.help_before = entry.help_before.saturating_add(*help_before);
            if *help_before >= 3 {
                let c = help_loop_counts
                    .entry(run.command().to_owned())
                    .or_insert(0);
                *c = c.saturating_add(*help_before);
            }
            if run.exit() == Some(2) {
                entry.refused = entry.refused.saturating_add(1);
            } else if run.exit() == Some(1) {
                entry.failed = entry.failed.saturating_add(1);
            }
            entry.ms.push(run.ms());
            if let Some(bytes) = run.out_bytes() {
                entry.out_bytes.push(bytes);
            }
            if let Some(prev) = prev_by_session.get(&run.session())
                && run.at().saturating_sub(prev.at) <= 60
                && prev.command == run.command()
            {
                if let Some(code) = prev.failed_code {
                    let key = (run.command().to_owned(), code.map(str::to_owned));
                    let c = retry_counts.entry(key).or_insert(0);
                    *c = c.saturating_add(1);
                } else if args.is_some() && prev.args == args.as_deref() {
                    let c = repeat_counts.entry(run.command().to_owned()).or_insert(0);
                    *c = c.saturating_add(1);
                }
            }
            prev_by_session.insert(
                run.session(),
                Prev {
                    at: run.at(),
                    command: run.command(),
                    args: args.as_deref(),
                    failed_code: (run.exit() == Some(1)).then(|| run.code()),
                },
            );
        }
    }

    let mut by_command = HashMap::new();
    let mut findings_by_command: HashMap<String, Vec<Finding>> = HashMap::new();

    for (command, mut st) in stats {
        if st.runs == 0 {
            continue;
        }
        let p50_ms = percentile(&mut st.ms, 50);
        let p95_ms = percentile(&mut st.ms, 95);
        let p50_out = percentile(&mut st.out_bytes, 50);
        let p95_out = percentile(&mut st.out_bytes, 95);

        let mut list = Vec::new();
        if let Some(ms) = p95_ms
            && ms >= 1_000
        {
            list.push(Finding::from_parts(
                FindingKind::SlowCommand,
                st.runs,
                None,
                Some(ms),
                p95_out,
            ));
        }
        if let Some(bytes) = p95_out
            && bytes >= 20_000
        {
            list.push(Finding::from_parts(
                FindingKind::HeavyOutput,
                st.runs,
                None,
                p95_ms,
                Some(bytes),
            ));
        }
        if let Some(&count) = help_loop_counts.get(&command) {
            list.push(Finding::from_parts(
                FindingKind::HelpLoop,
                count,
                None,
                p95_ms,
                p95_out,
            ));
        }
        if let Some(&count) = repeat_counts.get(&command) {
            list.push(Finding::from_parts(
                FindingKind::IdenticalRepeat,
                count,
                None,
                p95_ms,
                p95_out,
            ));
        }
        for ((cmd, code), count) in &retry_counts {
            if cmd == &command {
                list.push(Finding::from_parts(
                    FindingKind::RetryAfterFailure,
                    *count,
                    code.clone(),
                    p95_ms,
                    p95_out,
                ));
            }
        }
        if !list.is_empty() {
            findings_by_command.insert(command.clone(), list);
        }

        by_command.insert(
            command,
            Figures::from_parts(
                st.runs,
                Some(st.help_pages),
                Some(st.help_before),
                Some(st.refused),
                Some(st.failed),
                p50_ms,
                p95_ms,
                p50_out,
                p95_out,
            ),
        );
    }

    (
        FiguresList::from_parts(by_command, since),
        Usage::from_parts(findings_by_command),
    )
}

fn percentile(values: &mut [u64], pct: usize) -> Option<u64> {
    if values.is_empty() {
        return None;
    }
    values.sort_unstable();
    let idx = (values.len().saturating_mul(pct)).saturating_sub(1) / 100;
    values.get(idx).copied()
}

#[cfg(test)]
mod tests {
    use super::{parse_jsonl, read_capped};

    #[test]
    fn read_capped_reads_up_to_the_limit_and_refuses_one_byte_over() {
        let dir = tempfile::tempdir().unwrap();
        let exact = dir.path().join("exact.jsonl");
        let over = dir.path().join("over.jsonl");
        std::fs::write(&exact, "12345678").unwrap();
        std::fs::write(&over, "123456789").unwrap();

        assert_eq!(read_capped(&exact, 8).as_deref(), Some("12345678"));
        assert_eq!(read_capped(&over, 8), None);
    }

    #[test]
    fn reads_usage_jsonl_skips_flightdeck_and_computes_figures() {
        let now = "2027-01-01T12:00:00Z"
            .parse::<jiff::Timestamp>()
            .unwrap()
            .as_second();
        let text = concat!(
            r#"{"schema":"shelf/usage/v1","tool":"shelf","at":"2027-01-01T11:50:00Z","ms":12,"caller":"claude-code","session":"s1","args":"a1","command":"books show","flags":["--json"],"exit":0,"out_bytes":420}"#,
            "\n",
            r#"{"schema":"shelf/usage/v1","tool":"shelf","at":"2027-01-01T11:50:10Z","ms":18,"caller":"claude-code","program":"flightdeck","session":"s1","args":"a2","command":"commands list","flags":[],"exit":0,"out_bytes":900}"#,
            "\n",
            r#"{"schema":"shelf/usage/v1","tool":"shelf","at":"2027-01-01T11:51:00Z","ms":30,"caller":"claude-code","session":"s1","args":"a3","command":"books show","flags":[],"exit":1,"code":"shelf::books::not_found","out_bytes":120}"#,
            "\n",
        );

        let snap = parse_jsonl(text, "shelf", now).unwrap();
        assert_eq!(snap.history.runs().len(), 2);
        assert_eq!(snap.history.runs()[0].session(), 1);
        assert_eq!(snap.history.runs()[0].step(), 1);
        assert_eq!(snap.history.runs()[1].code(), Some("books::not_found"));
    }
}
