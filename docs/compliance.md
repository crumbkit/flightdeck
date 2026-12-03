# The Compliance site

## Fetching the reports

- `flightdeck compliance fetch --config <FILE> --reports <DIR>` downloads
  each repository's newest rules report before the build runs.
- For a repository whose source is `github-artifact`, it runs `gh`, found
  on `PATH`, with the token gh already holds. flightdeck never reads,
  prints or passes a token.
  - It lists the newest 10 finished runs of the source's `workflow` on its
    `branch`, and takes the report from the newest run that holds an
    unexpired artifact named `artifact`. The artifact must hold one file.
  - It passes over a run of a `pull_request` or `pull_request_target`
    event, and over a run whose code came from another repository, such
    as a fork's branch that is also named `main`. Such a run is neither
    the report's run nor the newest run.
  - It refuses a run whose address is not a page under
    `https://github.com/`, and the build reads a record holding such an
    address as `invalid_report`.
  - It writes the report to `<DIR>/<owner>/<repo>.json`, and a
    `flightdeck/compliance-fetch/v1` record to
    `<DIR>/<owner>/<repo>.fetch.json`. The record names the newest run,
    the run the report came from, and the commits on the branch since the
    report's commit, which `gh api .../compare` counts.
  - When no listed run holds the artifact, it writes the record and
    removes any older report, so the build reads no report for it.
  - A failed query of GitHub fails that repository's row and leaves its
    files as they were. While the record is written, the old report waits
    in a `.fetch-*` temporary directory of its own, apart from the
    downloaded artifact, and when the record cannot be written, the fetch
    puts the old report back.
  - A fetch first removes the `.fetch-*` temporary files and directories
    that a killed fetch left in the owner's directory. The config
    therefore refuses a repository whose name starts with `.fetch-`, in
    any case.
- For a `path` source, it copies the file at that path, relative to the
  config's directory, and removes any record beside the report. A `url`
  source fails its row.
- For a `board` source, it runs `board -C <board> rules report --path
  <path>`, through the Board that `FLIGHTDECK_BOARD_PROGRAM` names or
  `board` on `PATH`. `board` is the board's directory, from the config's
  directory, and `path` is the board path, `/` for the board itself when
  left out. `src/spawn/board/report.rs` states the run's limits.
  - A board source with no `board`, or a `path` that does not start with
    `/`, fails the whole config with `flightdeck::compliance::config_invalid`
    and the repository's line, so the build fails too.
  - On success, when the output is a JSON object whose `$type` starts with
    `rules/report/`, it writes the report and a
    `flightdeck/compliance-board-fetch/v1` record beside it with no code
    and `host_digest`, the first 16 hex digits of the SHA-256 of the name
    of the machine it ran on, so the name itself never reaches the reports
    directory. The row reads `reported`. When that record cannot be
    written, the fetch removes any older record, so an earlier refusal
    does not sit beside the new report.
  - On any failure it keeps the older report and writes a
    `flightdeck/compliance-board-fetch/v1` record beside it, with the code
    and the time, and `report_host_digest`, the machine that read the kept
    report, from the record it replaces. A Board that does not start fails the row with
    `flightdeck::compliance::no_board`; a run that times out, prints no
    rules report, or refuses with no `code:` line with
    `flightdeck::compliance::board_failed`; a report over 16 MiB with
    `flightdeck::output::over_budget`; and any other refusal with Board's
    code. When the record cannot be written, it removes the older report,
    so the build reads no report. When the owner's directory cannot be
    written at all, neither can happen: the row fails with both messages
    and the fetch exits 1, but the older report and the record beside it
    stay, so the column keeps reading as it did, current included.
- `--config board:<path>` reads the config from a record in the board that
  `FLIGHTDECK_BOARD` names, or the personal board, such as
  `board:/projects/compliance/compliance.toml`. A `path` or `board` source
  in it is then relative to the directory flightdeck started in, and the
  config is invalid when one is absolute or holds `..`, because a record is
  shared. Only a config record reads `FLIGHTDECK_*` variables for the
  build. A path
  that is not in the board fails with `flightdeck::compliance::no_config`,
  and a Board that does not start with `flightdeck::compliance::no_board`.
- The config may not list both `<owner>/<repo>` and `<owner>/<repo>.fetch`,
  because the report of the second is the record of the first.
