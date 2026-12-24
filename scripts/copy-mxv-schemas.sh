#!/bin/sh
# Copies the JSON Schemas of the three mxv documents that flightdeck reads
# into tests/fixtures/mxv/schemas/, from a commit of a crumbkit/multiverse
# checkout, and records that commit beside them. tests/workspaces.rs checks
# every fixture of the fake mxv against these copies.
#
# Usage: scripts/copy-mxv-schemas.sh <multiverse checkout> <commit>
#
# flightdeck runs mxv with `--json --full`, so the list and the status are
# copied from mxv's full/ schemas. `mxv proxy status` has no full form.
set -eu

if [ "$#" -ne 2 ]; then
  echo "usage: scripts/copy-mxv-schemas.sh <multiverse checkout> <commit>" >&2
  exit 2
fi
checkout=$1
commit=$(git -C "$checkout" rev-parse --verify "$2^{commit}")
golden=crates/mxv/tests/golden/schemas
target="$(dirname "$0")/../tests/fixtures/mxv/schemas"

git -C "$checkout" show "$commit:$golden/full/mxv-list-v1.json" >"$target/mxv-list-v1.json"
git -C "$checkout" show "$commit:$golden/full/mxv-status-v1.json" >"$target/mxv-status-v1.json"
git -C "$checkout" show "$commit:$golden/mxv-proxy-status-v1.json" >"$target/mxv-proxy-status-v1.json"
echo "$commit" >"$target/multiverse-commit"
