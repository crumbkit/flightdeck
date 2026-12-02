#!/usr/bin/env python3
"""Writes the fake board's projects documents into projects/.

Each file is the document that `board projects list --json` or `board
projects show --path <path> --json` prints: a board/call-report/v2 whose
data.output is the plugin's answer. Every project, task, question and change in them is invented, and
every count in them follows from the items listed, so a test can compare
the page's headline with the reply.

The contract test in tests/projects.rs compares these documents with what a
real Board build prints when BOARD_BIN names one. Its KNOWN_GAPS list names
each field these documents print that Board does not print yet.

Run it from any directory: python3 tests/fixtures/board/fake/projects.py
"""

import json
from pathlib import Path

HERE = Path(__file__).resolve().parent / "projects"


def report(capability, output):
    return {
        "schema": "board/call-report/v2",
        "data": {"capability": capability, "output": output},
    }


def write(name, document):
    (HERE / name).parent.mkdir(parents=True, exist_ok=True)
    text = json.dumps(document, indent=1, ensure_ascii=False) + "\n"
    (HERE / name).write_text(text)


def task(path, title, status="open", parent=None, depth=0, **extra):
    row = {
        "path": path,
        "title": title,
        "status": status,
        "depth": depth,
        "parent": parent,
        "through": None,
        "code": None,
    }
    row.update(extra)
    return row


def missing(path):
    return {
        "path": path,
        "title": None,
        "status": None,
        "depth": 0,
        "parent": None,
        "through": None,
        "code": "board::ref::dangling",
    }


def counts(tasks, questions, decisions, changes):
    readable = [t for t in tasks if t["code"] is None]
    open_tasks = sum(1 for t in readable if t["status"] != "done")
    done_tasks = sum(1 for t in readable if t["status"] == "done")
    change_counts = None
    if changes is not None:
        live = [c for c in changes if c["phase"] != "done"]
        change_counts = {
            "open": len(live),
            "landing": sum(1 for c in live if c["phase"] == "land" and c["waits_on"] is None),
        }
    return {
        "tasks_open": open_tasks,
        "tasks_done": done_tasks,
        "questions": len(questions) if questions is not None else 0,
        "decisions": len(decisions),
        "changes": change_counts,
    }


