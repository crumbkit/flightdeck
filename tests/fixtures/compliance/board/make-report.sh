#!/bin/sh
# Writes tests/fixtures/compliance/board/home.json, the rules/report/v2 that a
# real `board rules report --path /` prints for a board that is its own
# repository, which the fake board beside this script replays. Run it with a
# Board that prints rules/report/v2:
#
#   tests/fixtures/compliance/board/make-report.sh "$(command -v board)"
#
# It builds a throwaway board in a temporary directory, with HOME and the XDG
# folders pointed into it. The board's origin is owner/home, and its own
# rules reach its records:
#
# - /rules/handoff/lead-handoff-budget, a budget of 200 bytes on
#   projects/lead/handoff.md, which the handoff is over;
# - /rules/standards/readme, a budget of 650 words on README.md, which the
#   README is within.
set -eu

BOARD=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
HERE=$(cd "$(dirname "$0")" && pwd)
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

export HOME="$WORK/home"
export XDG_CONFIG_HOME="$WORK/xdg/config" XDG_DATA_HOME="$WORK/xdg/data"
export XDG_STATE_HOME="$WORK/xdg/state" XDG_CACHE_HOME="$WORK/xdg/cache"
export GIT_AUTHOR_NAME=fixture GIT_AUTHOR_EMAIL=fixture@example.invalid
export GIT_COMMITTER_NAME=fixture GIT_COMMITTER_EMAIL=fixture@example.invalid
export GIT_AUTHOR_DATE=2026-11-20T09:00:00Z GIT_COMMITTER_DATE=2026-11-20T09:00:00Z
mkdir -p "$HOME"

BOARD_DIR="$WORK/home-board"
mkdir -p "$BOARD_DIR/.board"
git init -q -b main "$BOARD_DIR"
git -C "$BOARD_DIR" remote add origin https://github.com/owner/home.git
printf '%s\n' '{"$type": "board/config/v1", "commit_on_put": false}' > "$BOARD_DIR/.board/board.json"
cd "$BOARD_DIR"
"$BOARD" plugin enable rules > /dev/null

# write PATH TEXT: writes TEXT to PATH in the board.
write() {
  mkdir -p "$(dirname "$BOARD_DIR/$1")"
  printf '%s\n' "$2" > "$BOARD_DIR/$1"
}

write rules/handoff/lead-handoff-budget.json '{"$type": "rules/rule/v1", "requirement": "A handoff record holds at most 200 bytes.", "purpose": "A fresh lead takes over from one short record.", "paths": ["projects/lead/handoff.md"], "checker": {"check": "budget", "unit": "bytes", "per": "file", "max": 200}}'
write rules/standards/readme.json '{"$type": "rules/rule/v1", "requirement": "A README.md has at most 650 words.", "purpose": "A reader takes in the README whole.", "paths": ["README.md"], "checker": {"check": "budget", "unit": "words", "per": "file", "max": 650}}'
write README.md '# Home board'
write projects/lead/handoff.md "$(printf 'The lead hands off the current state of every lane, %.0s' 1 2 3 4 5 6)"
git add -A
git commit -q -m home

"$BOARD" rules report --path / > "$HERE/home.json"
