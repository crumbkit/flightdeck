#!/usr/bin/env python3
"""Writes the fake board's journeys documents from the records beside it.

The records under journeys/records/<app>/ are invented journeys of the test
tools shelf and reading. This script writes, under journeys/:

- records.json: `board query` of every journeys/journey/v1 record, with a
  steps record and a nested board's journey that flightdeck must skip.
- tree-<app>.json and tree-<app>-entries.json: `board call journeys.tree
  --app <app>`, without and with `--entries`, in the shape of the journeys
  plugin's `tree` capability. The trees and run results are written here by
  hand, because the fake board runs no plugin.
- get/<key>.json: `board get --json` of each record, and of each run's
  evidence: a journey's `steps` record, each command's output, and each
  screenshot of a failed step, as base64. One output file is left out, as
  a board that lacks it would.

It writes the run folders that a runner on this Mac keeps, under
tests/fixtures/data/journeys/<board>/<app>/<journey>/<UTC time>/, with
each run's steps.json and every screenshot, passed or failed, from
journeys/shots/, which shots.mjs draws. Only the run of
open-todays-reading has a folder, so mark-an-entry-read's passing step
shows an empty frame.

It also writes ui/tests/fixtures/journeys.json, the reply of `GET
/api/journeys` from a flightdeck that holds shelf, which the route test
compares with what the server sends.

Run it after you change a record, then format the page's copy:
python3 tests/fixtures/board/fake/journeys.py && (cd ui && pnpm run fix)
"""

import base64
import json
import shutil
from pathlib import Path

HERE = Path(__file__).parent / "journeys"
RECORDS = HERE / "records"
SHOTS = HERE / "shots"
DATA = Path(__file__).parents[2] / "data" / "journeys"


def run(app: str, stamp: str) -> str:
    return f"/suites/journeys-{app}/runs/{stamp}"


def last(app, stamp, outcome, finished, note, case):
    return {
        "run": run(app, stamp),
        "outcome": outcome,
        "finished": finished,
        "note": note,
        "evidence": f"/suites/journeys-{app}/evidence/{stamp}/{case}/steps",
    }


def title_of(path: Path) -> str:
    for line in path.read_text().splitlines():
        if line.startswith("title: "):
            return line[len("title: ") :]
    raise SystemExit(f"{path} has no title")


def journey(app, name, surface, changes, result):
    path = RECORDS / app / f"{name}.md"
    return {
        "kind": "journey",
        "name": name,
        "path": f"/journeys/{app}/{name}.md",
        "title": title_of(path),
        "journeys": 1,
        "children": [],
        "journey": {"surface": surface, "changes": changes, "last": result},
    }


def branch(kind, name, title, children, path=None):
    return {
        "kind": kind,
        "name": name,
        "path": path,
        "title": title,
        "journeys": sum(child["journeys"] for child in children),
        "journey": None,
        "children": children,
    }


SHELF_RUN = "20261222T0300Z-5e1f"
SHELF_FINISHED = "2026-12-22T03:04:10Z"


def shelf_result(case, outcome, note=None):
    return last("shelf", SHELF_RUN, outcome, SHELF_FINISHED, note, case)