# The project board: every section filled.
R = "/repositories/crumbkit/"
board_tasks = [
    task("/tasks/board-010-release.md", "Release Board 0.1.0 to colleagues", due="2026-11-30",
         summary="Finish the installer and Board.app frame check, then plan the release change for your approval and build it."),
    task("/tasks/board-010-installer.md", "Finish the installer for a personal board", "claimed",
         "/tasks/board-010-release.md", 1, claimed_by="session 4f1a", due="2026-11-26"),
    task("/tasks/board-010-frame-check.md", "Board.app passes its v12 frame check", "blocked",
         "/tasks/board-010-release.md", 1),
    task("/tasks/board-010-plan.md", "Plan the release change", "open", "/tasks/board-010-release.md", 1),
    task("/repos/notes-personal/tasks/getting-started.md", "Write getting-started for a newcomer", "open",
         "/tasks/board-010-release.md", 1),
    task("/repos/notes-personal/tasks/clean-account.md", "Try it on a clean user account", "open",
         "/repos/notes-personal/tasks/getting-started.md", 2),
    task("/tasks/board-010-notes.md", "Write the release notes", "done", "/tasks/board-010-release.md", 1),
    task("/tasks/session-budget.md", "Board answers within the session budget"),
    task("/tasks/changes-open-fast.md", "changes open answers in under one second", "claimed",
         "/tasks/session-budget.md", 1, claimed_by="session 9c02"),
    task("/tasks/rules-check-paths.md", "rules check reads only the paths it names", "open",
         "/tasks/session-budget.md", 1),
    task("/tasks/budget-benchmark.md", "A benchmark guards both in CI", "open", "/tasks/session-budget.md", 1),
    task("/tasks/budget-profile.md", "Profile the slowest calls", "done", "/tasks/session-budget.md", 1),
    task("/tasks/autosync.md", "Board syncs every board often and safely"),
    task("/tasks/autosync-scan.md", "Scan each push for secrets", "open", "/tasks/autosync.md", 1),
    task("/tasks/autosync-interval.md", "Sync on an interval", "done", "/tasks/autosync.md", 1),
    missing("/repos/notes-shared/tasks/tidy-the-plugin-index.md"),
]
# The plan revision that option a of the typed-refs question approves.
TYPED_REFS_PLAN = "/changes/a-task-names-its-records-in-a-typed-refs-list/plans/20261121T2310Z.md"
board_questions = [
    {
        "path": "/projects/board/questions/typed-refs-plan",
        "question": "Approve the plan for typed refs on tasks?",
        "asked": "2026-11-21T23:10:00Z",
        "blocks": "/changes/a-task-names-its-records-in-a-typed-refs-list",
        "blocked_work": None,
        "session": "session 7d3e",
        "options": [
            {"id": "a", "text": "Approve the plan for /changes/a-task-names-its-records-in-a-typed-refs-list",
             "approves": TYPED_REFS_PLAN},
            {"id": "b", "text": "Send it back with a note"},
        ],
        "recommendation": "a",
        "why": "the plan follows your 22 Nov answer and its data is signed.",
    },
    {
        "path": "/projects/board/questions/ios-in-010",
        "question": "Does the 0.1.0 release ship Board.app for iPhone as well as the Mac?",
        "asked": "2026-11-22T23:20:00Z",
        "blocks": "/changes/release-board-0-1-0",
        "blocked_work": "/tasks/board-010-release.md",
        "session": "session 4f1a",
        "options": [
            {"id": "a", "text": "Mac only; iPhone follows in 0.2.0"},
            {"id": "b", "text": "Mac and iPhone together"},
            {"id": "c", "text": "Wait and decide after the frame check passes"},
        ],
        "recommendation": "a",
        "why": "the iPhone build still fails its frame check, and colleagues use the Mac first.",
    },
]
board_decisions = [
    {"path": "/projects/board/decisions/repos-are-repository-records", "decision": "A project's repositories are repository records, never mounts", "decided": "2026-11-22T05:20:00Z", "by": "owner"},
    {"path": "/projects/board/decisions/tasks-v3-refs", "decision": "Tasks move to tasks/task/v3 with a typed refs list", "decided": "2026-11-22T04:10:00Z", "by": "owner"},
    {"path": "/projects/board/decisions/lead-merges-green-prs", "decision": "The lead merges reviewed pull requests once CI is green", "decided": "2026-11-21T02:00:00Z", "by": "owner"},
]
board_answers = [
    {"path": "/projects/board/answers/record-place", "question": "Where does a project record live?", "option": "a", "text": "/projects/<name>.md", "answered": "2026-11-22T02:58:00Z"},
    {"path": "/projects/board/answers/repos-or-mounts", "question": "Do repositories in a project name mounts or repository records?", "option": "b", "text": "repository records", "answered": "2026-11-22T02:50:00Z"},
]


def change(path, title, phase, repo, pr=None, waits_on=None, owner=False, workspace=None, touched="2026-11-23T01:18:00Z"):
    return {
        "path": path,
        "title": title,
        "phase": phase,
        "repository": R + repo,
        "pull_request": pr,
        "waits_on": waits_on,
        "owner": owner,
        "workspace": workspace,
        "touched": touched,
        "task": None,
    }


def repo(name, mounts=()):
    # Board prints path, remote and code; mounts is a field the projects
    # plugin does not print yet (KNOWN_GAPS in tests/projects.rs).
    return {"path": R + name, "remote": "crumbkit/" + name, "code": None, "mounts": list(mounts)}


