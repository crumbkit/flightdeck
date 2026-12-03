// Documents the tests build from the compliance build's fixture, each a
// fresh copy, with the changes a test needs and the counts recomputed as the
// build computes them.
import fixture from "../../../tests/fixtures/compliance/compliance.json" with { type: "json" };
import {
  type BranchRun,
  CELL_STATES_WORST_FIRST,
  type CellState,
  type ComplianceDocument,
  parseDocument,
  type RepositoryColumn,
  type Row,
  type RuleFacts,
} from "./document.ts";

/** Returns a fresh copy of the fixture, parsed. */
export function fixtureDocument(): ComplianceDocument {
  return parseDocument(fixture);
}

const DAY = 86_400;

/** Recounts the document's and each column's cells, as the build does. */
function recount(document: ComplianceDocument): ComplianceDocument {
  const zero = (): Record<CellState, number> => ({
    failing: 0,
    stale: 0,
    not_readable: 0,
    current: 0,
    written: 0,
    absent: 0,
  });
  const total = zero();
  const trial = zero();
  const repositories = document.repositories.map((column, index) => {
    const counts = zero();
    for (const row of document.rows) {
      const cell = row.cells[index];
      if (cell === undefined) continue;
      if (row.trial === true) {
        trial[cell.state] += 1;
        continue;
      }
      counts[cell.state] += 1;
      total[cell.state] += 1;
    }
    return { ...column, counts };
  });
  const reports = { current: 0, stale: 0, no_report: 0, invalid_report: 0 };
  for (const column of repositories) reports[column.report] += 1;
  const { trial_counts: _, ...rest } = document;
  const trialCounts = document.rows.some((row) => row.trial === true)
    ? { trial_counts: trial }
    : {};
  return { ...rest, ...trialCounts, counts: total, reports, repositories };
}

/**
 * Returns `document`, the fixture by default, with each imposed rule in
 * `rules` in trial, recounted as the build counts it: its cells leave every
 * count, each group with a trial member rolls up its other members alone,
 * and each such group's cells carry the trial members' counts.
 */
export function withTrial(
  rules: readonly string[],
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const rows = document.rows.map((row) =>
    rules.includes(row.id) && row.source === "imposed" ? { ...row, trial: true } : row,
  );
  const byId = new Map(rows.filter((row) => row.source === "imposed").map((row) => [row.id, row]));
  const groups = document.groups.map((group) => {
    const members = group.members.flatMap((member) => {
      const row = byId.get(member);
      return row === undefined ? [] : [row];
    });
    if (!members.some((row) => row.trial === true)) return group;
    return {
      ...group,
      cells: group.cells.map((cell, index) => {
        const counted = members
          .filter((row) => row.trial !== true)
          .map((row) => row.cells[index]?.state ?? "absent");
        const ranks = counted.map((state) => CELL_STATES_WORST_FIRST.indexOf(state));
        const state = CELL_STATES_WORST_FIRST[Math.min(5, ...ranks)] ?? "absent";
        const trial: Record<CellState, number> = {
          failing: 0,
          stale: 0,
          not_readable: 0,
          current: 0,
          written: 0,
          absent: 0,
        };
        for (const row of members.filter((each) => each.trial === true)) {
          trial[row.cells[index]?.state ?? "absent"] += 1;
        }
        return { ...cell, state, trial_counts: trial };
      }),
    };
  });
  return recount({ ...document, rows, groups });
}

/** Returns the fixture with `name`'s report `days` old, so its current rule cells read stale. */
export function withStaleReport(
  name: string,
  days: number,
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const index = document.repositories.findIndex((column) => column.name === name);
  const repositories = document.repositories.map((column, at) =>
    at === index ? { ...column, report: "stale" as const, age_s: days * DAY + 60 } : column,
  );
  const rows = document.rows.map((row) => ({
    ...row,
    cells: row.cells.map((cell, at) =>
      at === index && row.section !== "suite" && cell.state === "current"
        ? { ...cell, state: "stale" as const }
        : cell,
    ),
  }));
  return recount({ ...document, repositories, rows });
}

/** Returns the fixture with `repository`'s cell of the suite `suite` stale with no run. */
export function withSuiteWithoutRun(suite: string, repository: string): ComplianceDocument {
  const document = fixtureDocument();
  const rows = document.rows.map((row) =>
    row.id === suite
      ? {
          ...row,
          cells: row.cells.map((cell) =>
            cell.repository === repository
              ? { ...cell, state: "stale" as const, run: null, age_s: null }
              : cell,
          ),
        }
      : row,
  );
  return recount({ ...document, rows });
}