def shelf_tree():
    steps = RECORDS / "shelf" / "steps" / "find-a-book.md"
    find = branch(
        "steps",
        "find-a-book",
        title_of(steps),
        [
            branch(
                "step",
                "show-the-book",
                "Show the book",
                [
                    journey(
                        "shelf",
                        "a-missing-book-is-named",
                        "cli",
                        "reads",
                        shelf_result(
                            "a-missing-book-is-named",
                            "fail",
                            "product defect at step show-a-book-that-does-not-exist: "
                            "expect: The failure names the id 999999 and says how to list the books.",
                        ),
                    ),
                    journey(
                        "shelf",
                        "read-a-books-details",
                        "cli",
                        "reads",
                        shelf_result("read-a-books-details", "pass"),
                    ),
                ],
            ),
            journey(
                "shelf",
                "page-through-a-long-shelf",
                "cli",
                "reads",
                shelf_result(
                    "page-through-a-long-shelf",
                    "skipped",
                    "blocked: at step read-the-next-page: the runner's shelf holds one page of books",
                ),
            ),
        ],
        path="/journeys/shelf/steps/find-a-book.md",
    )
    listed = branch(
        "entry",
        "shelf books list",
        None,
        [find, journey("shelf", "an-empty-shelf-says-so", "cli", "reads", None)],
    )
    removed = branch(
        "entry",
        "shelf books remove",
        None,
        [
            journey(
                "shelf",
                "remove-a-book-and-see-it-gone",
                "cli",
                "writes",
                shelf_result(
                    "remove-a-book-and-see-it-gone",
                    "fail",
                    "environment defect at step remove-the-book: "
                    "? 0: the scratch shelf's file was locked by another process",
                ),
            )
        ],
    )
    return [listed, removed]


def reading_tree():
    stamp = "20261221T2200Z-0b9c"
    finished = "2026-12-21T22:01:30Z"
    return [
        branch(
            "entry",
            "/",
            None,
            [
                branch(
                    "step",
                    "open-the-page",
                    "Open the page",
                    [
                        journey(
                            "reading",
                            "mark-an-entry-read",
                            "web",
                            "writes",
                            last(
                                "reading",
                                stamp,
                                "fail",
                                finished,
                                "journey defect at step mark-the-first-entry-read: "
                                'see: text "1 entry left": the page says "1 entry to read"',
                                "mark-an-entry-read",
                            ),
                        ),
                        journey(
                            "reading",
                            "open-todays-reading",
                            "web",
                            "reads",
                            last("reading", stamp, "pass", finished, None, "open-todays-reading"),
                        ),
                    ],
                )
            ],
        )
    ]


def output(app, tree, gaps):
    return {
        "app": app,
        "folder": f"/journeys/{app}",
        "journeys": sum(node["journeys"] for node in tree),
        "tree": tree,
        "gaps": gaps,
        "problems": [],
    }


def call_report(out):
    return {
        "schema": "board/call-report/v2",
        "data": {"capability": "tree", "output": out, "plugin": "journeys", "warnings": []},
        "failures": [],
    }


def write(path: Path, document) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(document, indent=2, ensure_ascii=False) + "\n")


def check(line, ok=True, **more):
    return {"line": line, "ok": ok, **more}


def command(text, status, stdout="", stderr=""):
    return {"command": text, "status": status, "stdout": stdout, "stderr": stderr, "truncated": False}


def step(id, verdict, checks, commands=None, **more):
    out = {"id": id, "verdict": verdict, "checks": checks, **more}
    if commands is not None:
        out["commands"] = commands
    return out


BOOKS = json.dumps(
    {
        "schema": "shelf/books-list/v1",
        "data": [
            {"id": 41, "title": "The garden at night", "author": "Ana Ferreira"},
            {"id": 42, "title": "Rope and knots", "author": "Tomas Lind"},
        ],
    },
    indent=2,
)
GARDEN = json.dumps(
    {"schema": "shelf/books-list/v1", "data": [{"id": 41, "title": "The garden at night"}]}
)
DETAILS = "\n".join(
    ["The garden at night", "by Ana Ferreira", ""]
    + [f"Chapter {n}: {name}" for n, name in enumerate(
        ["Dusk", "Moths", "The pond", "Owls", "Frost", "Lanterns", "The gate", "Rain",
         "Snails", "The wall", "Stars", "Foxes", "Hedgehogs", "Dew", "The bench",
         "Bats", "Midnight", "First light", "Birdsong", "Morning"], start=1)]
) + "\n"