- It prints one row per repository, with the failed rows first. A failed
  row makes the command exit with 1. When any source is `github-artifact`
  and `gh` does not start, the command fails with
  `flightdeck::compliance::no_gh` and writes nothing.
- A source may set `every_hours`, how often its controls job runs. The
  pages use it in sentences such as "Its controls job runs daily".
- The build reads each record beside its report:
  - A record whose newest run uploaded no report makes the repository read
    `no_report`. Its cells read `no_report` where the earlier run's report
    held the rule, so the Rules page counts those rules as stale.
  - The document's columns gain `newest_run`, `report_run`,
    `commits_since`, `commits_since_code` and `every_hours`, and each row
    gains the `paths` its rule applies to.
  - `compliance build --rules-branch <NAME>` writes the imposed set's
    branch as `imposed.branch`.
  - `imposed.commit` is the commit `--rules-commit` names, with
    `imposed.commit_from` `flag`. Without the flag it is the
    `board.rules_commit` of the newest readable report, by `generated`,
    that read the config's imposed set (the same `rules_from` and root),
    with `commit_from` `newest_report`; a tie goes to the config's first
    repository. With neither, both are null. Each report on a different
    commit from `imposed.commit` reads `drift.behind: true`; without the
    flag that commit need not be older than the chosen one. The pages add ", the rules commit of the
    newest report" after a commit that `newest_report` gave.
  - A board source's column has `place: "board"` and its `board_path`.
    A board-fetch record with a code gives it `fetch_failure`, with the
    code, the time, and the kept report's time, commit and uncommitted
    flag as `report_generated`, `report_commit` and `report_uncommitted`,
    and its cells read `no_report` where the kept report holds the rule.
    When the record's `host_digest`, or for a refusal its
    `report_host_digest`, is the build's own, the column gets
    `fetched_here`, `mac` or `other`; the build reads the machine's name
    with `uname` on Unix only. The document names a board config in
    `config`.
  - A build with no fetch records writes no `newest_run`, `report_run`,
    `commits_since` or `commits_since_code`. It writes `every_hours`,
    `imposed.branch` and `paths` only when the config, the
    `--rules-branch` flag or a report gives them.

## Reading the reports

- The build reads `rules/report/v3`, which Board main writes and Board
  0.1.10 is the first release to write. Until the owner's board runs Board
  0.1.10, it also reads the `rules/report/v2` that Board 0.1.9 and earlier
  write, and columns of both versions can sit on one page. A v2 report
  reads as Flightdeck 0.5 read it: its cells keep the results and facts it
  gives, v3's lists read empty and 0, and its groups count 0 for v3's
  results. A v2 report measures no pattern rule, so each of its rules but
  a budget, version or zero rule is a written rule. When a v3 report
  beside it puts a pattern rule with the measured rules, the v2 cell's
  measure reads `written`. The v2 reader is removed once the owner's board
  runs Board 0.1.10.
- A `rules/report/v1` report makes the repository's column
  `invalid_report` at the field `$type`, with a message that names the
  type, the Board version the report names, both versions the build reads
  and Board 0.1.10. Any other `$type` makes the column `invalid_report`
  with a message that names `rules/report/v2` and `rules/report/v3`. A
  field of the wrong type does the same, with the field's path in `field`.
- A v3 report gives pattern, doc-tree, exists and contains rules results
  of their own: `matched`, `unlinked`, `missing` and `lacking`. Each reads
  `failing`, and its cell's facts gain the lists behind it: `findings`,
  `over_level`, `too_deep`, `unreached`, `broken_links`, `missing` and
  `lacking`, with how many each left out in `omitted`. A result this build
  does not know reads `not_readable`, and the report still reads, as
  Board's schema asks of a reader.
- A pattern finding keeps its matched text only when the rule's checker
  quotes `pattern`. Board's `match-only` hides only the expression and
  still quotes what matched. Flightdeck drops the matched text of a rule
  that quotes `match-only` or names no quote as its own policy, and keeps
  the file and line, so the page never shows that text.
- A pattern, doc-tree, exists or contains rule from a v3 report that
  reaches a file is a measured rule, whichever column comes first. One
  whose only target is `body` stays a written rule.
