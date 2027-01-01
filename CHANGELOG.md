# Changelog

This file records the notable changes to the published `crumbkit-flightdeck`
crate. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate
follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- **Breaking:** flightdeck is simplified to pure generic `flightdeck open <TOOL>` for any crumbkit tool. Removed the hardcoded `workspaces`, `workflows` (and embedded Board `plugin`), `projects`, and `journeys` portals, the `--help` byte-weight profiler (`Weight` and `Both` tabs / `GET /api/weight`), `flightdeck`'s own `starmap` / `crumbkit-starmap` / `starmap.toml` dependencies, and `self *` / `completion install` / `completion check` subcommands.
- flightdeck migrates to `crumbkit 0.12.0` and reads each target tool's `~/.local/state/<tool>/usage.jsonl` directly for the Usage view (`Figures`, `Steps`, `Sessions`, `Flags`) instead of spawning `self figures list`, `self usage`, and `self runs list`.
- UI removes `kubb` codegen (76 generated files), `size-limit`, and `@crumbkit/ui` / `@crumbkit/web` git-tag dependencies (inlining the small storage, clipboard, and jitless zod helpers locally).
- Release profile enables `lto = "thin"` and `strip = "symbols"`.

## [0.13.0] - 2026-12-27

### Changed

- `workspaces list`, `workflows list` and `projects list` print at most 18
  rows of text, workspaces and graphs with a problem first, and a line on
  standard error that counts every row and names `--all`. A pipe such as
  `flightdeck projects list | grep x` needs `--all` to see every row. Each
  list takes `--limit` and `--all`, and `--json` keeps up to 1,000 rows.
- flightdeck builds on crumbkit 0.9.5. The text of `commands list`,
  `schemas list`, `self figures list`, `self runs list` and `self usage`
  prints at most 20 rows, `schemas list` prints one id per line,
  `commands list` prints one row per group, and `self usage` takes
  `--limit` and `--all`.
- flightdeck reads a tool's whole `self usage` report with `--all` when the
  tool takes it.
- The library reads the clock through crumbkit-clock: the `clock` module is
  gone, the runner and the server take a `crumbkit_clock::Clock`, and
  `Moment` moves to the `moment` module, where `Moment::read` takes a clock
  and `instant` is gone.
- Each list's `listing` in the library takes the page and whether it prints
  JSON.
- The page builds with `@crumbkit/ui` 0.3.0 and takes its zod setup,
  clipboard and storage from `@crumbkit/web` 0.1.1. The pages look the same.

## [0.12.1] - 2026-12-25

### Changed

- The page checks the projects, workflows and workspaces documents against
  the JSON Schemas that flightdeck publishes. The pages look the same.

### Fixed

- Remove from project removes a task from a project with the released Board.
- Claim it claims a task for the person in `USER` (or `USERNAME` on Windows)
  with the released Board.
- The contract tests press Remove from project and Claim it against Board
  0.4.2, its latest release.
- The Workspaces page shows units as mxv reports them: a unit that exited
  with 0 reads "finished", and only a unit that failed is red. Each unit in
  `flightdeck/workspaces-list/v1` gains an optional `code`.
- The schema of `flightdeck/workflows-show/v1` no longer promises limits
  that a graph can break. The documents that flightdeck prints are the same.

## [0.12.0] - 2026-12-23

### Added

- flightdeck keeps a usage log: each run appends one line to
  `flightdeck/usage.jsonl` in the state directory, such as
  `~/.local/state/flightdeck/usage.jsonl`. A line holds the command, the
  names of its flags, the exit code and timings, never an argument's value.
  The README says what a line holds and how to turn the log off.
- `flightdeck self usage`, `flightdeck self figures list`, `flightdeck self
  runs list` and `flightdeck self runs export` read the usage log back. The
  help of `flightdeck self usage` names the log's file and the variable
  that turns the log off.
- The Journeys page names the board it shows under its heading. When
  Board's list of known boards, `~/.config/board/config.json`, names more
  than one board, a picker there shows another board's journeys, and the
  page's address keeps the board. A board's name is its folder's last
  component, and the file's personal board is named `personal`. The server
  reads only folders that the file names, and refuses any other name.
- The Journeys page has a filter that narrows the tree to the journeys
  whose title, file name or entry holds its words, and a Failed or not run
  button that leaves out the journeys whose last run passed. The address
  keeps both.
- The panel's Last run shows a Steps bar, with one marker for each step:
  passed, failed or not run.

### Changed

- A journey's title in the Journeys tree wraps at every width rather than
  being cut off, and a step that the last run never reached is muted by its
  colour rather than by opacity, so its text keeps its contrast.
- `FLIGHTDECK_USAGE_LOG=off` turns flightdeck's usage log off.
  `CRUMBKIT_USAGE_LOG` no longer turns it off, so a person who set
  `CRUMBKIT_USAGE_LOG=off` sets `FLIGHTDECK_USAGE_LOG=off` instead.
- The crumbkit crates move to 0.6.18. flightdeck's adoption map and index
  name crumbkit 0.6.18 and adopt its usage-log rules, KIT-8, KIT-USE-1 and
  KIT-USE-2. The Rust standards map, its index and the shared lane name the
  commit that withdrew CLI-7, and the map's CLI-7 exception is gone.
- CI's `skill` job installs cargo-crumbkit 0.6.18, the release that the
  adoption map adopts.

## [0.11.0] - 2026-12-23

### Added

- The Journeys panel's Last run row shows the run's result, finish time,
  step count and duration, and how many bytes the run keeps: on this Mac,
  when the run's folder is here, and committed to the board, counting
  command output and failed steps' screenshots. A command-line
  journey's run shows as a transcript: each step by its title from the
  journey, with each command's exit status and output in a dark terminal,
  which folds past 20 lines. Play shows the steps one at a time, or all at
  once when the system asks for reduced motion. The Last run sentence, the
  transcript, the filmstrip and the panel's step list number each step by
  its position in the run, counting shared steps.
- A web journey's run shows as a filmstrip, and "Open the run" opens a
  full-width page with the chosen step's large screenshot and its checks.
  The page opens on the first step that did not pass. A failed step's
  screenshot comes from the board; a passing step's comes from the run's
  folder on this Mac, when it is still there, and the page says so. A
  frame with no screenshot says why. The large screenshot gives its size,
  read from the picture, and at actual size it scrolls in a box that the
  keyboard can reach. A step that the journey no longer has says so once
  the journey and its shared steps are read, and a shared steps record
  that cannot be read is named with the reason.
- `GET /api/journeys/run` returns a run's steps, checks and output as
  `flightdeck/journey-run/v1`, with the values the run kept and the shared
  steps record of each step. `GET /api/journeys/shot` returns one of its
  screenshots, and refuses any path outside the run's evidence or folder.

