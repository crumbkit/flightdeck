// The sample document the Compliance site's tests draw: the repositories,
// rules and suites of the signed artboards 52, 54 and 55, as a compliance
// build would write them.
import {
  type Cell,
  type ComplianceDocument,
  parseDocument,
  type Row,
  type RuleFacts,
} from "@crumbkit/flightdeck-headless/document";
import {
  withBoardColumn,
  withEmptyBoard,
  withFailedBoardFetch,
  withPassing,
  withTrial,
} from "../../../headless/src/testDocuments.ts";
import sample from "./sample.json" with { type: "json" };

/** The sample as compliance.json holds it. */
export const sampleJson: unknown = sample;

/** Returns a fresh copy of the sample, parsed. */
export function sampleDocument(): ComplianceDocument {
  return parseDocument(structuredClone(sample));
}

/** The code of the per-rule refusal in `refusedSampleJson`. */
export const REFUSAL_CODE = "board::rules::checker_failed";

/**
 * Returns the sample with what a build writes when a report goes wrong: a
 * ninth column, legacy-cron, whose report the build refused as invalid; a
 * refusal of one rule in data-pipeline's report; and a rule whose checker
 * this build does not know, `regex`.
 */
export function refusedSampleJson(): unknown {
  const json: {
    data: {
      reports: { invalid_report: number };
      repositories: Record<string, unknown>[];
      rows: {
        id: string;
        checker: Record<string, unknown> | null;
        cells: Record<string, unknown>[];
      }[];
    };
  } = JSON.parse(JSON.stringify(sample));
  const data = json.data;
  const template = data.repositories.find((column) => column.name === "mobile-app");
  data.repositories.push({
    ...template,
    name: "legacy-cron",
    group: null,
    report: "invalid_report",
    code: "flightdeck::compliance::invalid_report",
    field: "rules[0].result",
    message: "unknown variant `sideways`",
    newest_run: null,
    report_run: null,
    commits_since: null,
  });
  data.reports.invalid_report += 1;
  for (const row of data.rows) {
    row.cells.push({
      repository: "legacy-cron",
      state: "not_readable",
      code: "flightdeck::compliance::invalid_report",
      result: null,
      facts: null,
      run: null,
      age_s: null,
    });
  }
  const fileSize = data.rows.find((row) => row.id === "/rules/python/file-size");
  const refused = fileSize?.cells.find((cell) => cell.repository === "data-pipeline");
  if (refused !== undefined) {
    refused.state = "not_readable";
    refused.code = REFUSAL_CODE;
    refused.result = "unreadable";
  }
  const pipeline = data.repositories.find((column) => column.name === "data-pipeline");
  if (pipeline !== undefined) {
    pipeline.refused = [
      {
        code: REFUSAL_CODE,
        rules: ["/rules/python/file-size"],
        message: "the checker could not read src/",
        severity: "refusal",
      },
    ];
  }
  const changelog = data.rows.find((row) => row.id === "/rules/docs/changelog-entry");
  if (changelog !== undefined) changelog.checker = { check: "regex" };
  return json;
}

/** The rules `trialSampleJson` puts in trial: every rule the sample fails or holds stale, and one written rule. */
const TRIAL_RULES = [
  "/rules/agents/context-budget",
  "/rules/python/file-size",
  "/rules/toolchains/node",
  "/rules/payments/v1-signer",
  "/rules/db/down-step",
] as const;

/** The group of `trialSampleJson`, whose members are the trial rules and one counted rule. */
const TRIAL_GROUP = "/rules/groups/goals";

/**
 * Returns the sample as a build writes it with the rules of TRIAL_RULES under
 * the trial folder (artboard 60): their cells leave every count for the
 * document's trial counts, data-pipeline's audit passes so that no counted
 * check fails, and one group holds the trial rules and the Python pin. The
 * report of `older`, when it is named, was read before the trial rules, so
 * the trial rules are absent from its column.
 */
function trialSampleDocument(older: string | null = null): ComplianceDocument {
  const parsed = withPassing(
    "data-pipeline",
    "/suites/data-pipeline-python-standard",
    sampleDocument(),
  );
  const members = [...TRIAL_RULES, "/rules/toolchains/python"].sort();
  const trial: readonly string[] = TRIAL_RULES;
  const at = parsed.repositories.findIndex((column) => column.name === older);
  return withTrial(TRIAL_RULES, {
    ...parsed,
    rows: parsed.rows.map((row) => ({
      ...row,
      groups: members.includes(row.id) ? [TRIAL_GROUP] : row.groups,
      cells:
        trial.includes(row.id) && at >= 0
          ? row.cells.map((cell, index) =>
              index === at ? { ...cell, state: "absent" as const } : cell,
            )
          : row.cells,
    })),
    groups: [
      {
        id: TRIAL_GROUP,
        title: "Goals set on 28 and 29 November",
        members,
        cells: parsed.repositories.map((column) => ({
          repository: column.name,
          state: "absent" as const,
          counts: null,
          suites: null,
        })),
      },
    ],
  });
}

/** Returns trialSampleDocument as compliance.json holds it (artboard 60). */
export function trialSampleJson(): unknown {
  return { schema: sample.schema, failures: sample.failures, data: trialSampleDocument() };
}

/** The repository whose report `olderTrialSampleJson` dates from before the trial rules. */
export const OLDER_REPOSITORY = "web-portal";

/**
 * Returns the trial sample with OLDER_REPOSITORY's report read before the
 * trial rules, so its trial cells are absent (artboard 62). mobile-app sends
 * no report, so its trial cells read "no report".
 */