- Each row gains its rule's `targets` (`file`, `body`, or `unknown` for a
  value this build does not know), the `judged_by` suite of a written rule,
  and the `owed_by` record of an obligation, with a pull request's `number`
  and `url`. Each cell's facts gain `pins`, every version a version rule
  found, passing or not, with its file and line. Each refusal keeps its
  `severity`. Each group's `counts` gain `matched`, `unlinked`, `missing`
  and `lacking`; a report from a Board before the contains checker gives
  `lacking` as 0.
- A v3 suite's `groups` make it a member of each group it names: the
  suite's row gains those `groups`, and the group's `members` its id. A
  group cell takes the worst state of its rules and suites, so a failing
  suite run makes it failing and a suite with no run stale, and gains
  `suites`, the report's `pass`, `fail` and `no_run` counts for the group.
  A v2 report's suites join no group, and its group cells' `suites` are
  null.
- Two reports can give one rule different `targets`, `judged_by` or
  `owed_by`, such as reports made on different commits of the imposed set.
  The report of the first repository by name decides. Only a report whose
  cells the page draws takes part, so a report from a run older than the
  newest run does not. A null decides like any value, so a later report
  that names a suite or a record raises the warning. The build still
  succeeds, and writes a `flightdeck::compliance::reports_disagree` entry
  in the document's `warnings`, naming the rule, the field and both
  reports. The text output prints each one as a `Warning` line on standard
  error.
- The Compliance page captions a failing v3 cell under its chip: "2
  matches", "missing", "3 unlinked", "1 over level", "1 too deep" or "2
  lacking". A key under the matrix says what each caption it draws means.
  The Failing and Trial lists give the sentence behind it, such as the
  first match's file and line, or a doc and its level's budget. An exists
  rule's sentence names no path, because a v3 report does not name the
  paths it looked for.
- The Rules page captions each rule from these fields: "pins 1.9.8" under
  a current version rule, or "pins 1.9.8 and 2 more" when its repositories
  pin several versions, and no caption when a report's list of pins is
  incomplete, with `omitted.pins` above 0; "applied when a body is
  evaluated" and "a model reads the body against the rubric" under a
  pattern or judged rule whose only target is `body`; "judged by the review
  audit" under a written rule that `/suites/review` judges; and "owed by
  pull request #1460", "owed by a review" or "owed by a decision" under an
  obligation.

## Rules in trial

- A new imposed rule starts in the imposed set's trial folder, and the
  pages list it without counting it, so a rule can warn before it counts.
- The config's `[imposed]` table may name the folder as `trial`. When it
  is left out, the folder is `<root>/imposed/trial`, such as
  `/rules/imposed/trial`. A `trial` that is not a folder under `root` fails
  the build with `flightdeck::compliance::trial_outside_root` and the
  line of the key, and nothing is written.
- An imposed rule whose path is under the folder is a trial row, and the
  document gives it `trial: true`. A repository's own rule at such a path
  is not a trial row.
- The document's `counts`, each column's `counts` and each group's `state`
  leave the trial rows out. The document's `trial_counts` holds what the
  trial rows' cells read. A group with a trial member gives each of its
  cells `trial_counts`, and a cell whose reaching members are all in trial
  reads `absent`.
- A document with no trial row has none of these fields, so it is the
  document a build wrote before trial rows existed.
- The Compliance page of a document with trial rows adds:
  - a note under the headline that says what the trial checks read, with
    a link to the Trial list. When no counted check fails, the headline
    says "No counted check fails in" the repositories with a report;
  - a fifth tile, "In trial, not counted", which keeps only the trial rows
    in the matrix when pressed;
  - an "In trial" heading at the end of the matrix, with each trial row's
    `trial` tag and dashed chips, and a button that shows the written
    trial rules. The heading names each report that names no trial rule,
    neither among its rules nor as a rule that reaches no file, because
    that report was made before the trial rules. A report that read
    another rule set is not named;
  - a Trial list beside the Failing list, failing checks first;
  - the roll-up of each group that holds a trial member, over its counted
    members, with "+1 trial" beside a state and "trial only" where every
    member that reaches the repository is in trial.
- The Rules page and a repository's page tag each trial rule and leave it
  out of their headlines and tiles. A report's drift marks a trial rule it
  lacks as "trial, not counted", and that item does not make the report
  drift. A control's page counts drift the same way.