### Fixed

- A client refused with 503 because the server already holds its limit of
  connections reads that reply on Windows. The server closed the refused
  connection before the client's request arrived, and the reset that the
  late request drew discarded the reply on Windows. The server now reads
  and drops what a refused client still sends, for at most 500 ms, on a
  thread of its own, with at most 16 such refusals at once.
- `flightdeck plugin call` answers a missing Board with
  `flightdeck::board::not_found` and the hint "install Board, or set
  FLIGHTDECK_BOARD_PROGRAM to its path", as `flightdeck workflows show`
  does. It answered `flightdeck::board::failed` with no hint. A Board query
  that fails still answers `flightdeck::board::failed`, now with the hint
  "check again".
- A command that prints a line longer than the line limit, or more output
  than the total limit, and then exits at once ends its run with
  `flightdeck::run::output_limit`. When the command exited before
  flightdeck read the long line, the run ended with
  `flightdeck::run::no_document` instead.

## [0.10.0] - 2026-12-22

### Added

- A Journeys page draws each app's journeys as the tree that Board's
  journeys plugin works out, from the app to where the user starts, then
  the steps that journeys share, then each journey with its last run
  result. A side panel shows the selected journey's steps and its last
  run, with the step that failed and who was at fault. When flightdeck
  holds a tool, the tool's commands with no journey show as gaps. The
  `journeys` module and `GET /api/journeys` and
  `GET /api/journeys/record` serve it.

## [0.9.0] - 2026-12-20

### Changed

- `model::Recovery` gains `Terminal`, `Program` and `After`, and the new
  `model::Then` is the step that follows an `After` step's repair.

### Fixed

- The failure card shows a tool's `after`, `program` and `terminal` steps.
  An `after` step shows its repair and then its next step, as a chip when
  that step is a command of the tool. A `program` or `terminal` step shows
  the command to run. A recovery or alternative of a kind flightdeck does
  not know is left out by itself, so the other alternatives still show. An
  `after`, `program` or `terminal` step that lacks a field it needs is left
  out the same way, and the failure's code and message still show.

## [0.8.0] - 2026-12-19

### Changed

- Commands that the page shows or copies quote each value, so a path with a
  space, a quote or a backslash pastes as one word.
- flightdeck takes every crumbkit crate at 0.6.11. The text of `workflows
  show`, `projects show` and `workspaces show` shows a control or format
  character in a title or name as its escape, such as `\n`.
- flightdeck takes the 2026-12-15 cargo group (crumbkit crates, starmap,
  getrandom, jiff and jsonschema updates) with every crumbkit crate at 0.6.10,
  and its adoption map and index name crumbkit 0.6.10.

## [0.7.0] - 2026-12-07

### Added

- flightdeck publishes a compliance report. `standards.toml` adopts the
  Rust standards and, in `crumbkit-standards.toml`, the rules of
  crumbkit's standard for the crumbkit crates flightdeck uses. CI's `lane`
  job judges KIT-2, KIT-4, KIT-5, KIT-6, KIT-7 and KIT-PROC-1 and a new
  `skill` job, which checks the embedded skill's command lines, judges
  KIT-SKILL-1, through `scripts/compliance-results.sh`, and a review in
  `standards.toml` judges KIT-1 and KIT-3. The report also holds the suite
  `gates`, whose cases are `lane`, `app` and `page`, the jobs that the
  required check needs, and the commit of crumbkit/standards that its
  indexes name. All four jobs also run on the schedules.
- A released document keeps its shape under its id. A document that
  `flightdeck schemas show` describes may gain an optional field, and any
  other change to its shape takes a new version id. The Board plugin's type
  `flightdeck/workflow-graph/v1` does not change at all. A test compares
  each released shape with a frozen copy. crumbkit versions the documents
  that it writes for every tool, such as `flightdeck/failure/v1`.

### Changed

- The project pages no longer use the four Board commands that start,
  approve, move and merge a change, `board changes start`, `changes
  approve`, `changes next` and `github merge`, so the pages read the same
  with Board 0.1.12 and with the next Board release, which removes them.
  Answer records the answer and runs nothing else.
- The One project page always shows the project's decisions and task tree,
  and lists each repository by its remote.
- `flightdeck projects list` prints no `changes` column, and `flightdeck
  projects show` prints no changes, evals or workspaces and no repository's
  mount. Their documents, `flightdeck/projects-list/v1` and
  `flightdeck/projects-show/v1`, keep their shapes: `changes`, `landing`,
  `open_changes`, a task's `summary` and a question's `blocked_work` are
  always null, `mounts` is always empty, and the sections `changes`, `evals` and `workspaces` are always
  unavailable with `flightdeck::projects::section_missing`.
- flightdeck takes crumbkit 0.6.5.
- Every place that reads a commit id accepts the same ids: 40 or 64
  lowercase hexadecimal digits, so a SHA-256 commit works everywhere. A
  workflow graph read at a 64-digit commit now has its freshness checked,
  and the `flightdeck/workflow-graph/v1` schema admits a 64-digit source
  commit.

### Removed

- The project pages' Changes page, with Merge and Show the next step. Its
  address opens the project's page.
- The Changes column of the Projects list, the Changes, Workspaces and
  Evals cards, each repository's place on this Mac with Mount it and Open
  the checkout, and on the Task tree Start a change for it, the Change row
  and the task's summary.
- The actions `merge`, `start_change`, `next`, `mount` and `open_checkout`
  of `POST /api/projects/actions`, and the field `approves` of `answer`.
  The route refuses each with `flightdeck::projects::action` before Board
  starts. The code `flightdeck::projects::approve_state` goes with them.
