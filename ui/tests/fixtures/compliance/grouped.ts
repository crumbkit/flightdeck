// The grouped sample the Compliance page's grouped-matrix tests draw: the
// seven crumbkit tools of signed artboard 66 and the nine other repositories
// its config lists, with Toolchains and Documentation budgets drawn as one
// row each and the written rules one row per group, as a compliance build
// with `[matrix] one_row` and `written = "per-group"` writes them.
import type {
  Cell,
  ComplianceDocument,
  RepositoryColumn,
  Row,
  RuleFacts,
} from "@crumbkit/flightdeck-headless/document";
import { withJoined, withTrial } from "../../../headless/src/testDocuments.ts";
import sample from "./sample.json" with { type: "json" };
import { sampleDocument } from "./sample.ts";

/** The seven tools artboard 66 shows, in its order. */
export const SHOWN = [
  "board",
  "flightdeck",
  "crumbkit",
  "deadband",
  "multiverse",
  "starmap",
  "flare",
] as const;

/** The nine other repositories the config lists, which artboard 67 offers to add. */
export const OTHERS = [
  "jumpgate",
  "crumbkit-go",
  "crumbkit-ui",
  "rust-standards",
  "typescript-standards",
  "service-contracts",
  "crumbkit-hq",
  "board-app",
  "homebrew-tap",
] as const;

/** The imposed set's name, which the stored view's key names. */
export const GROUPED_SET = "crumbverse";

const TOOLCHAINS = "/rules/groups/toolchains";
const BUDGETS = "/rules/groups/documentation-budgets";

/** The written group that artboard 76's config also draws as one row, with the review suites in it. */
const TESTS_AND_REVIEWS = "/rules/groups/tests-and-reviews";

/** The facts of a cell that found nothing. */
const NO_FACTS: RuleFacts = {
  used: null,
  max: null,
  files: [],
  over: [],
  behind: [],
  pins: [],
  findings: [],
  over_level: [],
  too_deep: [],
  unreached: [],
  broken_links: [],
  missing: [],
  lacking: [],
  omitted: {
    files: 0,
    over: 0,
    behind: 0,
    pins: 0,
    findings: 0,
    over_level: 0,
    too_deep: 0,
    unreached: 0,
    broken_links: 0,
    lacking: 0,
  },
  zero: null,
};

/** The days in seconds. */
const DAY = 86_400;

/** A cell that does not reach `repository`. */
function absent(repository: string): Cell {
  return {
    repository,
    state: "absent",
    code: null,
    result: null,
    facts: null,
    run: null,
    age_s: null,
  };
}

/** What one repository's cell of a row is, by its short name; a name left out is absent. */
type Cells = Readonly<Record<string, Omit<Cell, "repository">>>;

/** A rule row over `names`, with `cells` by short name. */
function rule(
  names: readonly string[],
  fields: Pick<Row, "id" | "requirement" | "checker" | "section" | "groups"> &
    Partial<Pick<Row, "kind">>,
  cells: Cells,
): Row {
  return {
    source: "imposed",
    purpose: null,
    kind: "standing",
    show: "failing",
    cases: null,
    targets: ["file"],
    ...fields,
    cells: names.map((name) => {
      const own = cells[name.split("/")[1] ?? name];
      return own === undefined ? absent(name) : { repository: name, ...own };
    }),
  };
}

/** A version rule's current cell that pins `found`. */
function pinned(found: string, file: string): Omit<Cell, "repository"> {
  return {
    state: "current",
    code: null,
    result: "within",
    facts: { ...NO_FACTS, files: [file], pins: [{ file, line: 1, found }] },
    run: null,
    age_s: null,
  };
}

/** A budget's cell that uses `used` of `max` in `file`. */
function budget(used: number, max: number, file: string): Omit<Cell, "repository"> {
  const over = used > max;
  return {
    state: over ? "failing" : "current",
    code: null,
    result: over ? "over" : "within",
    facts: { ...NO_FACTS, used, max, files: [file] },
    run: null,
    age_s: null,
  };
}

/** A suite's cell: failing or stale with a run `days` old, or stale with no run. */
function suite(state: "failing" | "stale", days: number | null): Omit<Cell, "repository"> {
  return {
    state,
    code: null,
    result: null,
    facts: null,
    run:
      days === null
        ? null
        : {
            id: "/suites/review/runs/1",
            finished: "2026-11-20T05:00:00Z",
            commit: "5c02e7b3ca2dfaa72b954d85c59635e32bacdf17",
            outcome: state === "failing" ? "fail" : "pass",
            failed: state === "failing" ? [{ case: "boundary-typing", note: null }] : [],
            commits_since: null,
            commits_since_code: null,
          },
    age_s: days === null ? null : days * DAY,
  };
}

