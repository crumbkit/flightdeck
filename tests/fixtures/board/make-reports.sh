#!/bin/sh
# Writes the rules/report/v3 documents under tests/fixtures/compliance/reports
# from a real `board rules report`, and the copy of the report's v3 schema at
# tests/fixtures/board/rules-report-v3.schema.json, so the compliance build's
# tests read what Board prints. The rules/report/v2 documents under
# tests/fixtures/compliance/reports-v2 and the copy of the v2 schema at
# tests/fixtures/board/rules-report-v2.schema.json came from Board 0.1.7,
# and stay as they are until the v2 reader is removed. Run it with the Board
# that scripts/install-test-tools.sh pins:
#
#   tests/fixtures/board/make-reports.sh target/test-tools/bin/board
#
# It builds a throwaway controls board in a temporary directory. The board's
# origin is owner/controls, and it imposes these rules on every mounted
# repository:
#
# - /rules/rust/file-size, a budget of 60 bytes per Rust file;
# - /rules/toolchains/rust, a version rule of at least 1.99;
# - /rules/rust/server, a written rule in both the rust and server groups;
# - /rules/payments/v1-signer, a zero rule on /suites/signer-callers;
# - /rules/go/vet, a Go rule that reaches no file;
# - /rules/writing/plain, a judged rule whose rubric is missing, which Board
#   reports as unreadable;
# - /rules/privacy/customer-names, a pattern rule, and
#   /rules/writing/plain-pr, a judged rule, which reach no file and which the
#   boundary /boundaries/pull-requests checks in every pull request to
#   owner/*, so their only target is `body`;
# - /rules/rust/docs, a written rule that the /suites/review audit judges;
# - /rules/payments/v1-signer-owed, an obligation on owner/app that pull
#   request #1460 left owed;
# - /rules/rust/no-serve-all, a pattern rule on Rust files that quotes
#   `pattern`, and /rules/privacy/owner-name, one that quotes `match-only`;
# - /rules/docs/reference, an exists rule on docs/commands.md, which names
#   each repository, because an exists rule reaches only a repository its
#   paths name;
# - /rules/docs/tree, a tree rule on each repository's docs, whose levels
#   allow 50, 20, 20 and 20 words, with `links` true.
#
# It mounts three repositories, each of two commits:
#
# - owner/app meets every measured rule, holds its own copy of
#   /rules/rust/server with another requirement and one extra rule, and its
#   compliance suite passed at its first commit;
# - owner/api has a Rust file over the budget that both pattern rules match,
#   pins Rust 1.90, has no docs/commands.md, has a level 2 doc over its
#   budget, a level 5 doc and no links from DOCS.md, and its compliance suite
#   failed a case;
# - owner/ci has no docs/commands.md and a doc no link reaches, and is
#   reported as GitHub Actions run 7 would report it.
#
# Board writes each report's `generated` time when the script runs, so the
# tests pass the build a `--built-at` relative to it. The suites' runs are
# timed back from when the script runs, so each run is as old at the report
# whenever the script runs: the signer-callers run 4 days 9 hours, owner/app's
# 3 days 9 hours, and owner/api's 1 day 9 hours. Their paths name their times.
set -eu

BOARD=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
HERE=$(cd "$(dirname "$0")" && pwd)
OUT="$HERE/../compliance/reports"
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

export HOME="$WORK/home"
export XDG_CONFIG_HOME="$WORK/xdg/config" XDG_DATA_HOME="$WORK/xdg/data"
export XDG_STATE_HOME="$WORK/xdg/state" XDG_CACHE_HOME="$WORK/xdg/cache"
export GIT_AUTHOR_NAME=fixture GIT_AUTHOR_EMAIL=fixture@example.invalid
export GIT_COMMITTER_NAME=fixture GIT_COMMITTER_EMAIL=fixture@example.invalid
export GIT_AUTHOR_DATE=2026-11-20T09:00:00Z GIT_COMMITTER_DATE=2026-11-20T09:00:00Z
mkdir -p "$HOME"

