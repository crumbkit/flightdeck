# Contributing to flightdeck

This doc says how to run flightdeck's tests and how to rewrite the files
that tests and tools generate.

## Test tools

- Run `scripts/install-test-tools.sh` once before the tests. It installs
  shelf and reading under `target/test-tools/bin`, and tests that need them
  fail without them.
- A plain `cargo nextest run` leaves out the test binaries that need shelf
  and reading, because `default-filter` in `.config/nextest.toml` names
  them for the shared lane. Run `cargo nextest run --ignore-default-filter`
  to run every test.
- Move the crumbkit commit in `scripts/install-test-tools.sh` and the schema
  copies in `tests/fixtures/crumbkit/` together, and say so in the pull
  request.

## Golden files

- `SNAPSHOTS=overwrite cargo test` rewrites the golden files under
  `tests/golden/` and `docs/commands.md`. Review the diff before you commit.
- `plugin/` holds the `flightdeck` Board plugin's manifest and the
  generated schema of `flightdeck/workflow-graph/v1`, which the binary
  embeds. `SNAPSHOTS=overwrite cargo test` rewrites the schema from the
  structs in `src/workflow_graph.rs`.

## Released shapes

- `tests/released/` holds a frozen copy of the JSON Schema of each released
  document and of the plugin's type. crumbkit-test's released shape check,
  which `tests/conventions.rs` runs, fails when a document that flightdeck
  prints breaks its copy. `tests/released.rs` fails when the plugin's type
  differs from its copy in any way, and when a copy's id is one that
  flightdeck no longer prints. Remove the copy when its document is removed.
- A released document may gain an optional field, and its descriptions may
  change. Any other change to its shape needs a new version id, such as
  `flightdeck/projects-list/v2`. `flightdeck/workflow-graph/v1` may not
  change at all, descriptions included, because a board refuses a type that
  differs from the one it holds.
- The owner may agree to correct a released shape under its id. Add a dated
  entry with the reason to `tests/released-breaks.json`, and list each edit
  to the frozen copy as a JSON Patch operation. The check then admits those
  edits and no other, and the failure prints the entry to add. Leave the
  frozen copy as it is.
- List a new id under `unreleased` in `tests/released-breaks.json` until it
  is released.
- Before the pull request that moves the version in `Cargo.toml` merges,
  run `RELEASED_SHAPES=freeze cargo test --test conventions released` on its
  branch and commit what it changes under `tests/`. It writes the copy of
  each released or unreleased document and empties `breaks` and
  `unreleased`, and it writes nothing while the check fails.

## Recorded replies

- `tests/released/http/` holds one recorded request and reply for each
  route of the page's server whose reply has no published JSON Schema.
  `tests/replies.rs` sends each request to the built server and fails when
  a recorded field is missing or has another JSON type. A new field passes.
  It also fails when a route documented in `src/server/route.rs` has
  neither a published schema nor a recording.
- A recorded reply cannot show the type of a field it holds as `null`, so
  the recording's `nullable` names it, such as
  `"/body/pages/*/exit": "number"`, where `*` stands for any array index.
  The field then admits `null` or that type, and a recorded `null` with no
  entry fails.
- A new route needs a recording: add a file with its `route`, its `tool`
  (`shelf`, or `unruly` for a run that must still be running) and its
  `request`, with `"reply": null`, and record it.
- The owner may agree to break a recorded reply. Add to the recording's
  `breaks` an entry with the `date` (YYYY-MM-DD), the `reason` and the JSON
  Pointer of the field, such as `/body/board`. The entry admits the breaks
  of that field and of the fields inside it.
- Before the pull request that moves the version in `Cargo.toml` merges,
  also run
  `RELEASED_REPLIES=record cargo nextest run --ignore-default-filter --test replies`
  on its branch and commit what it changes. It writes each reply with
  placeholders in place of the token, the launch code and the other values
  of one run, empties `breaks`, and writes nothing while a reply breaks its
  recording.

## The Board that flightdeck reads

- `scripts/install-test-tools.sh` builds the Board commit that it pins.
  `tests/board_contract.rs` runs it on a scratch board with its own home,
  reads that board with `flightdeck projects list` and `show`, answers a
  question, and compares the fake board's documents with what the pinned
  Board prints. CI's `app` and `macos` jobs and the release's `tests` job
  run it. The shared lane leaves it out, because it builds no Board.
