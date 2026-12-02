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
# Board is pinned for the contract test in tests/compliance.rs, which
# compares the copy of Board's rules/report/v3 schema in tests/fixtures/board/
# with the one this Board installs, and for the plugin test in
# tests/schemas.rs, which enables the flightdeck plugin in it. The commit is
# one on Board's main that prints rules/report/v3 (crumbkit/board#468), until
# the tag v0.1.10 names the first release that prints it. Flightdeck also
# reads the rules/report/v2 that Board 0.1.9 and earlier print, until the
# owner's board runs Board 0.1.10, so its release does not wait for the tag;
# the v2 fixtures under tests/fixtures/compliance/reports-v2 and the v2
# schema copy stay as Board 0.1.7 printed them. When the pin moves to the
# tag, refresh tests/fixtures/board/rules-report-v3.schema.json from it,
# rewrite the fixtures with tests/fixtures/board/make-reports.sh, delete or
# refresh rules-report-v3-lacking.schema.json and its tests, and check
# scripts/install-gitleaks.sh against the tag's bin/install-gitleaks. Board builds for macOS and Linux, so Windows
# skips it, and the contract test runs on Unix alone.
set -eu

# The commit that the tag v0.6.0 names.
CRUMBKIT_REV=de1bc6b8aa94fddf3aca6a30783f1ff002e5cfdc
# A commit on crumbkit/board's main that prints rules/report/v3.
BOARD_REV=d6464fd67d593b2d0efb38b675e849fb9483a6b6

cd "$(dirname "$0")/.."
cargo install --locked \
  --git https://github.com/crumbkit/crumbkit \
  --rev "$CRUMBKIT_REV" \
  --root target/test-tools \
  shelf reading
case "$(uname -s)" in
  MINGW* | MSYS* | CYGWIN*) ;;
  *)
    cargo install --locked \
      --git https://github.com/crumbkit/board \
      --rev "$BOARD_REV" \
      --root target/test-tools \
      board-cli
    ;;
esac