board_changes = [
    change("/changes/changes-open-within-budget", "Board answers changes open within the session budget", "land", "board", 276),
    change("/changes/a-task-names-its-records-in-a-typed-refs-list", "A task names its records in a typed refs list", "plan", "board", None, "your approval", True, touched="2026-11-22T03:00:00Z"),
    change("/changes/autosync-after-a-secret-scan", "Board syncs each board after a secret scan", "build", "board", None, None, False, "board-autosync", "2026-11-23T01:22:00Z"),
    change("/changes/a-rules-checker-passes-at-zero", "A rules checker passes when a suite reports zero", "build", "board", touched="2026-11-22T23:30:00Z"),
    change("/changes/a-project-is-a-typed-record", "A project is a typed record", "plan", "board", None, "PR 0 to land first", touched="2026-11-22T02:00:00Z"),
    change("/changes/launcher-in-system-colours", "Board.app shows the launcher in system colours", "review", "board-app", 41, "a reviewer", touched="2026-11-22T22:30:00Z"),
    change("/changes/put-writes-markdown", "board put writes a Markdown path as a file", "done", "board", 268, touched="2026-11-20T17:55:00Z"),
    change("/changes/brief-hook", "The brief hook leaves prompts alone", "done", "board", 248, touched="2026-11-20T23:00:00Z"),
    change("/changes/check-names-each-degraded-entry", "board check names each degraded entry", "done", "board", 262, touched="2026-11-21T10:00:00Z"),
    change("/changes/get-reads-a-markdown-record", "board get reads a Markdown record's frontmatter", "done", "board", 265, touched="2026-11-21T16:30:00Z"),
    change("/changes/mount-update-follows-a-branch", "board mount update follows a branch", "done", "board", 270, touched="2026-11-22T09:15:00Z"),
    change("/changes/search-filters-by-type", "board search filters by record type", "done", "board", 272, touched="2026-11-22T14:40:00Z"),
]
board_show = {
    "project": {
        "path": "/projects/board.md",
        "name": "board",
        "title": "Board keeps typed records in git",
        "status": "active",
        "reason": None,
        "parent": "/projects/crumbverse.md",
        "board": "/",
        "realm": "/projects/crumbverse.md",
        "ancestors": [{"path": "/projects/crumbverse.md", "name": "crumbverse", "title": "Crumbverse tools"}],
        "body": "Board keeps typed records in git and answers within an agent's session budget.\n\n## Steps\n\n- Release 0.1.0 to colleagues.\n- Keep every call within the session budget.\n",
    },
    "repositories": [
        repo("board", [{"path": "/repos/board", "checkout": "/srv/checkouts/board", "follow": "origin/main"}]),
        repo("board-app", [{"path": "/repos/board-app", "checkout": "/srv/checkouts/board-app", "follow": "origin/main"}]),
        repo("homebrew-tap"),
    ],
    "children": [
        {"path": "/projects/projects-plugin.md", "name": "projects-plugin", "title": "Projects are typed records", "status": "active", "tasks_open": 6, "questions": 1},
    ],
    "tasks": board_tasks,
    "questions": board_questions,
    "decisions": board_decisions,
    "answers": board_answers,
    "records": [{"path": "/projects/board/notes.md", "type": None}],
    "changes": board_changes,
    "evals": {"unavailable": "projects::evals::unlinked"},
    "workspaces": {"unavailable": "projects::workspaces::unlinked"},
    "counts": counts(board_tasks, board_questions, board_decisions, board_changes),
    "last_activity": "2026-11-23T01:18:00Z",
}