# repository NAME FILE=TEXT...: a repository of two commits, the first with
# the files given and the second adding NOTES.md. Prints nothing.
repository() {
  dir="$WORK/repos/$1"
  shift
  git init -q -b main "$dir"
  if [ "${WITH_TYPES:-}" = yes ]; then
    mkdir -p "$dir/.board/types/rules"
    cp -R "$TYPES" "$dir/.board/types/rules/rule"
  fi
  for pair in "$@"; do
    file=${pair%%=*}
    mkdir -p "$dir/$(dirname "$file")"
    printf '%s\n' "${pair#*=}" > "$dir/$file"
  done
  git -C "$dir" add -A
  git -C "$dir" commit -q -m first
  printf 'notes\n' > "$dir/NOTES.md"
  git -C "$dir" add -A
  git -C "$dir" commit -q -m second
}

NOW=$(date -u +%s)
# ago SECONDS FORMAT: the time SECONDS before the script started, in UTC, as
# date's FORMAT. GNU date takes -d @EPOCH, and BSD date takes -r EPOCH.
ago() {
  at=$((NOW - $1))
  date -u -d "@$at" "+$2" 2>/dev/null || date -u -r "$at" "+$2"
}
# run_times NAME SECONDS LENGTH: sets NAME_id, NAME_started and NAME_finished
# for a run that finished SECONDS ago and took LENGTH seconds.
run_times() {
  eval "$1_id=$(ago $(($2 + $3)) %Y%m%dT%H%MZ)"
  eval "$1_started=$(ago $(($2 + $3)) %Y-%m-%dT%H:%M:%SZ)"
  eval "$1_finished=$(ago "$2" %Y-%m-%dT%H:%M:%SZ)"
}
DAY=86400 HOUR=3600
run_times signer $((4 * DAY + 9 * HOUR)) 300
run_times app $((3 * DAY + 9 * HOUR)) 1800
run_times api $((1 * DAY + 9 * HOUR)) 1800

# first NAME: the first commit of repository NAME.
first() { git -C "$WORK/repos/$1" rev-list --max-parents=0 HEAD; }
# head NAME: the last commit of repository NAME.
head_of() { git -C "$WORK/repos/$1" rev-parse HEAD; }

CONTROLS="$WORK/controls"
mkdir -p "$CONTROLS/.board"
git init -q -b main "$CONTROLS"
git -C "$CONTROLS" remote add origin https://github.com/owner/controls.git
printf '%s\n' '{"$type": "board/config/v1", "commit_on_put": false}' > "$CONTROLS/.board/board.json"
cd "$CONTROLS"
"$BOARD" plugin enable rules > /dev/null
"$BOARD" plugin enable runs > /dev/null
"$BOARD" plugin enable boundary > /dev/null
"$BOARD" plugin enable github > /dev/null

# The repository's own rules need the rule schema in its own board.
TYPES="$CONTROLS/.board/types/rules/rule"

own_rule='{"$type": "rules/rule/v1", "requirement": "Name server handlers after their route.", "purpose": "A reader finds the handler of a route.", "paths": ["src/*"]}'
extra_rule='{"$type": "rules/rule/v1", "requirement": "Keep the app'"'"'s handlers in src.", "purpose": "Only this repository wants it.", "paths": ["src/*"]}'
mkdir -p "$WORK/repos"
WITH_TYPES=yes repository app \
  'src/main.rs=fn main() {}' \
  'rust-toolchain.toml=channel = "1.100.0"' \
  'DOCS.md=See [the commands](docs/commands.md).' \
  'docs/commands.md=board rules report' \
  '.board/board.json={"$type": "board/config/v1", "plugins": ["rules"]}' \
  "rules/rust/server.json=$own_rule" \
  "rules/app/handlers.json=$extra_rule"
repository api \
  'src/main.rs=fn main() { let handlers = serve_every_route(); route(handlers); }' \
  'rust-toolchain.toml=channel = "1.90.0"' \
  'DOCS.md=The api docs.' \
  'docs/big.md=one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty twenty-one twenty-two' \
  'docs/a/b/c/deep.md=deep'
repository ci \
  'src/main.rs=fn main() {}' \
  'rust-toolchain.toml=channel = "1.100.0"' \
  'DOCS.md=The ci docs.' \
  'docs/orphan.md=Nobody links here.'

# write PATH TEXT: writes TEXT to PATH in the controls board.
write() {
  mkdir -p "$(dirname "$CONTROLS/$1")"
  printf '%s\n' "$2" > "$CONTROLS/$1"
}

