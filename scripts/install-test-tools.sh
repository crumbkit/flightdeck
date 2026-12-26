#!/bin/sh
# Installs shelf and reading, crumbkit's example tools, and a pinned Board
# under target/test-tools/bin, where flightdeck's tests find them. The commit is the
# crumbkit v0.6.0 release, the one flightdeck builds on. Its `commands list`
# says which command runs a program (`effects.runs_program`) and which
# argument takes its values after `--` (`after_double_dash`), shelf records
# the program that started it, takes `--exclude-program` on its usage reports
# and marks crumbkit's own commands `built_in`.
# shelf and reading are not published, so the script builds them from that
# commit. It moves forward when flightdeck starts to read a document that a
# later crumbkit prints, and tests/fixtures/crumbkit/ moves with it.
# Board is pinned for the plugin test in tests/schemas.rs, which enables the
# flightdeck plugin in it, and for tests/board_contract.rs, which reads and
# answers a scratch board with it. When the pin moves, check
# scripts/install-gitleaks.sh against that commit's bin/install-gitleaks.
# Board builds for macOS and Linux, so Windows skips it, and both tests run
# on Unix alone.
# BOARD_REV, when set, names another Board commit to build in place of the
# pin. The canary workflow sets it to Board's newest release and its main
# branch.
set -eu

# The commit that the tag v0.6.0 names.
CRUMBKIT_REV=de1bc6b8aa94fddf3aca6a30783f1ff002e5cfdc
# The commit of crumbkit/board that both tests run: the one that the tag
# v0.4.2 names, Board's latest release, so the buttons that write are
# tested against the Board that people install.
BOARD_REV=${BOARD_REV:-2bab7243b92162c1db78d75a53c11fb3ec846924}

cd "$(dirname "$0")/.."
cargo install --locked \
  --git https://github.com/crumbkit/crumbkit \
  --rev "$CRUMBKIT_REV" \
  --root target/test-tools \
  shelf reading
case "$(uname -s)" in
  MINGW* | MSYS* | CYGWIN*) ;;
  *)
    # Board's commit holds a copy of the starlark crate whose warnings cargo
    # shows as Board's own. CI denies warnings, so this build alone allows
    # them.
    CARGO_BUILD_WARNINGS=warn cargo install --locked \
      --git https://github.com/crumbkit/board \
      --rev "$BOARD_REV" \
      --root target/test-tools \
      board-cli
    ;;
esac