# The project flightdeck: changes and workspaces not linked yet, questions
# that timed out on this poll, a repository no mount names and a task no
# mount reaches.
flightdeck_tasks = [
    task("/tasks/flightdeck-projects.md", "Flightdeck shows each project"),
    task("/tasks/flightdeck-projects-list.md", "The Projects page lists every realm", "open", "/tasks/flightdeck-projects.md", 1),
    task("/tasks/flightdeck-projects-show.md", "The project page reads one call", "open", "/tasks/flightdeck-projects.md", 1),
    task("/tasks/flightdeck-phone.md", "The project pages fit a phone", "open", "/tasks/flightdeck-projects.md", 1),
    task("/tasks/flightdeck-workflows.md", "Flightdeck draws each workflow"),
    task("/tasks/flightdeck-workflow-dots.md", "Each open change is a dot on its phase", "open", "/tasks/flightdeck-workflows.md", 1),
    task("/tasks/flightdeck-workflow-phone.md", "The run sheet fits a phone", "open", "/tasks/flightdeck-workflows.md", 1),
    task("/tasks/flightdeck-compliance.md", "Flightdeck shows each repository's rules", "open"),
    task("/tasks/flightdeck-compliance-runs.md", "Each run shows its failing rules", "open", "/tasks/flightdeck-compliance.md", 1),
    missing("/repos/notes-shared/tasks/flightdeck-cost-card.md"),
]
flightdeck_show = {
    "project": {
        "path": "/projects/flightdeck.md",
        "name": "flightdeck",
        "title": "Flightdeck runs and inspects everything from one place",
        "status": "active",
        "reason": None,
        "parent": "/projects/crumbverse.md",
        "board": "/",
        "realm": "/projects/crumbverse.md",
        "ancestors": [{"path": "/projects/crumbverse.md", "name": "crumbverse", "title": "Crumbverse tools"}],
        "body": None,
    },
    "repositories": [
        repo("flightdeck", [{"path": "/repos/flightdeck", "checkout": "/srv/checkouts/flightdeck", "follow": None}]),
        repo("jumpgate"),
    ],
    "children": [],
    "tasks": flightdeck_tasks,
    "questions": {"unavailable": "plans::open::timeout"},
    "decisions": [],
    "answers": [],
    "records": [],
    "changes": {"unavailable": "projects::changes::unlinked"},
    "evals": {"unavailable": "projects::evals::unlinked"},
    "workspaces": {"unavailable": "projects::workspaces::unlinked"},
    "counts": dict(counts(flightdeck_tasks, None, [], None), questions=2),
    "last_activity": "2026-11-23T00:30:00Z",
}

# The project weekly-list, in the board mounted at /team.
weekly_tasks = [
    task("/team/tasks/weekly-list.md", "Publish the reading list every Friday"),
    task("/team/tasks/weekly-list-feed.md", "The list has a feed", "open", "/team/tasks/weekly-list.md", 1),
    task("/team/tasks/weekly-list-archive.md", "Each week stays in an archive", "open", "/team/tasks/weekly-list.md", 1),
    task("/team/tasks/weekly-list-template.md", "One template for every week", "open", "/team/tasks/weekly-list.md", 1),
]
weekly_questions = [
    {"path": "/team/projects/weekly-list/questions/friday-or-monday", "question": "Does the list publish on Friday or Monday?", "asked": "2026-11-22T23:30:00Z", "blocks": None, "session": None, "options": [{"id": "friday", "text": "Friday"}, {"id": "monday", "text": "Monday"}], "recommendation": None, "why": None},
]
weekly_changes = [
    change("/team/changes/a-feed-for-the-list", "The reading list has a feed", "build", "reading-list"),
]
weekly_show = {
    "project": {
        "path": "/team/projects/weekly-list.md",
        "name": "weekly-list",
        "title": "The shared reading list publishes weekly",
        "status": "active",
        "reason": None,
        "parent": "/team/projects/reading-group.md",
        "board": "/team",
        "realm": "/team/projects/reading-group.md",
        "ancestors": [{"path": "/team/projects/reading-group.md", "name": "reading-group", "title": "The reading group"}],
        "body": None,
    },
    "repositories": [repo("reading-list")],
    "children": [],
    "tasks": weekly_tasks,
    "questions": weekly_questions,
    "decisions": [],
    "answers": [],
    "records": [],
    "changes": weekly_changes,
    "evals": {"unavailable": "projects::evals::unlinked"},
    "workspaces": {"unavailable": "projects::workspaces::unlinked"},
    "counts": counts(weekly_tasks, weekly_questions, [], weekly_changes),
    "last_activity": "2026-11-22T23:30:00Z",
}