/** A written rule's cell. */
const WRITTEN: Omit<Cell, "repository"> = {
  state: "written",
  code: null,
  result: "written",
  facts: NO_FACTS,
  run: null,
  age_s: null,
};

/** Each written group of artboard 66: its path, title, members and how many reach each tool. */
const WRITTEN_GROUPS: readonly {
  readonly group: string;
  readonly title: string;
  readonly members: readonly string[];
  readonly reach: Readonly<Record<string, number>>;
  readonly obligation?: boolean;
}[] = [
  {
    group: "/rules/groups/publication",
    title: "Publication boundaries",
    members: [
      "no-owner-name-in-diff",
      "no-owner-name-in-text",
      "no-other-projects-in-diff",
      "no-other-projects-in-text",
      "personal-email-on-commits",
      "confidentiality-scan",
      "scrub-before-public",
    ],
    reach: {
      board: 5,
      flightdeck: 6,
      crumbkit: 6,
      deadband: 5,
      multiverse: 6,
      starmap: 6,
      flare: 5,
    },
  },
  {
    group: "/rules/groups/rust-code",
    title: "Rust code",
    members: ["module-lines", "rust-7", "rust-10", "standards-profiles", "rust-4"],
    reach: { board: 1, crumbkit: 2, deadband: 1, flare: 4 },
  },
  {
    group: "/rules/groups/command-line-output",
    title: "Command-line output",
    members: ["output-2", "output-3", "api-1", "cli-uses-crumbkit", "output-5"],
    reach: { crumbkit: 4, flare: 3 },
  },
  {
    group: "/rules/groups/tests-and-reviews",
    title: "Tests and reviews",
    members: ["tests-first", "record-paths", "full-audit"],
    reach: { board: 1, deadband: 1, flare: 2 },
  },
  {
    group: "/rules/groups/lifecycle",
    title: "Lifecycle",
    members: ["board/lifecycle-paths", "deadband/lifecycle-paths", "multiverse/lifecycle-paths"],
    reach: { board: 1, deadband: 1, multiverse: 1 },
  },
  {
    group: "/rules/groups/owed",
    title: "Owed obligations",
    members: ["owed-1", "owed-2", "owed-3", "owed-4", "owed-5", "owed-6"],
    reach: { board: 3, deadband: 2 },
    obligation: true,
  },
  {
    group: "/rules/groups/dependencies",
    title: "Dependencies",
    members: ["deadband/deps-need-eval", "hangar/deps-need-eval", "board/deps-need-eval"],
    reach: { deadband: 1, flare: 1 },
  },
  {
    group: "/rules/groups/job-control",
    title: "Job control",
    members: ["never-kill", "one-signaller", "fail-open", "overhead"],
    reach: { deadband: 4 },
  },
];

/** Tests and reviews' members as artboard 77's group panel names them. */
const PANEL_MEMBERS = ["tests-first", "board/record-paths", "hangar/full-audit-before-release"];

/** The rules artboard 66 puts in trial, which fail in three tools. */
const TRIAL = [
  "/rules/imposed/trial/docs-depth-cap",
  "/rules/imposed/trial/docs-map",
  "/rules/imposed/trial/docs-node-ceiling",
];

/** Returns the column of `name` from the sample's first column, with a report 4 minutes old. */
function column(template: RepositoryColumn, name: string): RepositoryColumn {
  return {
    ...template,
    name,
    group: null,
    age_s: 240,
    commit: "7f8909f0c2b6a1d3e4f5a6b7c8d9e0f1a2b3c4d5",
    newest_run: null,
    report_run: null,
    commits_since: null,
    source_run: null,
  };
}

/**
 * Returns the grouped sample over `shortNames`, every one of them a crumbkit
 * repository. With `reviews`, the build of artboard 76: the group record
 * Tests and reviews also names the review suites, and the config draws it as
 * one row. With `panel`, the members of artboard 77: its group panel names
 * two of Tests and reviews' rules by their path in another repository's
 * set, where artboard 76's ids line names them by their short ids.
 */