/** Returns the fixture with `repository`'s report invalid at `field`. */
export function withInvalidReport(repository: string, field: string): ComplianceDocument {
  const document = fixtureDocument();
  const index = document.repositories.findIndex((column) => column.name === repository);
  const code = "flightdeck::compliance::invalid_report";
  const repositories = document.repositories.map((column, at) =>
    at === index
      ? {
          ...column,
          report: "invalid_report" as const,
          code,
          field,
          message: "unknown variant",
          generated: null,
          age_s: null,
          drift: null,
          source_run: null,
        }
      : column,
  );
  const rows = document.rows.map((row) => ({
    ...row,
    cells: row.cells.map((cell, at) =>
      at === index
        ? {
            ...cell,
            state: "not_readable" as const,
            code,
            result: null,
            facts: null,
            run: null,
            age_s: null,
          }
        : cell,
    ),
  }));
  return recount({ ...document, repositories, rows });
}

/** Returns `document`, the fixture by default, without the column of `name`. */
export function withoutRepository(
  name: string,
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const index = document.repositories.findIndex((column) => column.name === name);
  const repositories = document.repositories.filter((_, at) => at !== index);
  const rows = document.rows.map((row) => ({
    ...row,
    cells: row.cells.filter((_, at) => at !== index),
  }));
  const groups = document.groups.map((group) => ({
    ...group,
    cells: group.cells.filter((_, at) => at !== index),
  }));
  return recount({ ...document, repositories, rows, groups });
}

/** Returns `document`, the fixture by default, with `fields` set on each row of the rule `rule`. */
export function withRow(
  rule: string,
  fields: Partial<Row>,
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const rows = document.rows.map((row) => (row.id === rule ? { ...row, ...fields } : row));
  return { ...document, rows };
}

/** Returns `document` with `change` applied to the facts of `repository`'s cell of the rule `rule`. */
export function withFacts(
  repository: string,
  rule: string,
  change: (facts: RuleFacts) => RuleFacts,
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const rows = document.rows.map((row) =>
    row.id === rule
      ? {
          ...row,
          cells: row.cells.map((cell) =>
            cell.repository === repository && cell.facts !== null
              ? { ...cell, facts: change(cell.facts) }
              : cell,
          ),
        }
      : row,
  );
  return { ...document, rows };
}

/** Returns `document` with `repository`'s cell of the rule `rule` pinning each of `versions`. */
export function withPins(
  repository: string,
  rule: string,
  versions: readonly string[],
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const pins = versions.map((found) => ({ file: "/rust-toolchain.toml", line: 1, found }));
  return withFacts(repository, rule, (facts) => ({ ...facts, pins }), document);
}

/** Returns `document` with `repository`'s cell of the rule `rule` current, as a report within its limit gives it. */
export function withPassing(
  repository: string,
  rule: string,
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const rows = document.rows.map((row) =>
    row.id === rule
      ? {
          ...row,
          cells: row.cells.map((cell) =>
            cell.repository === repository
              ? { ...cell, state: "current" as const, result: "within" as const }
              : cell,
          ),
        }
      : row,
  );
  return recount({ ...document, rows });
}

/**
 * Returns a run of `name`'s workflow on main, `number`, that started
 * `ageS` seconds before the fixture's build, as a fetch record names it.
 */
export function branchRun(
  name: string,
  number: number,
  ageS: number,
  uploaded: boolean,
  document: ComplianceDocument = fixtureDocument(),
): BranchRun {
  const started = new Date(new Date(document.built_at).getTime() - ageS * 1000);
  const id = 9000 + number;
  return {
    run_id: id,
    run_number: number,
    commit: `${String(number).padStart(4, "0")}e19b04f7c2a95d18b3e06f4a1c87d25b9e3f0`,
    branch: "main",
    started_at: started.toISOString().replace(/\.\d{3}Z$/, "Z"),
    url: `https://github.com/${name}/actions/runs/${id}`,
    uploaded,
    age_s: ageS,
  };
}

/** Returns `document`, the fixture by default, with `fields` set on the column of `name`. */
export function withColumn(
  name: string,
  fields: Partial<RepositoryColumn>,
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const repositories = document.repositories.map((column) =>
    column.name === name ? { ...column, ...fields } : column,
  );
  return { ...document, repositories };
}

/**
 * Returns `document`, the fixture by default, as a build writes it when the
 * newest run of `name` uploaded no report and an earlier run's report is
 * beside the fetch record: the column reads no report and names both runs,
 * and each cell its report held reads no report.
 */
export function withSupersededReport(
  name: string,
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const index = document.repositories.findIndex((column) => column.name === name);
  const code = "flightdeck::compliance::no_report";
  const repositories = document.repositories.map((column, at) =>
    at === index
      ? {
          ...column,
          report: "no_report" as const,
          code,
          generated: null,
          age_s: null,
          commit: null,
          committed: null,
          uncommitted: null,
          board_version: null,
          rules_from: null,
          rules_commit: null,
          source_run: null,
          drift: null,
          newest_run: branchRun(name, 12, 3 * 3600, false, document),
          report_run: branchRun(name, 11, 2 * DAY, true, document),
        }
      : column,
  );
  const rows = document.rows.map((row) => ({
    ...row,
    cells: row.cells.map((cell, at) =>
      at === index && cell.state !== "absent"
        ? {
            ...cell,
            state: "not_readable" as const,
            code,
            result: null,
            facts: null,
            run: null,
            age_s: null,
          }
        : cell,
    ),
  }));
  return recount({ ...document, repositories, rows });
}