- The Groups page leaves trial members out of each group's state, its
  counts and its headline. A group whose every member is in trial reads
  "trial only".
- The summary the build prints leaves a trial rule's drift out of each
  repository's drift count.
- To count a rule, move it out of the trial folder in the rules board. The
  next build counts it.

## Groups drawn as one row

- The config's optional `[matrix]` table says how the Compliance page's
  matrix draws groups of rules:
  - `one_row` lists the paths of groups whose members draw as one row,
    such as `["/rules/groups/toolchains"]`, in the order the matrix lists
    them.
  - `written` is `per-rule`, the default, which draws each written rule in
    a row of its own, or `per-group`, which draws each group's written
    rules as one row.
- The build checks the table before it writes anything:
  - A `one_row` group that no report carries, neither in its `groups` nor
    in a rule's `groups`, fails with `flightdeck::compliance::group_unknown`
    and the line that names it. When a configured repository sent a report
    the build cannot read, such as a rules/report/v1 report or one that is
    not JSON, that report may carry the group, so the build writes the page
    and names that report instead.
  - An imposed rule or a suite in two `one_row` groups fails with
    `flightdeck::compliance::group_overlap`, naming it and both groups.
  - Any other `written` word fails with
    `flightdeck::compliance::config_invalid`, naming `[matrix] written`.
- The document gains `joined`, one entry per joined row: the group's path
  and title, `by` (`one_row` or `written`), the matrix section of its first
  member, its members' ids, and one cell per repository. A cell's `state`
  is the worst of its members' states, `reaching` names the members that
  reach the repository, and `deciding` the members whose state it took,
  such as the one member whose result cannot be read. Without `[matrix]`
  the document has no `joined` and is the document of an earlier build.
- Members are the counted imposed rows and the suites whose `groups` name
  the group, as for a group's roll-up. A written group's row holds no
  suite. A repository's own rules and trial rows keep their own rows. A
  rule or suite in a `one_row` group draws only in that row, and `rows`
  still holds each member, so the Rules page and a repository's page are
  unchanged. A cell a suite decides shows the suite's run age, or "no
  run", under its chip.

## The files the build writes

`flightdeck compliance build --out <DIR>` writes two files:

- `compliance.json`: the `flightdeck/compliance/v1` document.
- `compliance.html`: one page that draws that document with no server.

## The page

- The page holds its script, its styles and the document inside the one
  file. It requests no other file, font or image.
- It opens from disk, in a browser tab, and inside a frame whose policy
  allows inline script and style, and `data:` images, and nothing else.
- It has three pages, reached from the top bar and kept in the address
  after `#`:
  - `#/`: the Compliance page. It shows the headline, Add repository,
    Categories, the Rows, Show and Group chips, the count tiles that narrow
    the matrix, the matrix of rules and checks by repository, and the lists
    of failing checks, repositories without a current report and stale
    checks.
  - `#/rules`: the Rules page. It shows each repository's report with its
    run, commit and age, and the rules table with its Kind, Checker, Shown
    and State chips. A stale report's run says how often its controls job
    runs and how old its newest run is. A repository whose newest run
    uploaded no report names that run and its commit.
  - `#/repositories/<name>`: one repository's page. It shows its report,
    the commits on the branch since the report's run, its measured rules, its rules with nothing to measure, its suites, its
    written rules, the detail of the selected rule and a legend.
- A board source's column comes first in the matrix, tinted, with its
  label "this board" and a `board · /` tag. A card at the top of the right
  column names the board's report and the command that writes it. A
  refused fetch gives the column's cells an amber chip and a note under
  the matrix with Board's code and the last report's day and time, such
  as "29 Nov 03:18". The card keeps the kept report's commit after a
  refusal. Its Read row says "on this Mac" when a Mac built the page
  where the report was read, and names no machine otherwise, because a
  later reader cannot see another machine, such as a CI runner. With a
  board column, the headline and the Rules page count places in place of
  repositories, the headline says "this board sent no report" when the
  board's report could not be read, the Rules page heads its reports
  "1 board and 3 repositories", the build's text output counts places
  without a report, and the board's own page says "This board sent no
  report". The Rules page and a repository's page name the report as
  "Report from board · /", and the board's own page gives
  `board rules report --path /` as the command that checks it again.
- Filters, the sort and the selected rule live in the address, so a reload
  or a shared link opens the same view.