write rules/rust/file-size.json '{"$type": "rules/rule/v1", "requirement": "Keep each Rust file under 60 bytes.", "purpose": "A reader takes in a small file whole.", "paths": ["repos/*/src/*.rs"], "checker": {"check": "budget", "unit": "bytes", "per": "file", "max": 60}}'
write rules/toolchains/rust.json '{"$type": "rules/rule/v1", "requirement": "Pin Rust 1.99 or later.", "purpose": "Every repository builds on one toolchain.", "paths": ["repos/*/rust-toolchain.toml"], "checker": {"check": "version", "at_least": "1.99", "capture": "channel = \"([0-9.]+)\""}}'
write rules/rust/server.json '{"$type": "rules/rule/v1", "requirement": "Name each server handler after its route.", "purpose": "A reader finds the handler of a route.", "paths": ["repos/*/src/*"]}'
write rules/payments/v1-signer.json '{"$type": "rules/rule/v1", "requirement": "No service still calls the v1 webhook signer.", "purpose": "The v1 signer can be removed.", "paths": ["repos/*/src/*"], "checker": {"check": "zero", "suite": "/suites/signer-callers", "measures": ["remaining"], "within_days": 7}}'
write rules/go/vet.json '{"$type": "rules/rule/v1", "requirement": "Vet every Go package.", "purpose": "Vet finds mistakes the compiler allows.", "paths": ["repos/*/*.go"]}'
write rules/writing/plain.json '{"$type": "rules/rule/v1", "requirement": "Write the README plainly.", "purpose": "Readers skim it.", "paths": ["repos/*/src/*"], "checker": {"check": "judged", "rubric": "/rubrics/missing.md"}}'
write rules/privacy/customer-names.json '{"$type": "rules/rule/v1", "requirement": "No pull request body names a customer.", "purpose": "Pull requests are read outside the company.", "checker": {"check": "pattern", "file": "/patterns/customers.txt", "quote": "match-only"}}'
write patterns/customers.txt 'Acme Corp'
write rules/writing/plain-pr.json '{"$type": "rules/rule/v1", "requirement": "Write each pull request body plainly.", "purpose": "Reviewers skim it.", "checker": {"check": "judged", "rubric": "/rubrics/plain.md"}}'
write rubrics/plain.md '# Plain writing'
write boundaries/pull-requests.json '{"$type": "boundary/boundary/v1", "to": "github:owner/*", "actions": ["github.*"], "checks": [{"rule": "/rules/privacy/customer-names", "parts": ["pr.*"]}, {"rule": "/rules/writing/plain-pr", "parts": ["pr.*"]}]}'
write rules/rust/docs.json '{"$type": "rules/rule/v1", "requirement": "Document each public item.", "purpose": "A reader learns an item from its page.", "paths": ["repos/*/src/*"], "judged_by": "/suites/review"}'
write suites/review.json '{"$type": "runs/suite/v1", "method": "Review each change against the written rules."}'
write rules/payments/v1-signer-owed.json '{"$type": "rules/rule/v1", "requirement": "Remove the v1 webhook signer once every caller has moved.", "purpose": "The v1 signer can be removed.", "paths": ["repos/app/src/*"], "kind": "obligation", "show": "start", "owed_by": "/gh/owner/app/pulls/1460"}'
write repositories/owner/app.json '{"$type": "board/repo/v2", "remote": "owner/app"}'
write gh/owner/app/pulls/1460.json '{"$type": "github/pull/v2", "repository": "/repositories/owner/app", "number": 1460, "title": "Move the app to the v2 signer."}'
write rules/rust/no-serve-all.json '{"$type": "rules/rule/v1", "requirement": "No handler serves every route.", "purpose": "Each route has its own handler.", "paths": ["repos/*/src/*.rs"], "checker": {"check": "pattern", "file": "/patterns/serve-all.txt", "quote": "pattern"}}'
write patterns/serve-all.txt 'serve_every_route'
write rules/privacy/owner-name.json '{"$type": "rules/rule/v1", "requirement": "No Rust file names the owner.", "purpose": "The code is read outside the company.", "paths": ["repos/*/src/*.rs"], "checker": {"check": "pattern", "file": "/patterns/owner.txt", "quote": "match-only"}}'
write patterns/owner.txt 'handlers'
write rules/docs/reference.json '{"$type": "rules/rule/v2", "requirement": "Each repository has a command reference.", "purpose": "A reader finds every command in one place.", "paths": ["repos/app/docs/commands.md", "repos/api/docs/commands.md", "repos/ci/docs/commands.md"], "checker": {"check": "exists"}}'
write rules/docs/tree.json '{"$type": "rules/rule/v2", "requirement": "The docs are a tree within their level budgets.", "purpose": "A reader finds each doc from DOCS.md.", "paths": ["repos/*/DOCS.md", "repos/*/docs/*"], "checker": {"check": "tree", "unit": "words", "levels": [50, 20, 20, 20], "links": true}}'
write rules/groups/rust.json '{"$type": "rules/group/v1", "title": "Rust", "purpose": "The Rust rules.", "members": ["/rules/rust/*", "/rules/toolchains/rust"]}'
write rules/groups/server.json '{"$type": "rules/group/v1", "title": "Server", "purpose": "The rules of every server.", "members": ["/rules/rust/server", "/rules/payments/*"]}'