export function groupedDocument(
  shortNames: readonly string[] = [...SHOWN, ...OTHERS],
  { reviews = false, panel = false }: { readonly reviews?: boolean; readonly panel?: boolean } = {},
): ComplianceDocument {
  const base = sampleDocument();
  const template = base.repositories[0];
  if (template === undefined) throw new Error("the sample has no column");
  const names = shortNames.map((name) => `crumbkit/${name}`);
  const rust = Object.fromEntries(
    shortNames.map((name) => [name, pinned("1.100.0", "/rust-toolchain.toml")]),
  );
  const rows: Row[] = [
    rule(
      names,
      {
        id: "/rules/toolchains/rust",
        requirement: "Every app pins the latest stable Rust release",
        checker: { check: "version", at_least: "1.100.0" },
        section: "measured",
        groups: [TOOLCHAINS],
      },
      rust,
    ),
    rule(
      names,
      {
        id: "/rules/toolchains/node",
        requirement: "Every app pins the latest Node LTS release",
        checker: { check: "version", at_least: "26.13.0" },
        section: "measured",
        groups: [TOOLCHAINS],
      },
      { flare: pinned("26.13.0", "/.node-version") },
    ),
    ...["go", "python", "ruby", "node-version-file", "python-version-file"].map((tool) =>
      rule(
        names,
        {
          id: `/rules/toolchains/${tool}`,
          requirement: `Every app pins the latest ${tool}`,
          checker: { check: "version", at_least: "1.0.0" },
          section: "measured",
          groups: [TOOLCHAINS],
        },
        {},
      ),
    ),
    rule(
      names,
      {
        id: "/rules/standards/agents-md",
        requirement:
          "An AGENTS.md has at most 200 words and holds only what no tool or other document tells an agent.",
        checker: { check: "budget", max: 200, unit: "words" },
        section: "measured",
        groups: [BUDGETS],
      },
      {
        crumbkit: budget(198, 200, "/AGENTS.md"),
        deadband: budget(191, 200, "/AGENTS.md"),
        flare: budget(256, 200, "/AGENTS.md"),
      },
    ),
    rule(
      names,
      {
        id: "/rules/standards/readme",
        requirement:
          "A README.md outside docs/ has at most 650 words, counted over the whole file.",
        checker: { check: "budget", max: 650, unit: "words" },
        section: "measured",
        groups: [BUDGETS],
      },
      { flare: budget(546, 650, "/README.md") },
    ),
    ...["/rules/board-app/docs-tree", "/rules/handoff/lead-handoff-budget"].map((id) =>
      rule(
        names,
        {
          id,
          requirement: "A document stays within its word budget.",
          checker: { check: "budget", max: 8000, unit: "words" },
          section: "measured",
          groups: [BUDGETS],
        },
        {},
      ),
    ),
    ...(
      [
        [
          "review",
          {
            board: null,
            flightdeck: null,
            crumbkit: 14,
            deadband: 18,
            multiverse: 13,
            starmap: null,
          },
        ],
        ["base", { board: 5, flightdeck: 5 }],
        ["app", { board: 5, flightdeck: 5 }],
        ["embedded", { board: 5, flightdeck: 5 }],
      ] as const
    ).flatMap(([kind, ages]) =>
      Object.entries(ages).map(
        ([tool, days]): Row => ({
          id: `/suites/${tool}-${kind}`,
          section: "suite",
          source: null,
          requirement: null,
          purpose: null,
          kind: null,
          show: null,
          checker: null,
          groups: reviews && kind === "review" ? [TESTS_AND_REVIEWS] : [],
          cases: 12,
          cells: names.map((name) =>
            name === `crumbkit/${tool}`
              ? { repository: name, ...suite(days === null ? "stale" : "failing", days) }
              : absent(name),
          ),
        }),
      ),
    ),
    ...WRITTEN_GROUPS.flatMap((group) =>
      (panel && group.group === TESTS_AND_REVIEWS ? PANEL_MEMBERS : group.members).map(
        (member, at) =>
          rule(
            names,
            {
              id: `/rules/${member.includes("/") ? member : `standards/${member}`}`,
              requirement: `The ${member.replaceAll("-", " ")} rule holds.`,
              checker: null,
              section: "written",
              groups: [group.group],
              kind: group.obligation === true ? "obligation" : "standing",
            },
            Object.fromEntries(
              Object.entries(group.reach)
                .filter(([, count]) => at < count)
                .map(([tool]) => [tool, WRITTEN]),
            ),
          ),
      ),
    ),
    ...TRIAL.map((id) =>
      rule(
        names,
        {
          id,
          requirement: "A docs tree keeps within its budget.",
          checker: { check: "budget", max: 3200, unit: "words" },
          section: "measured",
          groups: [],
        },
        {
          board: budget(9572, 3200, "/docs/architecture.md"),
          flightdeck: budget(3400, 3200, "/docs/compliance.md"),
          crumbkit: budget(3100, 3200, "/docs/guide.md"),
        },
      ),
    ),
  ];
  // The trial rules reach only board, flightdeck and crumbkit; every other
  // report read them and they did not reach it, so none reads as older.
  const repositories = names.map((name) => {
    const own = column(template, name);
    return own.drift === null
      ? own
      : {
          ...own,
          drift: {
            ...own.drift,
            not_reached: TRIAL.filter(() => !/\/(board|flightdeck|crumbkit)$/.test(name)),
          },
        };
  });
  const document: ComplianceDocument = {
    ...base,
    title: "Compliance",
    imposed: { ...base.imposed, name: GROUPED_SET, from: "owner/crumbverse-controls" },
    repositories,
    rows,
    groups: [],
  };
  return withJoined(
    [
      { group: TOOLCHAINS, title: "Toolchains", by: "one_row" },
      { group: BUDGETS, title: "Documentation budgets", by: "one_row" },
      ...(reviews
        ? [{ group: TESTS_AND_REVIEWS, title: "Tests and reviews", by: "one_row" as const }]
        : []),
      ...WRITTEN_GROUPS.filter((each) => !reviews || each.group !== TESTS_AND_REVIEWS).map(
        (each) => ({
          group: each.group,
          title: each.title,
          by: "written" as const,
        }),
      ),
    ],
    withTrial(TRIAL, document),
  );
}