export function olderTrialSampleJson(): unknown {
  return {
    schema: sample.schema,
    failures: sample.failures,
    data: trialSampleDocument(OLDER_REPOSITORY),
  };
}

/** The column the board samples draw as the board's own (artboards 63 to 65), which is not the document's first. */
export const BOARD_COLUMN = "billing-worker";

/** The config record the board samples' build read. */
export const BOARD_CONFIG = "/projects/compliance/compliance.toml";

/** Returns `data` as compliance.json holds it, with the config record the build read. */
export function boardJson(data: ComplianceDocument): unknown {
  return {
    schema: sample.schema,
    failures: sample.failures,
    data: { ...data, config: BOARD_CONFIG },
  };
}

/** Returns the sample with BOARD_COLUMN read from the board itself on the Mac that built it (artboard 63). */
export function boardSampleJson(): unknown {
  const document = withBoardColumn(BOARD_COLUMN, sampleDocument());
  return boardJson({
    ...document,
    repositories: document.repositories.map((column) =>
      column.name === BOARD_COLUMN ? { ...column, fetched_here: "mac" as const } : column,
    ),
  });
}

/** Returns the sample with BOARD_COLUMN a board that no rule or suite reaches (artboard 64). */
export function emptyBoardSampleJson(): unknown {
  return boardJson(withEmptyBoard(BOARD_COLUMN, sampleDocument()));
}

/** Returns the sample with BOARD_COLUMN a board whose newest report Board refused (artboard 65). */
export function failedBoardSampleJson(): unknown {
  return boardJson(withFailedBoardFetch(BOARD_COLUMN, sampleDocument()));
}

/** The facts of a v3 cell that found nothing. */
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

/**
 * Returns a measured imposed rule that `rules/report/v3` reports, current in
 * every repository of `document` but those `failing` names, which fail with
 * their result and facts.
 */
function v3Row(
  document: ComplianceDocument,
  rule: Pick<Row, "id" | "requirement" | "checker">,
  failing: Readonly<Record<string, readonly [Cell["result"], Partial<RuleFacts>]>>,
): Row {
  return {
    ...rule,
    section: "measured",
    source: "imposed",
    purpose: null,
    kind: "standing",
    show: "failing",
    groups: [],
    cases: null,
    targets: ["file"],
    cells: document.repositories.map((column) => {
      const failed = failing[column.name];
      return {
        repository: column.name,
        state: failed === undefined ? "current" : "failing",
        code: null,
        result: failed === undefined ? "within" : failed[0],
        facts: { ...NO_FACTS, ...failed?.[1] },
        run: null,
        age_s: null,
      };
    }),
  };
}

/** The rules of `v3SampleJson` that it puts in trial, as artboard 72 does. */
const V3_TRIAL = ["/rules/docs/line-citations", "/rules/docs/reference", "/rules/docs/tree"];

/**
 * Returns the sample with the rows artboard 72 draws: a counted pattern rule
 * that quotes match-only with one match, and, in trial, a pattern rule that
 * quotes its matches, an exists rule with a missing file and a doc-tree rule
 * with docs too deep, over their level and unlinked.
 */
export function v3SampleJson(): unknown {
  const document = sampleDocument();
  const rows = [
    v3Row(
      document,
      {
        id: "/rules/privacy/added-lines",
        requirement: "Added lines do not name the owner",
        checker: { check: "pattern", file: "/patterns/owner.txt", quote: "match-only" },
      },
      {
        "data-pipeline": [
          "matched",
          { findings: [{ file: "/src/pages.rs", line: 12, text: null }] },
        ],
      },
    ),
    v3Row(
      document,
      {
        id: "/rules/docs/line-citations",
        requirement: "A doc cites code by path, never by line number",
        checker: { check: "pattern", file: "/patterns/line-citations.txt", quote: "pattern" },
      },
      {
        "infra-terraform": [
          "matched",
          {
            findings: [
              { file: "/docs/architecture.md", line: 41, text: "src/main.rs:273" },
              { file: "/docs/sync.md", line: 9, text: "src/sync.rs:12" },
            ],
          },
        ],
      },
    ),
    v3Row(
      document,
      {
        id: "/rules/docs/reference",
        requirement: "A command reference is generated from code",
        checker: { check: "exists" },
      },
      { "billing-worker": ["missing", { missing: ["billing-worker"] }] },
    ),
    v3Row(
      document,
      {
        id: "/rules/docs/tree",
        requirement: "The docs are a tree within their level budgets",
        checker: { check: "tree", unit: "words", levels: [400, 800, 1600, 3200], links: true },
      },
      {
        "payments-api": [
          "over",
          { too_deep: [{ file: "/docs/architecture/performance/warm/decisions.md", level: 5 }] },
        ],
        "billing-worker": [
          "over",
          { over_level: [{ file: "/docs/architecture.md", level: 2, used: 912, max: 800 }] },
        ],
        "identity-service": [
          "over",
          { over_level: [{ file: "/docs/architecture.md", level: 2, used: 840, max: 800 }] },
        ],
        "infra-terraform": [
          "unlinked",
          { unreached: ["/docs/README.md", "/docs/a.md", "/docs/b.md"] },
        ],
      },
    ),
  ];
  const data = withTrial(V3_TRIAL, { ...document, rows: [...document.rows, ...rows] });
  return { schema: sample.schema, failures: sample.failures, data };
}
