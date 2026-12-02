#!/usr/bin/env python3
"""Copies a fake board document from standard input to standard output with
every UTC time moved by the same amount, so that the fake board's "now",
2026-11-23T01:30:00Z, the moment the project artboards were drawn at,
becomes the current time. The fake board runs it when FAKE_BOARD_NOW is
set, so a page served against the fake shows the artboards' relative
times, such as "12 min ago".
"""

import re
import sys
from datetime import datetime, timedelta, timezone

ANCHOR = datetime(2026, 11, 23, 1, 30, tzinfo=timezone.utc)
TIME = re.compile(r'"(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ)"')


def main():
    shift = datetime.now(timezone.utc).replace(microsecond=0) - ANCHOR

    def moved(match):
        at = datetime.strptime(match.group(1), "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=timezone.utc)
        return '"' + (at + shift).strftime("%Y-%m-%dT%H:%M:%SZ") + '"'

    sys.stdout.write(TIME.sub(moved, sys.stdin.read()))


main()