# The realm home: no parent, no repository, no task and nothing in its
# folder, so no last activity.
home_show = {
    "project": {
        "path": "/projects/home.md",
        "name": "home",
        "title": "Home",
        "status": "active",
        "reason": None,
        "parent": None,
        "board": "/",
        "realm": "/projects/home.md",
        "ancestors": [],
        "body": "# Home\n",
    },
    "repositories": [],
    "children": [
        {"path": "/projects/dotfiles.md", "name": "dotfiles", "title": "Dotfiles set up a new Mac in one run", "status": "active", "tasks_open": 3, "questions": 0},
    ],
    "tasks": [],
    "questions": [],
    "decisions": [],
    "answers": [],
    "records": [],
    "changes": {"unavailable": "projects::changes::unlinked"},
    "evals": {"unavailable": "projects::evals::unlinked"},
    "workspaces": {"unavailable": "projects::workspaces::unlinked"},
    "counts": counts([], [], [], None),
    "last_activity": None,
}


def listed(show=None, **row):
    base = {
        "parent": None,
        "repos": [],
        "paused_reason": None,
        "board": "/",
        "counts": {"tasks_open": 0, "tasks_done": 0, "questions": 0, "changes": {"open": 0, "landing": 0}},
        "last_activity": None,
    }
    base.update(row)
    if show is not None:
        project = show["project"]
        base.update(
            path=project["path"],
            name=project["name"],
            title=project["title"],
            status=project["status"],
            board=project["board"],
            realm=project["realm"],
            parent=project["parent"],
            repos=[repo["path"] for repo in show["repositories"]],
            counts={k: v for k, v in show["counts"].items() if k != "decisions"},
            last_activity=show["last_activity"],
        )
    return base


def simple(path, name, title, realm, parent, status="active", board="/", **extra):
    return listed(path=path, name=name, title=title, status=status, realm=realm, parent=parent, board=board, **extra)


CV = "/projects/crumbverse.md"
HOME = "/projects/home.md"
RG = "/team/projects/reading-group.md"
projects = [
    simple(CV, "crumbverse", "Crumbverse tools", CV, None, last_activity="2026-11-23T01:18:00Z"),
    listed(board_show),
    simple("/projects/projects-plugin.md", "projects-plugin", "Projects are typed records", CV, "/projects/board.md",
           repos=[R + "board"], counts={"tasks_open": 6, "tasks_done": 1, "questions": 1, "changes": {"open": 2, "landing": 0}},
           last_activity="2026-11-23T00:50:00Z"),
    listed(flightdeck_show),
    simple("/projects/multiverse.md", "multiverse", "Multiverse runs each task in its own workspace", CV, CV,
           repos=[R + "multiverse"], counts={"tasks_open": 5, "tasks_done": 8, "questions": 0, "changes": {"open": 1, "landing": 0}},
           last_activity="2026-11-22T10:00:00Z"),
    simple("/projects/deadband.md", "deadband", "Deadband keeps a busy Mac usable", CV, CV,
           repos=[R + "deadband"], counts={"tasks_open": 2, "tasks_done": 6, "questions": 0, "changes": {"open": 0, "landing": 0}},
           last_activity="2026-11-20T09:00:00Z"),
    simple("/projects/shelf.md", "shelf", "Shelf keeps a reading list", CV, CV, status="done",
           repos=[R + "shelf"], counts={"tasks_open": 0, "tasks_done": 12, "questions": 0, "changes": {"open": 0, "landing": 0}},
           last_activity="2026-10-02T09:00:00Z"),
    simple(HOME, "home", "Home", HOME, None),
    simple("/projects/dotfiles.md", "dotfiles", "Dotfiles set up a new Mac in one run", HOME, HOME,
           repos=[R + "dotfiles"], counts={"tasks_open": 3, "tasks_done": 4, "questions": 0, "changes": {"open": 0, "landing": 0}},
           last_activity="2026-11-18T09:00:00Z"),
    simple("/projects/notes-sync.md", "notes-sync", "Notes sync between both Macs", HOME, HOME, status="paused",
           paused_reason="waits on the second Mac's rebuild",
           counts={"tasks_open": 2, "tasks_done": 0, "questions": 0, "changes": {"open": 0, "landing": 0}},
           last_activity="2026-11-09T09:00:00Z"),
    simple("/projects/old-blog.md", "old-blog", "The old blog moves to static pages", HOME, HOME, status="dropped",
           paused_reason="nobody reads it",
           counts={"tasks_open": 0, "tasks_done": 2, "questions": 0, "changes": {"open": 0, "landing": 0}},
           last_activity="2026-09-01T09:00:00Z"),
    simple(RG, "reading-group", "The reading group", RG, None, board="/team", last_activity="2026-11-22T23:30:00Z"),
    listed(weekly_show),
]