- The Compliance page's matrix:
  - heads each column with the repository's name, under one header for its
    organisation with a light line over its columns;
  - draws a joined row with the group's title and its members' short
    names, and shows under each cell's chip the repository's own value: the
    pinned version, a budget's use against its limit, a suite's run age, or
    for a written group how many of its rules reach the repository and how
    many are owed. With two repositories or fewer each member's value is
    listed;
  - opens a panel beside it when a joined row's cell is pressed, listing
    each member that reaches the repository, failing first, with its
    requirement, state and value, then the members that do not reach it.
    A suite member shows its title and the sentence the Failing or Stale
    list gives it, and a suite of another repository is left out of the
    members that do not reach it;
  - lists only the rows that reach two or more shown repositories. Rows ›
    All rules, `?rows=all`, lists every row. With two repositories the
    rows that reach one of them are listed beside the Failing list, and a
    failing check whose row the matrix leaves out says so;
  - says, under the matrix, why a column with no readable report reads "no
    report" in each cell, with the code and field of an unreadable report
    and the message of a report older than `rules/report/v3`.
- Add repository lists the config's repositories that are not on the page,
  with each report's age and commit. A column header's menu removes its
  column. Categories hides or shows the measured rules, the suites, the
  written rules and the trial rows, and each hidden one keeps a line in the
  matrix with its row count and Show. Reset shows every repository and
  category. The headline, the tiles and the lists count only the shown
  repositories, in every category. Under `written = "per-group"` the
  fourth tile counts the written rules' cells in the shown repositories in
  place of No report.
- At phone width the controls stack and are 44 px tall, the tiles go to two
  columns without their chips, and the matrix drops its Checker column and
  the members' names and shows one value per cell.
- The page keeps the removed repositories and hidden categories in its
  address, as `#/?removed=owner%2Fa,owner%2Fb&hidden=suites,written`, so a
  reload, a bookmark or a link keeps them in every browser. It also keeps
  them in the browser's `localStorage`, under
  `flightdeck.compliance.view.<imposed set name>`, as
  `{"v":1,"removed":[...],"hidden":[...]}`, for a visit that opens the page
  with no view in its address; the page then writes the stored view into
  the address. A view in the address wins over the stored one, and the
  page stores it. An address view with a key given twice, an encoding that
  does not decode, an empty name or an unknown category is ignored whole,
  as is a stored value that fails its shape. A removed repository the
  config no longer lists is dropped, and a repository the config adds later
  shows. A browser that refuses storage, such as a private window or a
  Flare share's frame, keeps the choices in the address only, and the page
  says "Not kept: this browser does not let the page store it".
- The page follows the system's light or dark appearance.
- Links to the build run and to each report's GitHub Actions run open in
  a new tab. The page itself makes no request for them.
- When the document is missing or does not match the schema, the page draws
  one line: `flightdeck::compliance::<code>: <message>`. The codes are
  `no_document`, `invalid_document` and `source_failed`.

## Building it

- The page's source is `ui/compliance.html` and `ui/src/compliance-site/`.
- `pnpm run build` in `ui/` writes `ui/dist/compliance.html`, which the
  binary embeds. Its words and views come from
  `@crumbkit/flightdeck-headless` and `@crumbkit/flightdeck-react`
  ([packages.md](packages.md)).
- `compliance build --out` puts the document in the embedded page, in a
  `<script type="application/json" id="compliance-document">` element, with
  every `<` written as `\u003c`.
- When the embedded page has no marker for the document, the command fails
  with `flightdeck::compliance::no_page` after it writes `compliance.json`.
- With `--json`, the printed document's `site` names both files, the page's
  size and the codes of any warnings about the page.

## Size

- Flare, the host that shares one HTML file, takes a file up to 4 MiB.
- When `compliance.html` is over 4 MiB, the command reports the warning
  `flightdeck::compliance::over_flare_cap` in its text output's note and in
  `site.warnings`, and the warning leaves the exit code at 0.
- flightdeck prints at most 1 MiB on standard output. A document too large
  to print, which every document in a page over 4 MiB is in `--json`, fails
  with `flightdeck::output::over_budget` after both files are written, and
  no warning is printed.
  Publish that page as a workflow artifact only.
- The empty page is held under 115 kB brotli by the `compliance page`
  budget in `ui/package.json`.
