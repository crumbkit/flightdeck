//! A scratch board for the contract tests of the projects pages, read with a
//! real Board build, and the comparison of a fake document's shape with the
//! shape of what that build prints.
//!
//! The scratch board lives in a temporary directory with its own `HOME`
//! and XDG folders, so the build never reads or writes the person's own
//! configuration, data or cache. It holds a realm `home`, its child `tool`
//! and `tool`'s paused child `old`. `tool` names a repository record and
//! two root tasks: one that a person owns and is due, with a done task below
//! it, and one that no file holds. Its folder holds a waiting question with
//! two options, a typed question whose option approves a plan, a decision
//! by a person and one by an agent, an answer whose question no file
//! holds, a withdrawn question, and a Markdown file that is no record. A
//! task that no project names and nobody holds waits to be claimed.

#![expect(
    clippy::disallowed_methods,
    reason = "the scratch board needs git and the Board build to run"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::Value;

/// The variable that names another Board build for the contract tests, such
/// as a release to compare with the pinned one.
pub(crate) const BOARD_BIN: &str = "BOARD_BIN";

/// Returns the Board build that `BOARD_BIN` names, or else the one that
/// `scripts/install-test-tools.sh` installs, and fails the test when the
/// script has not run.
pub(crate) fn board_bin() -> PathBuf {
    if let Some(named) = std::env::var_os(BOARD_BIN).filter(|value| !value.is_empty()) {
        return PathBuf::from(named);
    }
    let pinned = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/test-tools/bin")
        .join(format!("board{}", std::env::consts::EXE_SUFFIX));
    assert!(
        pinned.is_file(),
        "{} is missing; run scripts/install-test-tools.sh to install the pinned Board",
        pinned.display()
    );
    pinned
}

/// A scratch board in a temporary directory, with its own home and XDG
/// folders.
pub(crate) struct Scratch {
    root: tempfile::TempDir,
    bin: PathBuf,
}

/// The records the scratch board holds, by path below the board.
const RECORDS: &[(&str, &str)] = &[
    (
        "projects/home.md",
        "---\n$type: projects/project/v1\ntitle: Home\nstatus: active\n---\n# Home\n",
    ),
    (
        "projects/tool.md",
        "---\n$type: projects/project/v1\ntitle: The tool ships\nstatus: active\nparent: /projects/home.md\nrepositories: [\"/repositories/crumbkit/tool\"]\ntasks: [\"/tasks/release.md\", \"/tasks/gone.md\"]\n---\n# The tool ships\n\nThe brief.\n",
    ),
    (
        "projects/old.md",
        "---\n$type: projects/project/v1\ntitle: Old work\nstatus: paused\nreason: Waits on the tool\nparent: /projects/tool.md\n---\n",
    ),
    (
        "repositories/crumbkit/tool.json",
        r#"{"$type": "board/repo/v2", "remote": "crumbkit/tool"}"#,
    ),
    (
        "tasks/release.md",
        "---\n$type: tasks/task/v3\ntitle: Release the tool\nstatus: open\nowner: {\"person\": \"ana\"}\ndue: 2026-12-24\n---\nShip it.\n",
    ),
    (
        "tasks/spare.md",
        "---\n$type: tasks/task/v3\ntitle: Tidy the docs\nstatus: open\n---\n",
    ),
    (
        "tasks/installer.md",
        "---\n$type: tasks/task/v3\ntitle: Finish the installer\nstatus: done\nowner: {\"session\": \"local_0a1b\"}\nparent: /tasks/release.md\n---\n",
    ),
    (
        "projects/tool/decisions/plugin.json",
        r#"{"$type": "plans/decision/v1", "decision": "Ship a plugin", "why": "One record", "by": {"person": "ana"}, "decided": "2026-11-30T09:00:00Z"}"#,
    ),
    (
        "projects/tool/decisions/names.json",
        r#"{"$type": "plans/decision/v1", "decision": "Keep the names", "why": "People know them", "by": {"agent": "release-agent", "session": "local_0a1b"}, "decided": "2026-11-29T09:00:00Z"}"#,
    ),
    (
        "projects/tool/answers/lost.json",
        r#"{"$type": "plans/answer/v1", "question": "/projects/tool/questions/lost", "words": "Keep the old names", "answered": "2026-11-30T12:00:00Z"}"#,
    ),
    (
        "projects/tool/questions/way.json",
        r#"{"$type": "plans/question/v1", "question": "Which way?", "by": {"session": "local_0a1b"}, "asked": "2026-11-30T10:00:00Z", "status": "open", "options": [{"id": "a", "text": "This way"}, {"id": "b", "text": "That way"}], "recommendation": "a", "why": "It is shorter."}"#,
    ),
    (
        "projects/tool/questions/plan.json",
        r#"{"$type": "plans/question/v2", "question": "Approve the plan?", "by": {"session": "local_0a1b"}, "asked": "2026-11-30T11:00:00Z", "status": "open", "options": [{"id": "yes", "text": "Approve it", "approves": "/changes/tool-ships/plans/r1.md"}, {"id": "no", "text": "No, rework /changes/other first"}], "recommendation": "yes"}"#,
    ),
    (
        "projects/tool/questions/settled.json",
        r#"{"$type": "plans/question/v1", "question": "Whose names?", "by": {"session": "local_0a1b"}, "asked": "2026-11-28T10:00:00Z", "status": "withdrawn"}"#,
    ),
    ("projects/tool/notes.md", "# Notes\n"),
];