write("list.json", report("list", {"projects": projects, "unreadable": []}))
write("board.json", report("show", board_show))
write("flightdeck.json", report("show", flightdeck_show))
# The flightdeck project as Board shows it on a poll whose plans plugin
# answered: its two questions, which FAKE_BOARD_STATE gives on the first
# show only, so the page has a last good list once they time out.
flightdeck_questions = [
    {"path": "/projects/flightdeck/questions/project-page-surface", "question": "Which surface hosts the project page?",
     "asked": "2026-11-22T21:00:00Z", "blocks": None, "blocked_work": None, "session": "session 2b7c",
     "options": [{"id": "a", "text": "Flightdeck"}, {"id": "b", "text": "Board.app"}], "recommendation": "a", "why": None},
    {"path": "/projects/flightdeck/questions/eval-in-production", "question": "What does an eval in production mean?",
     "asked": "2026-11-22T22:10:00Z", "blocks": None, "blocked_work": None, "session": "session 2b7c",
     "options": [{"id": "a", "text": "A suite run on the deployed build"}, {"id": "b", "text": "Not yet decided"}],
     "recommendation": None, "why": None},
]
write("flightdeck_first.json", report("show", dict(flightdeck_show, questions=flightdeck_questions)))
write("team_weekly-list.json", report("show", weekly_show))
write("home.json", report("show", home_show))

# `board get <question> --json` of each question, as a plans/question/v2
# record, which the answer button reads to check the change it approves.
# typed-refs-rework is in no show: its option b's text mentions a change
# that it does not approve.
rework = {
    "path": "/projects/board/questions/typed-refs-rework",
    "question": "Approve the plan for typed refs, or rework it?",
    "asked": "2026-11-22T23:40:00Z",
    "blocks": None,
    "session": None,
    "options": [
        {"id": "a", "text": "Approve the plan", "approves": TYPED_REFS_PLAN},
        {"id": "b", "text": "No, rework /changes/typed-refs-rework first"},
    ],
    "recommendation": "a",
    "why": None,
}


def record(question):
    fields = {"$type": "plans/question/v2", "by": {"session": "local_0a1b"}, "status": "open"}
    for key in ("question", "asked", "options", "recommendation", "why", "blocks"):
        if question[key] is not None:
            fields[key] = question[key]
    return {
        "schema": "board/get-report/v2",
        "data": [{"location": {"display": question["path"]}, "record": fields}],
        "failures": [],
    }


for question in board_questions + weekly_questions + [rework]:
    key = question["path"].lstrip("/").replace("/", "_")
    write("get/" + key + ".json", record(question))