/** The grouped sample as compliance.json holds it, over `shortNames`. */
export function groupedSampleJson(shortNames?: readonly string[]): unknown {
  return { schema: sample.schema, failures: sample.failures, data: groupedDocument(shortNames) };
}

/** The grouped sample of artboards 76 and 77, with the review suites in Tests and reviews, drawn as one row. */
export function reviewsSampleJson(): unknown {
  return {
    schema: sample.schema,
    failures: sample.failures,
    data: groupedDocument(undefined, { reviews: true }),
  };
}

/** The grouped sample of artboard 77: artboard 76's, with the members its group panel names. */
export function panelSampleJson(): unknown {
  return {
    schema: sample.schema,
    failures: sample.failures,
    data: groupedDocument(undefined, { reviews: true, panel: true }),
  };
}

/**
 * The grouped sample of artboard 75, built without `--rules-commit`: the
 * newest report named the imposed commit, and crumbkit/starmap's report
 * read an older one.
 */
export function newestCommitSampleJson(): unknown {
  const document = groupedDocument();
  return {
    schema: sample.schema,
    failures: sample.failures,
    data: {
      ...document,
      imposed: { ...document.imposed, commit_from: "newest_report" },
      repositories: document.repositories.map((column) =>
        column.name === "crumbkit/starmap" && column.drift !== null
          ? {
              ...column,
              rules_commit: "9a41c07d3e5b6f7a8b9c0d1e2f3a4b5c6d7e8f90",
              drift: { ...column.drift, behind: true },
            }
          : column,
      ),
    },
  };
}

/**
 * Returns the grouped sample of artboard 74: crumbkit/multiverse's python
 * toolchain result cannot be read, and crumbkit/service-contracts's newest
 * report cannot be read at `rows[4].result`.
 */
export function degradedSampleJson(): unknown {
  const shortNames = ["multiverse", "flare", "service-contracts"];
  const document = groupedDocument(shortNames);
  const index = 2;
  const code = "flightdeck::compliance::invalid_report";
  const repositories = document.repositories.map((each, at) =>
    at === index
      ? {
          ...each,
          report: "invalid_report" as const,
          code,
          field: "rows[4].result",
          message: "unknown variant `sideways`",
          generated: null,
          age_s: null,
          drift: null,
          commit: null,
        }
      : each,
  );
  const rows = document.rows.map((row) => ({
    ...row,
    cells: row.cells.map((cell, at) => {
      if (at === index) {
        return { ...cell, state: "not_readable" as const, code, result: null, facts: null };
      }
      if (at === 0 && row.id === "/rules/toolchains/python") {
        return {
          ...cell,
          state: "not_readable" as const,
          code: "board::rules::capture_failed",
          result: "unreadable" as const,
          facts: NO_FACTS,
        };
      }
      return cell;
    }),
  }));
  const plain = { ...document, repositories, rows, joined: [] };
  const joined = withJoined(
    (document.joined ?? []).map((each) => ({ group: each.group, title: each.title, by: each.by })),
    plain,
  );
  return { schema: sample.schema, failures: sample.failures, data: joined };
}