impl Scratch {
    /// Makes the scratch board with `bin`: `board init`, the projects,
    /// tasks and plans plugins enabled, and the records committed.
    pub(crate) fn new(bin: PathBuf) -> Self {
        let root = tempfile::tempdir().unwrap();
        let scratch = Self { root, bin };
        for folder in ["home", "config", "data", "cache", "board"] {
            std::fs::create_dir_all(scratch.root.path().join(folder)).unwrap();
        }
        scratch.git(&["init", "--quiet"]);
        scratch.git(&["config", "user.name", "Contract"]);
        scratch.git(&["config", "user.email", "contract@example.invalid"]);
        scratch.board_ok(&["init"]);
        for plugin in ["projects", "tasks", "plans"] {
            scratch.board_ok(&["plugin", "enable", plugin]);
        }
        for (path, text) in RECORDS {
            let file = scratch.board().join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        scratch.git(&["add", "--all"]);
        scratch.git(&["commit", "--quiet", "--message", "seed"]);
        scratch
    }

    /// The board's directory.
    pub(crate) fn board(&self) -> PathBuf {
        self.root.path().join("board")
    }

    /// The Board build.
    pub(crate) fn bin(&self) -> &Path {
        &self.bin
    }

    /// The variables that point home and the XDG folders into the scratch
    /// directory.
    pub(crate) fn vars(&self) -> Vec<(&'static str, PathBuf)> {
        let at = |folder: &str| self.root.path().join(folder);
        vec![
            ("HOME", at("home")),
            ("XDG_CONFIG_HOME", at("config")),
            ("XDG_DATA_HOME", at("data")),
            ("XDG_CACHE_HOME", at("cache")),
            ("XDG_STATE_HOME", at("home")),
        ]
    }

    /// A command that runs `program` in the board with the scratch
    /// variables and nothing else of the caller's environment but `PATH`.
    fn command(&self, program: &Path) -> Command {
        let mut command = Command::new(program);
        command
            .current_dir(self.board())
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .stdin(Stdio::null());
        for (name, value) in self.vars() {
            command.env(name, value);
        }
        command
    }

    fn git(&self, args: &[&str]) {
        let ran = self.command(Path::new("git")).args(args).output().unwrap();
        assert!(ran.status.success(), "git {args:?}: {ran:?}");
    }

    fn board_ok(&self, args: &[&str]) {
        let ran = self.command(&self.bin).args(args).output().unwrap();
        assert!(ran.status.success(), "board {args:?}: {ran:?}");
    }

    /// Runs the Board build with `args` and returns the JSON document it
    /// printed, which must exit 0.
    pub(crate) fn board_json(&self, args: &[&str]) -> Value {
        let ran = self.command(&self.bin).args(args).output().unwrap();
        assert!(ran.status.success(), "board {args:?}: {ran:?}");
        serde_json::from_slice(&ran.stdout).unwrap()
    }

    /// Runs `program` with `args` and the scratch variables, `PATH` as
    /// given, and `vars`.
    pub(crate) fn run(
        &self,
        program: &Path,
        args: &[&str],
        vars: &[(&str, &Path)],
    ) -> std::process::Output {
        let mut command = self.command(program);
        command.args(args);
        for (name, value) in vars {
            command.env(name, value);
        }
        command.output().unwrap()
    }
}

/// The JSON types seen at each field of one or more documents, by a path
/// such as `data.output.projects[].counts.questions`. A section that Board
/// could not fill, an object with the one field `unavailable`, is the type
/// `unavailable` and is not walked into.
pub(crate) type Shapes = BTreeMap<String, BTreeSet<&'static str>>;

/// Adds the shape of `value`, at `at`, to `shapes`.
pub(crate) fn shape(value: &Value, at: &str, shapes: &mut Shapes) {
    let kind = match value {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(fields) if fields.len() == 1 && fields.contains_key("unavailable") => {
            "unavailable"
        }
        Value::Object(_) => "object",
    };
    shapes.entry(at.to_owned()).or_default().insert(kind);
    match value {
        Value::Array(items) => {
            for item in items {
                shape(item, &format!("{at}[]"), shapes);
            }
        }
        Value::Object(fields) if kind == "object" => {
            for (key, field) in fields {
                shape(field, &format!("{at}.{key}"), shapes);
            }
        }
        _ => {}
    }
}

/// Returns each way the fake documents' shape `fake` departs from the real
/// build's shape `real`, one sentence per field:
///
/// - a field the fake prints and the build never prints;
/// - a field whose types in the fake and in the build share none, nulls
///   aside;
/// - a field the build prints as null where the fake never does, which a
///   reader that requires a value cannot read.
///
/// A field below a section that the build only ever leaves unfilled is not
/// compared, because the build gives no shape for it yet. A field that only
/// the build prints is not a departure: flightdeck ignores fields it does
/// not read.
pub(crate) fn departures(fake: &Shapes, real: &Shapes) -> Vec<String> {
    let unfilled: Vec<&String> = real
        .iter()
        .filter(|(_, kinds)| kinds.len() == 1 && kinds.contains("unavailable"))
        .map(|(path, _)| path)
        .collect();
    let mut found = Vec::new();
    for (path, fake_kinds) in fake {
        if unfilled.iter().any(|section| {
            path.starts_with(&format!("{section}.")) || path.starts_with(&format!("{section}[]"))
        }) {
            continue;
        }
        let Some(real_kinds) = real.get(path) else {
            found.push(format!("{path}: Board prints no such field"));
            continue;
        };
        let values = |kinds: &BTreeSet<&'static str>| -> BTreeSet<&'static str> {
            kinds
                .iter()
                .copied()
                .filter(|kind| !["null", "unavailable"].contains(kind))
                .collect()
        };
        let (fake_values, real_values) = (values(fake_kinds), values(real_kinds));
        if !fake_values.is_empty()
            && !real_values.is_empty()
            && fake_values.is_disjoint(&real_values)
        {
            found.push(format!(
                "{path}: Board prints {real_values:?} where the fake prints {fake_values:?}"
            ));
        }
        if real_kinds.contains("null") && !fake_kinds.contains("null") {
            found.push(format!(
                "{path}: Board prints null where the fake never does"
            ));
        }
    }
    found
}
