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
- get/<key>.json: `board get --json` of each record.

It also writes ui/tests/fixtures/journeys.json, the reply of `GET
/api/journeys` from a flightdeck that holds shelf, which the route test
compares with what the server sends.

Run it after you change a record, then format the page's copy:
python3 tests/fixtures/board/fake/journeys.py && (cd ui && pnpm run fix)
"""

import json
from pathlib import Path

HERE = Path(__file__).parent / "journeys"
RECORDS = HERE / "records"


def run(app: str, stamp: str) -> str:
    return f"/suites/journeys-{app}/runs/{stamp}"


def last(app, stamp, outcome, finished, note, case):
    return {
        "run": run(app, stamp),
        "outcome": outcome,
        "finished": finished,
        "note": note,
        "evidence": f"/suites/journeys-{app}/evidence/{stamp}/{case}/steps.json",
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


def main() -> None:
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