def runs():
    """Each run's state as the runner's steps.json holds it, by app, run and case."""
    found = [
        step("list-the-books-on-the-shelf", "pass",
             [check("1: ? 0", got=0), check('json: /schema = "shelf/books-list/v1"', got=["shelf/books-list/v1"])],
             [command("shelf books list --json", 0, BOOKS)], **{"from": "/journeys/shelf/steps/find-a-book.md"}),
        step("find-the-book-by-a-word-of-its-title", "pass",
             [check("1: ? 0", got=0), check("keep: book = /data/0/id", got=[41])],
             [command("shelf books list --json --title garden", 0, GARDEN)],
             **{"from": "/journeys/shelf/steps/find-a-book.md"}),
    ]
    shelf_started = "2026-12-22T03:04:02Z"
    reading_started = "2026-12-21T22:01:12Z"
    return [
        ("shelf", SHELF_RUN, "a-missing-book-is-named", {
            "journey": "/journeys/shelf/a-missing-book-is-named.md",
            "changes": "reads", "started": shelf_started, "finished": SHELF_FINISHED,
            "vars": {"book": 41, "word": "garden"},
            "steps": found + [
                step("show-the-book", "pass", [check("1: ? 0", got=0)],
                     [command("shelf books show 41", 0, "The garden at night\nby Ana Ferreira\n")]),
                step("show-a-book-that-does-not-exist", "fail",
                     [check("1: ? 1", got=1),
                      check("expect: The failure names the id 999999 and says how to list the books.", False)],
                     [command("shelf books show 999999", 1, "", "error: no such book\n  code: shelf::books::not_found\n")],
                     cause="product"),
            ],
        }),
        ("shelf", SHELF_RUN, "read-a-books-details", {
            "journey": "/journeys/shelf/read-a-books-details.md",
            "changes": "reads", "started": shelf_started, "finished": SHELF_FINISHED,
            "steps": found + [
                step("show-the-book", "pass",
                     [check("1: ? 0", got=0), check("expect: The details name the book's title and its author.")],
                     [command("shelf books show 41", 0, DETAILS)]),
            ],
        }),
        # The shelf's file was locked, so the run stopped at its first step
        # and never reached the list.
        ("shelf", SHELF_RUN, "remove-a-book-and-see-it-gone", {
            "journey": "/journeys/shelf/remove-a-book-and-see-it-gone.md",
            "changes": "writes", "started": shelf_started, "finished": SHELF_FINISHED,
            "vars": {"book": 43},
            "steps": [
                step("remove-the-book", "fail",
                     [check("1: ? 0", False, got=1)],
                     [command("shelf books remove 43 --yes", 1, "",
                              "error: the shelf's file is locked by another process\n")],
                     cause="environment"),
            ],
        }),
        ("reading", "20261221T2200Z-0b9c", "open-todays-reading", {
            "journey": "/journeys/reading/open-todays-reading.md",
            "changes": "reads", "started": reading_started, "finished": "2026-12-21T22:01:30Z",
            "steps": [
                step("open-the-page", "pass", [check('see: heading "Today"'), check("shot: today", file="today.png")]),
                step("read-the-first-entry", "pass", [check('see: heading "Entry"'), check("shot: entry", file="entry.png")]),
                step("go-back-to-today-s-list", "pass", [check('see: heading "Today"')]),
            ],
        }),
        ("reading", "20261221T2200Z-0b9c", "mark-an-entry-read", {
            "journey": "/journeys/reading/mark-an-entry-read.md",
            "changes": "writes", "started": reading_started, "finished": "2026-12-21T22:01:30Z",
            "steps": [
                step("open-the-page", "pass", [check('see: heading "Today"'), check("shot: today-before", file="today-before.png")]),
                step("mark-the-first-entry-read", "fail",
                     [check('see: text "1 entry left"', False), check("shot: today-after", file="today-after.png")],
                     cause="journey"),
            ],
        }),
    ]


# The one output file the fake board lacks, as a board that lost it would.
LOST = "/suites/journeys-shelf/evidence/20261222T0300Z-5e1f/a-missing-book-is-named/show-the-book/1.stdout"


