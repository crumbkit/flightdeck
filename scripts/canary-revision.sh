#!/bin/sh
# Prints the revision of a producer that the canary workflow tests
# flightdeck against, as two lines for $GITHUB_OUTPUT: `version=`, the tag
# or `main`, and `commit=`, the commit it names.
#
# Usage: scripts/canary-revision.sh <repository URL> <release|main>
#
# `release` is the newest tag of the form vMAJOR.MINOR.PATCH, so a
# pre-release tag is never picked. An annotated tag names its commit through
# its peeled line, `refs/tags/<tag>^{}`.
set -eu

if [ "$#" -ne 2 ]; then
  echo "usage: scripts/canary-revision.sh <repository URL> <release|main>" >&2
  exit 2
fi
url=$1
case "$2" in
  release)
    refs=$(git ls-remote --tags "$url")
    version=$(printf '%s\n' "$refs" |
      awk '$2 ~ /^refs\/tags\/v[0-9]+\.[0-9]+\.[0-9]+$/ { sub("refs/tags/", "", $2); print $2 }' |
      sort -V | tail -n 1)
    commit=$(printf '%s\n' "$refs" |
      awk -v tag="refs/tags/$version" -v peeled="refs/tags/$version^{}" \
        '$2 == tag { named = $1 } $2 == peeled { commit = $1 } END { print (commit != "" ? commit : named) }')
    ;;
  main)
    version=main
    commit=$(git ls-remote "$url" refs/heads/main | awk '{ print $1 }')
    ;;
  *)
    echo "canary-revision: the revision is release or main, not $2" >&2
    exit 2
    ;;
esac
if ! printf '%s\n' "$commit" | grep -Eqx '[0-9a-f]{40}'; then
  echo "canary-revision: found no $2 commit of $url" >&2
  exit 1
fi
echo "version=$version"
echo "commit=$commit"