- To run it against another Board, name the program in `BOARD_BIN`:
  `BOARD_BIN=/path/to/board cargo nextest run --ignore-default-filter --test board_contract`.
- `KNOWN_GAPS` in that test names each field the fake board prints that
  Board does not. The test fails when Board starts to print one.

## The mxv that flightdeck reads

- `tests/fixtures/mxv/` holds a fake mxv and the documents it prints. Each
  document matches a copy of mxv's own schema in
  `tests/fixtures/mxv/schemas/`, which `tests/workspaces.rs` checks.
- The copies come from the golden schemas of a crumbkit/multiverse commit,
  which `tests/fixtures/mxv/schemas/multiverse-commit` names. After an mxv
  release, run `scripts/copy-mxv-schemas.sh <multiverse checkout> <commit>`
  to copy that commit's schemas, then fix each fixture that the test names.

## The canary

- `.github/workflows/canary.yml` runs once a week and by hand. It runs
  `tests/board_contract.rs` against Board, and `tests/workspaces.rs`
  against mxv's schemas, each at the producer's newest release tag and at
  its main branch. `scripts/canary-revision.sh` finds the commit of each.
  The Board jobs build Board through `BOARD_REV` in
  `scripts/install-test-tools.sh`, and the mxv jobs copy the schemas with
  `scripts/copy-mxv-schemas.sh` and commit nothing.
- No ruleset requires the canary's checks, and the compliance report does
  not read them. On main, a failed run opens or comments on the issue
  "Canary: flightdeck against the newest Board" or "... mxv". It says
  which revision failed and why: no commit was found, the test tools or
  Board did not build, the schemas could not be copied, gitleaks or
  flightdeck did not install or build, the job left no result, or the
  tests failed. A test failure includes the failing fields.
- A pull request that changes the workflow or one of its scripts runs it
  too, without the issue.

## The page in ui/

- kubb writes the zod schemas in `ui/src/api/generated/` from the JSON
  Schemas in `tests/golden/schemas/`. When a golden schema that
  `ui/kubb.config.ts` names changes, run `pnpm run schemas` in `ui/` and
  commit what it writes. CI runs `pnpm run schemas --check`, which fails for
  an edited, missing or extra file. kubb warns that it reads an unsigned
  integer's format as a plain integer, which is harmless.
- Before you push a change to `ui/`, run `pnpm run lint`, `typecheck`,
  `knip`, `test`, `build`, `size` and `acceptance` in `ui/`, and commit the
  rebuilt `ui/dist`.
- The Workflows page's layout lives in `ui/src/lib/workflowLayout.ts`, a
  port of the signed mockup's script. A new built file under `ui/dist`
  needs its entry in `src/server/assets.rs`.

## Acceptance tests and fixtures

- `pnpm run acceptance` starts `target/debug/flightdeck` with the shelf
  under `target/test-tools/bin`, so build flightdeck and install the test
  tools first. It reads workflow graphs from the fake board in
  `tests/fixtures/board/fake`, and `tests/fixtures/board/fake/make.py`
  rewrites the fake board's documents from the graphs beside it.
  `projects.py` beside it rewrites the projects documents.
- `ui/tests/fixtures/projects-*.json` are copies of `list.json`,
  `show-board.json` and `show-flightdeck.json` in `tests/golden/projects/`.
- `ui/tests/fixtures/shelf-model.json` is the server's `/api/model` reply
  for shelf, and an acceptance test fails when they differ. Rewrite it with
  `FIXTURES=overwrite pnpm run acceptance`, then `pnpm run fix`.
- A journey picks its tool with `test.use({ tool })`: shelf by default,
  reading, or "slow reading", whose `entries stream` prints each line only
  when the test calls `served.release()`, so a test can see rows arrive
  and cancel a run while it is still going.
- Every journey runs against the real server. A test of a tool without
  goal headings, such as one built on crumbkit 0.1.0, reads a model that
  has one heading named after the tool, as `shelfWithoutGoals` in
  `ui/tests/fixtures/shelf.ts` does.