def get_report(entry):
    return {"schema": "board/get-report/v2", "data": [{"blob": "0" * 40, **entry}]}


def evidence() -> None:
    """Writes each run's evidence as the plugin's record puts it, and the
    run folder of open-todays-reading."""
    if DATA.exists():
        shutil.rmtree(DATA)
    for app, stamp, case, state in runs():
        base = f"/suites/journeys-{app}/evidence/{stamp}/{case}"
        steps = []
        for each in state["steps"]:
            copy = dict(each)
            if "commands" in each:
                copy["commands"] = []
                for n, cmd in enumerate(each["commands"], start=1):
                    kept = {k: v for k, v in cmd.items() if k not in ("stdout", "stderr")}
                    for stream in ("stdout", "stderr"):
                        path = f"{base}/{each['id']}/{n}.{stream}"
                        if cmd[stream]:
                            kept[stream] = path
                            if path != LOST:
                                write(HERE / "get" / f"{path.lstrip('/').replace('/', '_')}.json",
                                      get_report({"text": cmd[stream]}))
                        else:
                            kept[stream] = None
                    copy["commands"].append(kept)
            steps.append(copy)
            if each["verdict"] == "fail":
                for c in each["checks"]:
                    if c.get("file"):
                        key = f"{base}/{c['file']}".lstrip("/").replace("/", "_")
                        data = base64.b64encode((SHOTS / c["file"]).read_bytes()).decode()
                        write(HERE / "get" / f"{key}.json", get_report({"base64": data}))
        record = dict(state, steps=steps)
        text = json.dumps(record, indent=2, ensure_ascii=False) + "\n"
        write(HERE / "get" / f"{base.lstrip('/').replace('/', '_')}_steps.json", get_report({"text": text}))
        if case == "open-todays-reading":
            folder = DATA / "home" / app / case / state["started"].replace("-", "").replace(":", "")
            write(folder / "steps.json", state)
            for each in state["steps"]:
                for c in each["checks"]:
                    if c.get("file"):
                        shutil.copy(SHOTS / c["file"], folder / c["file"])


def main() -> None:
    evidence()
    write(HERE / "tree-shelf.json", call_report(output("shelf", shelf_tree(), None)))
    # The shelf model's own commands, less the ones journeys start at or
    # cover and crumbkit's built-in commands, which the model marks.
    write(
        HERE / "tree-shelf-entries.json",
        call_report(output("shelf", shelf_tree(), ["shelf books summarize"])),
    )
    write(HERE / "tree-reading.json", call_report(output("reading", reading_tree(), None)))
    write(
        Path(__file__).parents[4] / "ui" / "tests" / "fixtures" / "journeys.json",
        {
            "schema": "flightdeck/journeys/v1",
            "tool": "shelf",
            "apps": [
                output("reading", reading_tree(), None),
                output("shelf", shelf_tree(), ["shelf books summarize"]),
            ],
        },
    )
    rows = []
    for path in sorted(RECORDS.rglob("*.md")):
        logical = "/journeys/" + str(path.relative_to(RECORDS))
        kind = "journeys/steps/v1" if "/steps/" in logical else "journeys/journey/v1"
        if kind == "journeys/journey/v1":
            rows.append([logical, kind, "ok", None, "{}"])
        key = logical.lstrip("/").replace("/", "_")
        write(
            HERE / "get" / f"{key}.json",
            {
                "schema": "board/get-report/v2",
                "data": [{"blob": "0" * 40, "text": path.read_text()}],
            },
        )
    # A journey in a nested board, which flightdeck leaves to that board.
    rows.append(["/team/journeys/shelf/lend-a-book.md", "journeys/journey/v1", "ok", None, "{}"])
    rows.sort()
    write(
        HERE / "records.json",
        {
            "schema": "board/query-report/v2",
            "data": rows,
            "truncated": False,
            "summary": {"columns": ["logical", "type", "status", "code", "body"]},
        },
    )


if __name__ == "__main__":
    main()
