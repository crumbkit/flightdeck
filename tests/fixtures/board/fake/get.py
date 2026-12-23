#!/usr/bin/env python3
"""Answers the fake board's `board get <path>... --json` as Board 0.3 does.

Each path's file is the first entry of journeys/get/<key>.json, where the
key is the path without its leading `/` and with each `/` as `_`. The
report names each file's logical path in `location.display`, as Board
does, and lists each path that holds nothing among its failures, with exit
code 1.
"""

import json
import sys
from pathlib import Path

HERE = Path(__file__).parent / "journeys" / "get"


def main() -> int:
    paths = []
    for word in sys.argv[1:]:
        if word.startswith("--"):
            break
        paths.append(word)
    data = []
    failures = []
    for index, path in enumerate(paths):
        key = path.lstrip("/").replace("/", "_")
        found = HERE / f"{key}.json"
        if found.is_file():
            got = json.loads(found.read_text())["data"][0]
            got["location"] = {"display": path}
            data.append(got)
        else:
            failures.append(
                {
                    "key": path,
                    "index": index,
                    "code": "board::path::not_found",
                    "message": f"nothing is at {path}",
                    "recovery": {"kind": "hint", "text": "run `board ls /` for all"},
                }
            )
    print(json.dumps({"schema": "board/get-report/v2", "data": data, "failures": failures}))
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