- The Compliance site builder moved to
  [crumbkit/compliance-site](https://github.com/crumbkit/compliance-site),
  which builds the same `compliance.json` and `compliance.html` from the
  same config and reports. Install it with
  `brew install crumbkit/tap/compliance-site`, and run
  `compliance-site fetch` and `compliance-site build` where you ran
  `flightdeck compliance fetch` and `flightdeck compliance build`.
  compliance-site reads the Board program and board directory from
  `COMPLIANCE_SITE_BOARD_PROGRAM` and `COMPLIANCE_SITE_BOARD`, so a script
  that sets `FLIGHTDECK_BOARD_PROGRAM` or `FLIGHTDECK_BOARD` must rename
  them, or a config read with `--config board:<path>` comes from the
  personal board.
  flightdeck no longer has the `compliance` command group, the
  `flightdeck/compliance/v1`, `compliance-fetched/v1`,
  `compliance-config/v1`, `compliance-fetch/v1` and
  `compliance-board-fetch/v1` schemas, or the `flightdeck::compliance::`
  and `flightdeck::output::` failure codes. The unpublished
  `@crumbkit/flightdeck-headless` and `@crumbkit/flightdeck-react` packages
  and the release's jobs that packed and published them moved too.

### Fixed

- `flightdeck projects show` and the project pages read a project that
  holds a decision, an owned task or an answer whose question record is
  gone. Each made the whole read fail with `flightdeck::board::failed`. A
  decision and a task name the person, or else the agent, program or
  session, and such an answer reads "question not found".
- flightdeck opens a tool that cargo runs as a subcommand, such as
  cargo-crumbkit. When the program's file name is `cargo-<word>`, each
  query that reads the tool's description starts with `<word>`, as cargo
  passes it, so `flightdeck open cargo-crumbkit` no longer fails with
  `flightdeck::tool::load` at `--version`.
- A `flightdeck::tool::load` failure of a cargo subcommand tool names the
  words flightdeck ran, with the subcommand word first, so its message,
  its `command` field and its hint read `cargo-crumbkit crumbkit --version`
  where they read `cargo-crumbkit --version`, and running the hint's
  command reproduces the failure.

## [0.6.0] - 2026-12-02

### Added

- `flightdeck projects list` and `flightdeck projects show NAME [--mount
  MOUNT]` read `board projects list` and `board projects show` and print
  `flightdeck/projects-list/v1`, with the projects grouped by realm and
  each child after its parent, and `flightdeck/projects-show/v1`, with
  every section of the project as Board sends it and a headline taken from
  Board's counts. A Board without the projects plugin fails with
  `flightdeck::projects::no_plugin`.
- The page's rail shows Projects, with the questions waiting on you, and
  the Projects, One project, Task tree, Changes and Questions pages draw
  the signed artboards 40 to 45. `GET /api/projects` and
  `GET /api/projects/<name>` send the commands' documents, and
  `POST /api/projects/actions` runs the one Board command that a button
  names: `plans answer`, then `changes approve` when the chosen option
  names a change, `projects edit --remove-task`, `github merge`,
  `tasks claim`, `changes start`, `mount add` or `changes next`, or opens
  a mounted checkout.
- The compliance config's optional `[matrix]` table draws the groups its
  `one_row` names as one matrix row each, and with `written = "per-group"`
  each group's written rules as one row. The document gains `joined`, with
  each joined row's members and each cell's worst member state. A
  `one_row` group no report carries fails the build with
  `flightdeck::compliance::group_unknown`, unless a sent report cannot be
  read, such as a rules/report/v1 report or one that is not JSON, and so
  may carry it, and two that share a rule with
  `flightdeck::compliance::group_overlap`; nothing is written.
- The Compliance page shows each repository's own value under each chip,
  heads each column with the repository's name under its organisation,
  lists only the rows that reach two or more shown repositories unless
  Rows › All rules is chosen, and opens a panel of a joined row's members
  from its cell. Add repository, each column's remove menu, Categories and
  Reset change which repositories and categories it shows. The page's
  address holds the choice, so a reload keeps it in every browser, and the
  browser's storage keeps it for the next visit. The headline, tiles and lists count
  only the shown repositories.
- Merge and Remove from project run only with a single-use confirmation id.
  `POST /api/projects/previews` of the action runs nothing and answers with
  its command and an id bound to it, and `POST /api/projects/actions`
  refuses the action without that id with
  `flightdeck::projects::needs_confirmation`, or with
  `flightdeck::projects::confirmation` for an id that is unknown, used,
  expired or issued for another command. The page's Run it sends the id
  that its preview issued.
- A compliance config source can be `kind = "board"`. `compliance fetch`
  runs `board rules report` on that board and writes its report beside a
  `flightdeck/compliance-board-fetch/v1` record that names the machine it
  ran on by a digest of its name. A failure keeps the older report and
  records the code, or removes the older report when the record cannot be
  written. When the owner's directory cannot be written at all, the row
  fails but the older report stays, so its column keeps reading current. A board
  source with no board or a board path without a leading `/` makes the
  config invalid. The fetch's new codes are
  `flightdeck::compliance::no_board`,
  `flightdeck::compliance::board_failed` and
  `flightdeck::output::over_budget`, and a fetched board's row reads
  `reported`.
- `compliance build` and `compliance fetch` take `--config board:<path>`,
  which reads the config from a record in the board, and fail with
  `flightdeck::compliance::no_config` when the record is missing. A
  record's `path` and `board` values may not be absolute or hold `..`.
- The compliance document gives a board's column `place`, `board_path`,
  `fetch_failure` and `fetched_here`, and names a board config in
  `config`. The
  Compliance page draws the board as the first, tinted column, with a card
  for its report, an amber chip on the cells of a refused fetch, and a
  note under the matrix.

### Changed

- `flightdeck compliance build` reads `rules/report/v3`, so pattern,
  doc-tree, exists and contains rules get measured cells. A failing cell
  reads `matched`, `unlinked`, `missing` or `lacking`, and the Compliance
  page captions it, explains the captions in a key under the matrix, and
  gives its sentence in the Failing and Trial lists. A v1 report now makes
  its column `invalid_report`, with a message that names Board 0.1.10, the
  first release that writes v3.
- The build still reads `rules/report/v2`, which Board 0.1.9 and earlier
  write, beside v3, until the owner's board runs Board 0.1.10. A v2 column
  draws as it did in 0.5.0, and a page can hold v2 and v3 columns. Any
  other `$type` makes its column `invalid_report`, with a message that
  names both versions.

### Fixed

- `flightdeck compliance fetch` replaces the old report when the artifact's
  file is named `old-report`. It used to keep the old report and record
  the new run, so the page showed an old report as current.
- The compliance config refuses a repository whose name starts with
  `.fetch-`, in any case, because the fetch removes such files from the
  owner's directory as its own temporary files before every fetch.

## [0.5.0] - 2026-12-01

### Added

- `flightdeck compliance build` lists an imposed rule under the trial
  folder, `[imposed] trial` in the config or `<root>/imposed/trial`, as a
  trial row with `trial: true`. The document's counts, each column's counts
  and each group's state leave trial rows out, and `trial_counts` on the
  document and on each group cell holds them. A `trial` outside the root
  fails with `flightdeck::compliance::trial_outside_root`. The Compliance
  page draws trial rows under an "In trial" heading with dashed chips and a
  `trial` tag, adds an "In trial, not counted" tile, a note under the
  headline, a Trial list and a roll-up of the groups that hold a trial
  member. The Groups page, a control's page and the build's summary leave
  trial rules out of their counts and their drift. A document with no
  trial row is unchanged.
- `flightdeck compliance build` reads Board 0.1.7's `rules/report/v2`
  beside `rules/report/v1`. Each row of the document gains its rule's
  `targets`, `judged_by` and `owed_by`, and each cell's facts gain `pins`,
  when a report gives them. When two reports give one rule different
  values, the first report by repository name decides and the build prints
  a `flightdeck::compliance::reports_disagree` warning, which the document
  also lists under `warnings`. The Rules page names a passing version
  rule's pinned version, a body rule's target, the audit that judges a
  written rule and the pull request that left an obligation owed.
- The record type `flightdeck/workflow-graph/v1`, an agent's reading of a
  workflow as lanes, groups, nodes, edges and bindings to live records,
  with at most 8 lanes, 40 groups, 200 nodes, 400 edges, 40 bindings and
  20 sources. `flightdeck plugin install` writes the `flightdeck` Board
  plugin, which ships the type's schema and the read-only capability
  `flightdeck.check`, into `$XDG_DATA_HOME/board/plugins/flightdeck`.
  `flightdeck plugin call` answers Board's call of it.
- `flightdeck workflows list` and `flightdeck workflows show SLUG` read the
  graphs under `/workflow-graphs/` through `board query` and `board log`,
  check each one, and place the records that each binding matches.
  `FLIGHTDECK_BOARD_PROGRAM` names the Board program and `FLIGHTDECK_BOARD`
  the board's directory.
- The page's rail shows Workflows when flightdeck found a Board program,
  and hides it when the list says Board will not start. The Workflows
  page draws a graph as a swimlane with a panel on desktop and as a run
  sheet on a phone. `GET /api/deck` says only whether flightdeck found a
  Board program, and starts no Board, and
  `GET /api/workflows` and `GET /api/workflows/<slug>` send the commands'
  documents.

- `flightdeck compliance fetch --config FILE --reports DIR` downloads each
  repository's newest rules report from its GitHub workflow runs through
  `gh`, and writes `<owner>/<repo>.fetch.json` beside it, a
  `flightdeck/compliance-fetch/v1` record of the newest run, the run the
  report came from and the commits on the branch since. A repository whose
  query fails gets a failed row, and the command exits with 1. Without gh
  on `PATH` it fails with `flightdeck::compliance::no_gh` and writes
  nothing.
- `compliance build` reads those records. A repository whose newest run
  uploaded no report reads `no_report`, and the document names its runs,
  the commits since its report, how often its job runs (`every_hours` in a
  source) and the paths each rule applies to. `--rules-branch NAME` names
  the imposed set's branch.
- `compliance.html` draws those facts as the signed artboards show: each
  report's run sentence on the Rules page, the run of a repository whose
  newest run sent no report, a rule only that repository reaches read as
  stale, the imposed set's repository and branch beside the build run, the
  commits since a report's run, and a rule's "Applies to" paths.

### Changed

- The headless package's `parseDocument` checks a compliance document with
  schemas generated from the published JSON Schema. It now accepts a pin
  line of 0, and it refuses a negative `source_run` id or number and a
  `dry_run` that is present and not `true`.
- `compliance.html` follows its signed mockups more closely. Suite names
  write TypeScript and JavaScript with their capitals. A zero rule that fails
  in several repositories on one suite run gives one Failing item naming
  them all. A repository's failing measured rule comes first, and
  repositories with no report come before stale ones. Paths, commits and
  measures in notes are set in the mono face. The failing panel heads its
  table with the budget's unit and names files without a leading slash. A
  repository's written rules name the audit that judges them. A pattern
  rule's checker names what it quotes. The Rules page lists no zero checker,
  a pin's Failing item names only the pin, and run links have no underline
  until hovered.
- The compliance pages order and word more as their signed artboards do. The
  matrix lists its measured rules worst first, and the Failing list gives
  the newest report's failing rules first. The Rules page sorts rules of
  one state by checker, then standing before obligation, then by reach,
  says "all 8" of a rule that reaches every repository, and captions a
  current budget with its largest measure. A stale note writes language
  names such as Python with their capitals. A repository's page names a
  version rule's checker alone, sets the selected rule in the regular
  weight, and drops the Checker and Reads rows from the failing panel.

## [0.4.0] - 2026-11-27

### Added

- `flightdeck compliance build --out DIR` also writes `compliance.html`, a
  page that draws the compliance document with no server. It holds its
  script, styles and document in the one file and requests nothing else, so
  it opens from disk in Chromium and Safari and inside a Flare share. It
  shows the Compliance page, the Rules page and each repository's page, and
  keeps filters and the selected rule in the address. A page over Flare's
  4 MiB cap adds the warning `flightdeck::compliance::over_flare_cap` to the
  text output's note and to `site.warnings` in the JSON output, which also
  names both files and the page's size. A document too large for the 1 MiB
  output budget fails with `flightdeck::output::over_budget` after both
  files are written. When the embedded page has no
  marker for the document, the command fails with
  `flightdeck::compliance::no_page` after it writes `compliance.json`.

## [0.3.0] - 2026-11-26

### Added

- The page's `ui/` is a pnpm workspace with two packages beside the page.
  `@crumbkit/flightdeck-headless` parses the `flightdeck/compliance/v1`
  document and turns it into the view models of the Compliance page, one
  repository's page, the Rules page, one control's page and the groups
  page: their headlines, tiles, rows, counts, drift, a word for every state
  and a spoken name for every cell. It has no DOM, network or styling, and
  reads the document only through a `ComplianceSource` the app passes in.
  `@crumbkit/flightdeck-react` holds `useComplianceDocument`, `useCompliance`,
  `useRepositoryCompliance`, `useRulesOverview`, `useControl` and
  `useControlGroups`, which keep the filters, the sort, the expanded group
  and the selected rule in the page address and return prop getters with
  their roles, `aria-pressed`, `aria-sort`, `aria-expanded` and focus
  moves. Both depend on `@crumbkit/ui` at its `v0.1.0` tag.
- A release can publish `@crumbkit/flightdeck-headless` and
  `@crumbkit/flightdeck-react` to npmjs at the release's version, with npm
  trusted publishing, and attach both tarballs to the GitHub release. It
  does so only once the repository variable `NPM_PUBLISH` is `true`; until
  then a release attaches the binary archives alone. The packages ship
  compiled JavaScript and declarations, name `@crumbkit/ui` and each
  other by exact version, and install with one `pnpm add` under pnpm's
  default settings. Before anything is published, the release installs both
  into a new project, checks that it holds one copy of `@crumbkit/ui`,
  type-checks a consumer and renders a page with them. `docs/packages.md`
  gives the install line.
- Every file a release attaches, the binary archives, `SHA256SUMS` and any
  tarballs, carries a build provenance attestation, which
  `gh attestation verify <file> --repo crumbkit/flightdeck --signer-workflow
  crumbkit/flightdeck/.github/workflows/release.yml` checks.
- `flightdeck compliance build --config <file> --reports <dir>` reads the
  `rules/report/v1` file that `board rules report` writes for each
  repository, at `<dir>/<owner>/<repo>.json`, and prints one
  `flightdeck/compliance/v1` document with `--json`, or a line per
  repository with its report's time and its failing, stale and drift
  counts. Each cell reads `failing`, `stale`, `not_readable`, `current`,
  `written` or `absent`. A suite run or a report older than the config's
  `stale_after_days` reads stale. A repository with no report, or an
  invalid one, gives its column `flightdeck::compliance::no_report` or
  `flightdeck::compliance::invalid_report`, and the other columns still
  render. Each repository's drift copies the report's and adds whether it
  read another rule set and whether it read an older commit of it. `--out`
  also writes `compliance.json`, replacing an earlier one only once the new
  file is whole. The config is `flightdeck/compliance-config/v1` TOML, and
  `flightdeck schemas show` prints both schemas. A config it cannot use
  stops the build with `flightdeck::compliance::config_invalid`, and a
  directory it cannot write with `flightdeck::compliance::out_failed`. The
  command reads only files, and needs no Board, network or token.
- `FLIGHTDECK_PORT` sets the port that `flightdeck open` listens on, on
  127.0.0.1. When it is unset, the system still picks a free port. A value
  that is not a port from 1 to 65535 stops `flightdeck open` with
  `flightdeck::environment::invalid`, and a port that another program
  holds stops it with `flightdeck::server::failed`.
- `mxv.toml` declares how mxv runs flightdeck in a workspace, on a port
  that mxv gives through `FLIGHTDECK_PORT`.
- `flightdeck skills install` writes flightdeck's agent skill into each of
  `~/.claude/skills`, `~/.agents/skills` and `$CODEX_HOME/skills` that
  exists, or into the directory that `--dir` names. `flightdeck skills
  check` exits with 1 when a copy is missing or differs from the one this
  flightdeck embeds, and `flightdeck skills print` prints it. The skill
  tells an agent when to open a tool's page, to start `flightdeck open` in
  a terminal the person can see, how the one-time launch code and
  `--no-browser` work from another machine, what `--read-only` and the
  confirmation of destructive commands do, how the Usage view shows the
  commands that agents run badly, and what each failure code of
  `flightdeck open` means.
- The root command takes `--no-input`.
- When a tool mounts crumbkit-starmap's `self environment list`, the page
  has an Environment view beside Usage. It lists each environment variable
  that the tool declares, and those crumbkit reads under their own
  heading, with its type, its rule when unset, its source, its value as
  flightdeck started the tool and its state. A withheld value shows as
  eight dots and never reaches the page. A row opens to the variable's
  purpose, effect, values, check, group and bind. A failure that names a
  declared variable links it to its row. A tool without the command has no
  Environment button, and when the command fails the rest of the model
  still loads.
- `flightdeck self environment list` prints the environment variables that
  flightdeck reads, as its `starmap.toml` declares them, and the ones that
  crumbkit reads in every tool. `flightdeck open flightdeck` therefore has
  an Environment view. The variables flightdeck reads itself are `PATH`,
  `FLIGHTDECK_PORT` and `FLIGHTDECK_MXV`.
- `flightdeck open` without a tool serves a page of the mxv workspaces on
  this machine. Each workspace's card gives its branch, its checkouts,
  how many of its units run, its routes, or its host ports when this mxv
  has no `proxy status`, and whether it is pinned. A card opens the
  workspace's page, which gives each checkout's branch, commit and
  uncommitted changes, and each unit's state, ports and route links. The
  pages ask mxv again every 10 seconds for the list and every 5 seconds
  for one workspace. With a tool, the top bar's Workspaces button opens
  the same pages, and the rail's Commands link comes back to the tool.
- `flightdeck workspaces list` and `flightdeck workspaces show NAME` print
  what the pages show, from `mxv list`, `mxv status` and
  `mxv proxy status`. `GET /api/workspaces` and
  `GET /api/workspaces/<name>` send the same documents, and
  `GET /api/deck` says whether the server holds a tool. flightdeck runs
  `mxv`, or the program that `FLIGHTDECK_MXV` names, and fails with
  `flightdeck::workspaces::mxv_missing` when it cannot start it,
  `flightdeck::workspaces::mxv_failed` with mxv's own code when a query
  fails, and `flightdeck::workspaces::not_found` for a name that mxv does
  not know. A workspace whose `mxv status` fails keeps its card, which says
  that its units are unknown and gives mxv's code.

### Changed

- flightdeck no longer depends on the unmaintained humantime crate
  (RUSTSEC-2026-0542); it reads and writes times with jiff. It now reads a
  run's `at` in any RFC 3339 form jiff accepts, such as an offset like
  `+01:00`, a lowercase `t` or `z`, or a space for the `T`, where it used to
  drop a run whose `at` was not `Z` time. It refuses an `at` with a fraction
  of 10 or more digits, which it used to truncate, and still drops a run
  from before 1970. The stream's `started_at` keeps its format, and a clock
  before 1970 now writes as the epoch instead of panicking.
- flightdeck builds on crumbkit, crumbkit-skills, crumbkit-process and
  crumbkit-test 0.6.0, and mounts its `skills` commands from crumbkit-skills.
  The help of `flightdeck skills` names flightdeck, and the `Rows:` line of
  `skills check` and `completion check` says that the default text also
  lists the rows that report a warning.
- On a tool built on crumbkit 0.3.2 or later, flightdeck runs
  `self figures list`, `self usage` and `self runs list` with
  `<TOOL>_PROGRAM=flightdeck`, such as `SHELF_PROGRAM` for shelf, and with
  `--exclude-program flightdeck`. The tool records those runs as
  flightdeck's and leaves them out of what it reports. The three commands
  are now counted like any other: the person's and agents' runs of them
  show in the Figures, Weight and Both tabs, get cost cards and findings,
  and show in the Usage view's history. The rows of these queries that
  earlier versions wrote to a usage log carry no mark, so they are counted
  until they leave the log's 7-day window. A tool on an earlier crumbkit
  keeps the three uncounted, as before.
- On a tool built on crumbkit 0.3.2 or later, `GET /api/model` marks a
  command `built_in` when the tool's `commands list` row does. A tool's own
  command under `self`, such as a `self update`, is no longer built in, and
  crumbkit's `completion` and `skills` commands are. A tool on an earlier
  crumbkit keeps the rule by group name.
- The Usage view's history keeps every run of the tool's root command, such
  as a person's or agent's `--version`. Earlier versions left out each
  successful run of the bare root command, because the loader once ran
  `--version` with the person's state directory. The `--version` rows that
  those loaders wrote stay in the usage log until they leave its 7-day
  window.

### Fixed

- A run whose tool prints a failure with a `terminal`, `program` or `after`
  step, as tools on crumbkit 0.6.0 can, ends as the tool's failure with its
  code and message. Earlier versions could not read such a failure and
  ended the run with `flightdeck::run::no_document`. The page does not show
  those steps.

## [0.2.0] - 2026-11-11

### Added

- `flightdeck completion install` writes flightdeck's shell completion where
  the shell loads it, for bash, zsh and fish, with `--shell` naming the shell
  when `SHELL` does not. `flightdeck completion check` exits with 1 when the
  installed file is missing or differs, and `flightdeck completion print`
  prints the registration script. flightdeck also answers a shell's
  completion request, which a shell makes by running flightdeck with
  `COMPLETE` set to its name. flightdeck now builds on crumbkit 0.3.2 with
  its `complete` feature, and on crumbkit-process and crumbkit-test 0.3.2.
- The Usage view gains a Both tab, after Weight, when the tool keeps
  figures. It lists every command with a bar of its path weight, from the
  Weight tab's measurement, and a bar of its runs, sorted by weight times
  runs, shown as the tokens agents read in 7 days. Chips choose a corner:
  heavy and often, light and never, heavy and never, or light and often,
  each with its count, and a line under the chips says what the chosen
  corner suggests. A command is heavy from 4,000 B, half the default path
  budget, runs often from the median runs of the commands that ran, and
  never when it has no runs. The loader's own queries, crumbkit's built-in
  commands and commands with a page that was not measured stay out of
  every corner. `GET /api/model` marks each command `built_in` when it
  sits under crumbkit's `commands`, `schemas`, `self` or `aliases` groups.
  A command that ran without the figures reporting its output size has a
  partial path in both the Weight and Both tabs, except one that
  `commands list` marks as printing no result, whose output is 0 bytes.
  `GET /api/model` sends `prints_no_result` on each command. Rows that read the same
  list the heaviest first. The tab loads as its own file and measures
  nothing of its own.
- The Usage view gains a Weight tab, after Figures. For each command it
  shows the help pages a reader passes to reach it, the tool's own page,
  each group page and the command's own page, and the 95th percentile of
  the command's real output, as a stacked bar against crumbkit's default
  path budget of 8,000 B, with the bytes, the tokens at 4 bytes a token,
  the distance from the budget and the heaviest step. Opening a row shows
  each step against its default page budget (1,500 B the root page, 800 B
  a group page, 1,200 B a command page), and a step or path over budget
  says "over by" in the danger colour. A page that could not be measured
  shows why, and its path is marked partial and never called over or
  under. The page measures the help pages the first time the tab opens,
  through `GET /api/weight`, and keeps them until it reloads. The server
  keeps a complete measurement, so a later request starts no further help
  run, and a request that arrives during a measurement shares it. A
  measurement with a problem is measured again by the next request. One
  that stopped before some pages at its 30-second limit or flightdeck's
  stop is kept, and the tab shows a Measure again button above it, which
  sends `GET /api/weight?again=1` to measure again. The button also shows
  after a failed request or a measurement with a problem. Stopping
  flightdeck stops a measurement at once. It runs `-h` of each distinct
  page once with a cleared environment and a temporary `XDG_STATE_HOME` that it removes afterwards, so the person's
  usage log never counts the measurement. It runs 4 pages at a time, stops
  a page after 2 seconds or 64 KiB, starts none after 30 seconds and
  measures at most 400 pages. A page whose path has a word that starts
  with `-` is not run. The tab loads as its own file.
- The Usage view opens from the top bar on a Figures tab, a table of every
  command with its runs, failed runs, refused runs, help pages read before
  running, and the median and 95th percentile of its wall time and output,
  from the tool's `self figures list`. A column header sorts the table, by
  runs, most first, until another is chosen, and a command's name opens its
  form. A command with no runs shows dashes. The loader's own queries,
  such as `commands list`, show "not counted" last in every order, with a
  note saying the figures leave out every run of them, and `GET
  /api/model` gives each command a `counted` field, false for those
  queries. At phone width each command is one row, sorted by a "Sort by"
  select. Figures sits before Steps, Sessions and Flags in the view's tab
  bar. The top bar shows Usage when the tool keeps figures or lists its
  runs, so a tool whose crumbkit-usage prints no runs list still gets
  Figures. The top bar's controls wrap at phone width, so the page never
  scrolls sideways.
- When the tool mounts `self runs list`, the page has a Usage view, reached
  from Commands and Usage in the top bar or from Steps, Sessions and Flags
  on a command's cost card. Steps is a matrix of which command an agent ran
  next within a session, with the steps before and after the chosen command
  and the commands run twice in a row. Sessions shows each session that ran
  the command as a lane of runs coloured by what became of each one, and
  one session run by run. Flags shows, for each command, how many runs
  passed each flag, the flags no run passed and the defaults runs override.
  The cost card adds the median wall time and output, the sessions that ran
  the command and its failures by code. `GET /api/model` gives the tool a
  `history` of runs, or null, and each command's figures a `p50_ms` and
  `p50_out_bytes`. The loader runs `self runs list --json --full --all
  --no-input` beside the figures and leaves out its own queries and the
  tool's `--version`. A count of the wrong JSON type in the figures is read
  as not reported for that figure alone. The test tools move to
  crumbkit/crumbkit#328, whose shelf prints the runs list and the medians.
- Each run starts in a directory that the page chooses. The top bar shows the
  working directory, which starts as the directory flightdeck started in and
  can be changed by typing a path, and each run's card records the directory
  it used. `POST /api/runs`, `/api/previews`, `/api/confirmations/<id>` and
  `/api/choices` take an optional `directory`, which must be an absolute path
  to a directory that flightdeck can enter or the request is refused with 422
  and `flightdeck::run::directory`. A confirmation id binds the directory as well
  as the command line, and `GET /api/model` names the directory flightdeck
  started in. `flightdeck open` makes a relative program path and each
  `PATH` entry absolute at launch, so a run in another directory starts the
  same tool and never a program planted there. With a bare tool name it refuses
  to start with `flightdeck::tool::search_path` when a relative `PATH` entry
  cannot be made absolute.
- A value in a result that is wholly an absolute http or https URL is a link
  that opens in a new tab. No other scheme becomes a link.
- flightdeck builds and runs on Windows, and a release attaches a Windows
  binary in a zip archive beside the macOS and Linux archives. On Windows a
  tool and every process it starts run in a job object, and a cancel, a
  dropped run or an output limit ends the job at once, without the SIGINT
  and SIGTERM steps that Unix gets. `flightdeck open` on Windows prints the
  opener page's path for you to open, because flightdeck has no Windows
  browser opener yet.
- A command's form shows what the command costs the agents that call it,
  from the tool's own `self figures list` and `self usage`: the runs and
  the days they cover, the 95th percentile of its wall time and of its
  output in bytes and about how many tokens, how many runs failed, the
  calls an agent could have saved, and a sentence for each slow command,
  help loop, most retried failure and heavy output that the tool found.
  Each figure shows only when the tool reports it, and the form grows to
  show the card, its fields and Run together. `GET /api/model` gives each
  command a `cost` field, whose findings each name their `kind`, and the
  tool a `figures_since` day. The loader runs `self figures list` with
  `--full`, and runs `self usage --json --full --no-input` at the same time
  when the tool mounts it. When `self usage` fails, the card shows the
  figures without findings.

### Changed

- flightdeck refuses to load a tool whose `commands list` names a command
  path with a word that is empty or starts with `-`, and says so with
  `flightdeck::tool::load`, quoting the path. The refusal of a name with a
  control character quotes the name too, with each control character
  escaped. The tool would read such a word as an option,
  so no command could have it, and refusing it at load keeps it off the
  command line of every run, preview, choices run and help run.
- Loading a tool asks `--version`, `commands list`, `schemas list` and
  `schemas show` with `XDG_STATE_HOME` set to a temporary directory that
  is removed when the load ends, as the help measurement already did, so
  flightdeck no longer writes those runs to the person's usage log. The
  person's and agents' own runs of `commands list`, `schemas list` and
  `schemas show` are now counted, get cost cards, and show in the Figures,
  Weight and Both tabs. The rows that earlier versions wrote to a usage
  log for these queries are counted too, until they leave the log's 7-day
  window. A load that cannot make the directory fails with
  `flightdeck::tool::load` and says so.
- The cost card reads a large output in the short form: from 10,000
  tokens in thousands, such as "about 12k tokens", and from a million in
  millions, such as "about 2.5M tokens". A smaller output still reads as
  an exact count, such as "about 346 tokens".
- When flightdeck is read-only and refuses a command that is not
  read-only, the refusal now names the command to run, `flightdeck open
  <tool>` with the program that flightdeck runs, in place of the words
  "start flightdeck without --read-only". The failure document writes a run
  recovery as kind `run` with its `call`.
- A failure that offered two repairs joined by "or" now gives one as its
  recovery and the other as an alternative, so the page and `--json` list
  them separately: a tool that is not found, a relative `PATH` entry (which
  now leads with giving the tool's path), and a choices source that printed
  no listing or ran out of time. A server
  failure of `flightdeck open` recovers with a retry in place of the words
  "run flightdeck open again", and one that has a check to make gives the
  check as its hint and the retry as an alternative.
- A second SIGTERM while `flightdeck open` stops ends it with 143, the
  code a shell gives for SIGTERM, where it gave 130. `help exit-codes`,
  `commands list` and `docs/commands.md` list 130 and 143 for `open`.
- `GET /api/model` gives each command a `class` field, which is `read_only`,
  `additive` or `destructive`. The server decides it from the command's
  effects: a command that declares itself both read-only and destructive is
  destructive, and a command that declares no effects is destructive. The
  runner and the page both read this field. Before, the page counted a command
  that declares both as read-only and offered Run, where the server asked for a
  confirmation or refused it under `--read-only`.
- The library has one `clock::Clock`, one `clock::SystemClock` and one
  `clock::Moment`, which the runner and the server share. They replace
  `runner::Clock`, `runner::SystemClock`, `server::Clock`,
  `server::SystemClock` and `server::Moment`. The runner reads
  `moment.instant()` from the clock it is given.
- flightdeck starts, reads and stops every child through crumbkit-process
  from crumbkit's repository, in place of its own process code. Runs and
  loads behave as before on macOS and Linux, with two exceptions. A load
  whose tool leaves running a process that left its process group and
  holds the tool's output open now ends one second after the tool exits,
  with the tool's own exit, where before it waited for the time limit and
  failed with `time_limit`. A run of a program named without a path that
  cannot start, such as a name that is not on `PATH`, now ends with
  `flightdeck::run::spawn` as its outcome, where before the run was refused
  with that code; a program given as a path that is missing or may not be
  run is still refused.

- The page has a new look. The dark appearance has cards a step lighter
  than the background, 3-pixel corners on cards and controls, and thin
  lines in place of shadows. One cyan marks links, focus and the filled
  buttons, which are Run and the chips that open a next or recovery
  command; the light appearance uses a deep blue in its place. The selected
  command in the rail has the accent's fill and a cyan edge. Words are set in IBM Plex Sans
  and commands, arguments and figures in JetBrains Mono, both served by
  flightdeck itself rather than a font service. The rail names each effect
  in a word without a coloured dot. The tool's version appears once, in the
  header. Numeric columns in a table, and their headings, are aligned to the
  right. On a 375-pixel phone the header wraps, nothing scrolls sideways,
  each example in the welcome takes its own line, and a table's column
  descriptions are hidden from sight but still read by a screen reader.
- With a form open, the command line and form take at most 40% of the
  window. The form scrolls inside that space while the Run button stays in
  view. After a run, the page scrolls the new card into view above the
  form, with the card's top showing. This includes a run the server
  refuses and a run that ends with no rows. When the card's rows run past
  the bottom of the view, the New rows button appears.

- flightdeck builds on crumbkit 0.2.0 from crates.io, including
  crumbkit-process, which it took from a commit of crumbkit's repository
  before. A run whose child exits while the page has not read the run's full
  queue of lines now ends within one second of the child's exit, where it
  waited until the page read or the run was stopped. The run keeps the
  child's last line, so a one-line document still ends the run. A page more
  than half a second behind at the child's exit loses lines from the middle
  of the output, and the run still ends as a result with no marker of the
  gap. An indented document longer than the queue, read by a page that has
  fallen behind, ends as a failure with no document.
- `commands list --json --full` gives the `open` row `prints_no_result: true`, and
  `schemas show` gains an optional `next` property and a shorter
  `cut.code` description, from crumbkit 0.2.0.

### Fixed

- The page opens at the top of the welcome. Before, the transcript
  scrolled to its end as soon as it appeared, so a phone opened the page at
  the end of the command list.
- A run of a crumbkit tool that sets `JsonLayout::Pretty` ends with its
  result, or with its failure and the failure's code, and the page draws
  its result as a table or a record as it does for a document on one line.
  The runner and the page now read a run's last document from the last
  line that starts with `{` to the end of the output. Before, they read
  only the last line, so such a run ended with
  `flightdeck::run::no_document`.
- A run of a command that does not offer `--full` reaches its result.
  crumbkit revisions before crumbkit/crumbkit#270, earlier than 0.1.0, refuse `--full` with
  `<tool>::cli::usage` and exit code 2 on a command whose JSON already
  holds every field, and the runner added `--full` to every run, so such a run failed before the tool
  did any work. The runner now adds `--full` only when the command's row in
  `commands list` lists it, as the command's own argument or a global one
  that it inherits, and the command does not print a headed answer or
  bytes, whose JSON already holds every field. It adds `--no-input` only when the
  command lists it too, because a tool that cannot ask a question need not
  declare it. It still adds `--json` to every run.
- A run of a command that prints no result reaches its result. Every
  crumbkit refuses `--full` on a command declared with `prints_no_result`,
  and `commands list` gives such a command no form. The runner added
  `--full` to it when its row listed `--full`. Since crumbkit/crumbkit#291
  the command's row has `prints_no_result: true`, and the tool's own
  `commands list` schema declares the field. The runner now leaves `--full`
  out for a marked command. On a tool whose schema does not declare the
  field, such as one on crumbkit 0.1.1, a command that prints no result and
  a command with no document have the same row, so the runner leaves
  `--full` out for every command without a form. A run of a command with
  no document whose handler prints enveloped rows that are not whole then
  shows only the rows' columns. On a tool that marks such commands, an
  unmarked command without a form keeps `--full`.

## [0.1.0] - 2026-11-04

### Added

- `flightdeck open <TOOL> [--read-only] [--no-browser]` starts a local
  server for the tool's page on 127.0.0.1, signs the browser in with a
  one-time launch code and a token, serves the tool's model at
  `GET /api/model`, and stops on Ctrl-C, SIGTERM or after 30 idle minutes.
  It fails with `flightdeck::tool::not_found`, `flightdeck::tool::load` or
  `flightdeck::server::failed` when it cannot start. Its first line names
  the page's address first.
- The page's server runs the tool's commands: `POST /api/runs`,
  `POST /api/previews` and `POST /api/confirmations/<id>` answer with a
  stream of JSON lines that ends with an `ended` line, or with
  flightdeck's failure document and 422, 503 or 500, and `POST /api/runs/<id>/cancel` cancels a
  run. A closed connection cancels its run, and a shutdown lets runs finish
  within a grace and cancels the rest. A body that does not arrive in time
  gets 408 with `flightdeck::request::timeout`.

- `flightdeck commands list`, `flightdeck schemas list` and
  `flightdeck schemas show`, crumbkit's own commands, describe flightdeck.
- The `model` module loads a crumbkit tool's description of itself into a
  model of its commands, arguments, goal headings, documents and inferred
  links, and fails with `flightdeck::tool::not_found` or
  `flightdeck::tool::load` when it cannot.
- The `runner` module runs a tool's command from a structured request,
  streams each line of standard output, and ends each run with an outcome.
  It refuses requests that the model does not allow with
  `flightdeck::run::refused`, runs a destructive command only with a
  confirmation id that a preview issues once its dry run succeeds, refuses
  every command that is not read-only in read-only mode, and fails a run
  with `flightdeck::run::no_document`, `flightdeck::run::spawn` or
  `flightdeck::run::output_limit` when the tool gives no document, will not
  start or prints too much. A refusal names the path as a list of words and
  the item, the arity or the earlier positional argument at fault. A run ends a second after its child exits even
  when a process in another session holds its output open, and dropping a
  run cancels it. A shutdown
  lets runs end within a grace, cancels the rest, and refuses new runs with
  `flightdeck::run::closed`.
- The model counts each command's runs from the tool's `self figures list`
  when the tool mounts it. A tool without it, or a failing call, loads with
  every count at 0. The commands that flightdeck runs to load the tool keep
  no count, because the figures include flightdeck's own runs of them.
- `flightdeck open` serves the web page, which the binary embeds from
  `ui/dist`. The page lists the tool's commands grouped by goal, finds one
  with ⌘K, builds a run from a form and shows each run as a card with its
  result as a table or a record.
- The page draws a stream's rows as they arrive, once per animation frame,
  with the time since the run started and a count of its rows. Cancel and
  ⌘. stop a run, which then reads "cancelled · exit 130 · N rows kept" and
  keeps its rows; Esc never cancels. A failure card shows the failure's
  message, cause, code, fields and labels, with its recovery as the
  primary chip and its alternatives as quiet chips, each of which fills
  the form and runs nothing. A batch's failures stand in their keys' places
  among the rows, headed such as "7 (index 1)". A refusal of the line
  underlines the word at fault and marks its field in the form with the
  tool's message. A result's next steps follow its footer as chips, three
  at first and the rest behind "+N more". A stream that breaks mid-run
  keeps its rows and says that the connection to flightdeck broke.
- The page's command line edits the same run as the form, in both
  directions. It colours flags and positional values, fills the form from
  each finished word, rewrites itself in the form's order when the person
  leaves it, marks a word the tool would refuse with crumbkit's words and a
  one-click fix, drops a pasted `$ ` and tool name, and takes out
  `--json`, `--full`, `--no-input`, `--yes` and `--dry-run` with a note.
- The page previews a destructive command, or one that declares no
  effects, and asks for confirmation in the preview's card, which names the
  verb and the count. Cancel has focus, ⌘↩ never confirms, and a change to
  the composer after the preview disables the confirm button. A run that
  fails because the tool asks for `--yes` opens the same card. Under
  `--read-only`, the page keeps the other commands in the rail, dimmed and
  locked, and says why it cannot run them.
- An `id` cell that an inferred link starts from has a dotted underline
  and "inferred" in its tooltip and accessible name, and fills the linked
  command's form without running it. The IDs chooser of a field that an
  inferred link fills lists the source's rows, each labelled by its other
  compact columns, and still takes a typed value.
- `POST /api/choices` runs the read-only source of a link that the model
  inferred and answers with at most 1,000 of its `id` values. It refuses
  any other source with `flightdeck::run::refused`, shares the run cap,
  and answers 502 with `flightdeck::choices::no_listing` or 504 with
  `flightdeck::choices::time_limit` when the source gives no listing within
  eight seconds.

[Unreleased]: https://github.com/crumbkit/flightdeck/compare/v0.13.0...HEAD
[0.13.0]: https://github.com/crumbkit/flightdeck/compare/v0.12.1...v0.13.0
[0.12.1]: https://github.com/crumbkit/flightdeck/compare/v0.12.0...v0.12.1
[0.12.0]: https://github.com/crumbkit/flightdeck/compare/v0.11.0...v0.12.0
[0.11.0]: https://github.com/crumbkit/flightdeck/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/crumbkit/flightdeck/compare/v0.9.0...v0.10.0
[0.9.0]: https://github.com/crumbkit/flightdeck/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/crumbkit/flightdeck/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/crumbkit/flightdeck/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/crumbkit/flightdeck/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/crumbkit/flightdeck/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/crumbkit/flightdeck/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/crumbkit/flightdeck/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/crumbkit/flightdeck/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/crumbkit/flightdeck/releases/tag/v0.1.0