/** One group to join as the build joins it: its path, its title and how it joins. */
interface JoinAs {
  readonly group: string;
  readonly title: string;
  readonly by: "one_row" | "written";
}

/**
 * Returns `document`, the fixture by default, with a joined row for each of
 * `groups`, as the build writes `joined`: the counted imposed rows and the
 * suite rows the group holds, written rows alone for a written group, and
 * each cell's worst state, the members that reach it and the members that
 * decide it.
 */
export function withJoined(
  groups: readonly JoinAs[],
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const sections = ["measured", "zero", "suite", "written"] as const;
  const joined = groups.flatMap(({ group, title, by }) => {
    const members = document.rows
      .filter(
        (row) =>
          ((row.source === "imposed" && row.trial !== true) || row.section === "suite") &&
          row.groups.includes(group) &&
          (by === "one_row" || row.section === "written"),
      )
      .sort((a, b) => a.id.localeCompare(b.id));
    const first = Math.min(...members.map((row) => sections.indexOf(row.section)));
    const section = sections[first];
    if (section === undefined) return [];
    return [
      {
        group,
        title,
        by,
        section,
        members: members.map((row) => row.id),
        cells: document.repositories.map((column, index) => {
          const states = members.map((row) => ({
            id: row.id,
            state: row.cells[index]?.state ?? ("absent" as const),
          }));
          const rank = Math.min(
            5,
            ...states.map((each) => CELL_STATES_WORST_FIRST.indexOf(each.state)),
          );
          const state = CELL_STATES_WORST_FIRST[rank] ?? "absent";
          return {
            repository: column.name,
            state,
            reaching: states.filter((each) => each.state !== "absent").map((each) => each.id),
            deciding:
              state === "absent"
                ? []
                : states.filter((each) => each.state === state).map((each) => each.id),
          };
        }),
      },
    ];
  });
  return { ...document, joined };
}

/** Returns `document`, the fixture by default, with the column of `name` read from a board at `/`, as a board source gives it. */
export function withBoardColumn(
  name: string,
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  return withColumn(name, { place: "board", board_path: "/" }, document);
}

/** Returns `document`, the fixture by default, with the board column of `name` reaching none of the rows. */
export function withEmptyBoard(
  name: string,
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const board = withBoardColumn(name, document);
  const index = board.repositories.findIndex((column) => column.name === name);
  const rows = board.rows.map((row) => ({
    ...row,
    cells: row.cells.map((cell, at) =>
      at === index
        ? {
            ...cell,
            state: "absent" as const,
            code: null,
            result: null,
            facts: null,
            run: null,
            age_s: null,
          }
        : cell,
    ),
  }));
  return recount({ ...board, rows });
}

/** Returns `document`, the fixture by default, with every repository's report current and every cell that reaches one current. */
export function withEveryCheckCurrent(
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const repositories = document.repositories.map((column) => ({
    ...column,
    report: "current" as const,
    code: null,
  }));
  const rows = document.rows.map((row) => ({
    ...row,
    cells: row.cells.map((cell) =>
      cell.state === "absent" ? cell : { ...cell, state: "current" as const, code: null },
    ),
  }));
  return recount({ ...document, repositories, rows });
}

/** The code Board refuses a report with in `withFailedBoardFetch`. */
export const BOARD_TIMEOUT = "board::query::timeout";

/**
 * Returns `document`, the fixture by default, as a build writes it when
 * Board refused the newest report of the board column `name` and its last
 * report is still beside the record: the column reads no report with
 * Board's code and that report's time, and each cell its report held reads
 * no report.
 */
export function withFailedBoardFetch(
  name: string,
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const board = withBoardColumn(name, document);
  const kept = board.repositories.find((column) => column.name === name);
  const generated = kept?.generated ?? null;
  const index = board.repositories.findIndex((column) => column.name === name);
  const code = "flightdeck::compliance::no_report";
  const repositories = board.repositories.map((column, at) =>
    at === index
      ? {
          ...column,
          report: "no_report" as const,
          code,
          generated: null,
          age_s: null,
          commit: null,
          committed: null,
          uncommitted: null,
          board_version: null,
          rules_from: null,
          rules_commit: null,
          source_run: null,
          drift: null,
          fetch_failure: {
            code: BOARD_TIMEOUT,
            fetched_at: "2026-11-29T03:18:00Z",
            report_generated: generated,
            report_commit: kept?.commit ?? null,
            report_uncommitted: kept?.uncommitted ?? null,
          },
        }
      : column,
  );
  const rows = board.rows.map((row) => ({
    ...row,
    cells: row.cells.map((cell, at) =>
      at === index && cell.state !== "absent"
        ? {
            ...cell,
            state: "not_readable" as const,
            code,
            result: null,
            facts: null,
            run: null,
            age_s: null,
          }
        : cell,
    ),
  }));
  return recount({ ...board, repositories, rows });
}