write suites/signer-callers.json '{"$type": "runs/suite/v1", "subjects": ["owner/app", "owner/api", "owner/ci"], "method": "Count the callers of the v1 signer."}'
write "suites/signer-callers/runs/$signer_id.json" "{\"\$type\": \"runs/run/v1\", \"suite\": \"/suites/signer-callers\", \"started\": \"$signer_started\", \"finished\": \"$signer_finished\", \"scope\": \"full\", \"dirty\": false, \"measures\": {\"remaining\": 2}, \"results\": []}"
write suites/app-rust-standard.json '{"$type": "runs/suite/v1", "subjects": ["owner/app"], "kind": "compliance", "method": "Audit the repository against the Rust standard.", "cases": [{"id": "RUST-1"}, {"id": "RUST-2"}]}'
write "suites/app-rust-standard/runs/$app_id.json" "{\"\$type\": \"runs/run/v1\", \"suite\": \"/suites/app-rust-standard\", \"started\": \"$app_started\", \"finished\": \"$app_finished\", \"scope\": \"full\", \"dirty\": false, \"versions\": {\"commit\": \"$(first app)\"}, \"results\": [{\"case\": \"RUST-1\", \"outcome\": \"pass\"}, {\"case\": \"RUST-2\", \"outcome\": \"pass\"}]}"
write suites/api-rust-standard.json '{"$type": "runs/suite/v1", "subjects": ["owner/api"], "kind": "compliance", "method": "Audit the repository against the Rust standard."}'
write "suites/api-rust-standard/runs/$api_id.json" "{\"\$type\": \"runs/run/v1\", \"suite\": \"/suites/api-rust-standard\", \"started\": \"$api_started\", \"finished\": \"$api_finished\", \"scope\": \"full\", \"dirty\": false, \"versions\": {\"commit\": \"$(first api)\"}, \"results\": [{\"case\": \"RUST-1\", \"outcome\": \"pass\"}, {\"case\": \"RUST-7\", \"outcome\": \"fail\", \"note\": \"src/main.rs holds two handlers.\"}]}"

for name in app api ci; do
  write "repos/$name.json" "{\"\$type\": \"board/mount/v1\", \"repo\": \"$WORK/repos/$name\", \"follow\": \"main\", \"commit\": \"$(head_of $name)\"}"
done
git -C "$CONTROLS" add -A
git -C "$CONTROLS" commit -q -m controls

mkdir -p "$OUT/owner"
"$BOARD" rules report --path /repos/app --repository owner/app > "$OUT/owner/app.json"
"$BOARD" rules report --path /repos/api --repository owner/api > "$OUT/owner/api.json"
GITHUB_REPOSITORY=owner/ci GITHUB_RUN_ID=9001 GITHUB_RUN_NUMBER=7 GITHUB_SHA=$(head_of ci) \
  "$BOARD" rules report --path /repos/ci --repository owner/ci > "$OUT/owner/ci.json"
# The schemas that `board plugin enable rules` wrote into the controls
# board. This Board's `board schemas show` serves only its own command
# documents, so tests/compliance.rs reads the schemas the same way.
cp "$CONTROLS/.board/types/rules/report/v3.schema.json" "$HERE/rules-report-v3.schema.json"
