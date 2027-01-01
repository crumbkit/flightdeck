#!/bin/sh
# Installs shelf and reading, crumbkit's example tools, under
# target/test-tools/bin where flightdeck's tests find them.
set -eu

# The commit that the tag v0.12.0 names.
CRUMBKIT_REV=2dd582e7a22796b4af21ba4f88a6192e0348d0bf

cd "$(dirname "$0")/.."
cargo install --locked \
  --git https://github.com/crumbkit/crumbkit \
  --rev "$CRUMBKIT_REV" \
  --root target/test-tools \
  shelf reading
