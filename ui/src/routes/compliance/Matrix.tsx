// The matrix of rules and checks by repository (artboards 66 to 74): the
// organisation over its repositories' columns, each column's remove menu,
// one row per rule, suite or joined group with each repository's own value
// under its chip, a line for each hidden category, and the trial rows of
// signed artboard 60. A joined row's cell opens the group panel; any other
// cell links to its rule on the repository's page.
import { columnsCounted, isBoard, matrixHeading } from "@crumbkit/flightdeck-headless/board";
import { captionKey } from "@crumbkit/flightdeck-headless/compliance";
import type { ComplianceDocument } from "@crumbkit/flightdeck-headless/document";
import type { MatrixRow } from "@crumbkit/flightdeck-headless/matrix";
import type { Category, MatrixLayout } from "@crumbkit/flightdeck-headless/shown";
import { shortName } from "@crumbkit/flightdeck-headless/words";
import type { useCompliance } from "@crumbkit/flightdeck-react/useCompliance";
import { counted } from "@crumbkit/ui/a11y";
import { Fragment, useState } from "react";
import { type Filters, shownRows, shownTrialRows } from "./filters.ts";
import { MatrixHead } from "./MatrixHead.tsx";
import { chipClass, PhraseText, repositoryHash, StateChip, TrialTag } from "./parts.tsx";
import type { StoredView } from "./stored.ts";
import { TrialSection } from "./TrialSection.tsx";

/** The cell the group panel shows: its row's key and its column's index. */
export interface PanelPlace {
  readonly key: string;
  readonly index: number;
}

/** Each section's heading, and its shorter form at phone width (artboard 73). */
const HEADINGS: Readonly<Record<string, { long: string; short: string }>> = {
  measured: { long: "Rules measured on each check", short: "Measured" },
  zero: { long: "Zero rules, read from a suite's newest run", short: "Zero rules" },
  suite: { long: "Suites, from each newest clean full run", short: "Suites" },
  written: { long: "Written rules, judged by an audit", short: "Written" },
  grouped: { long: "Written rules, one row per group", short: "Written" },
};

/** Returns the path of the document row a matrix row's cell in `column` comes from, which the cell's link selects. */
function cellRule(row: MatrixRow, name: string): string {
  if (row.rows.length === 1) return row.rows[0]?.id ?? row.id;
  const own = row.id.replace("<repo>", shortName(name));
  return row.rows.find((each) => each.id === own)?.id ?? row.rows[0]?.id ?? row.id;
}

/** Returns the code of a cell its readable report refused, such as a checker's failure, or null. */
function refusalCode(row: MatrixRow, index: number, name: string): string | null {
  if (row.joined !== null) return null;
  const own = row.rows.find((each) => each.id === cellRule(row, name));
  const cell = own?.cells[index];
  if (cell === undefined || cell.state !== "not_readable") return null;
  return cell.code;
}

/** The consecutive columns of one organisation, which share one header. */
interface OrgRun {
  readonly owner: string;
  readonly count: number;
}

/** Returns the runs of consecutive shown columns that share an owner. */
function orgRuns(document: ComplianceDocument, columns: readonly number[]): OrgRun[] {
  const runs: { owner: string; count: number }[] = [];
  for (const index of columns) {
    const name = document.repositories[index]?.name ?? "";
    const owner = name.includes("/") ? (name.split("/")[0] ?? "") : "";
    const last = runs.at(-1);
    if (last !== undefined && last.owner === owner) last.count += 1;
    else runs.push({ owner, count: 1 });
  }
  return runs;
}

/**
 * Returns the class that sizes a grouped matrix's repository columns: 150 px
 * for two (artboard 69), 110 px for three (artboard 74), 90 px for eight or
 * more (artboard 68), and otherwise 96 px (artboard 66).
 */
function columnWidth(count: number): string {
  if (count <= 2) return "cs-cols-wide";
  if (count === 3) return "cs-cols-mid";
  if (count >= 8) return "cs-cols-narrow";
  return "";
}

/** What every line of the matrix is given. */
interface LineProps {
  readonly document: ComplianceDocument;
  /** Whether the document draws groups as rows, which artboards 66 to 74 draw; otherwise signed artboard 54. */
  readonly grouped: boolean;
  /** The repositories the reader added on this visit, whose cells are tinted. */
  readonly added: readonly string[];
  readonly columns: readonly number[];
  readonly panel: PanelPlace | null;
  readonly openPanel: (place: PanelPlace | null) => void;
}

/** A row's title, with a joined row's rule count and members under it. */
function RowName({ row, panel }: { readonly row: MatrixRow; readonly panel: boolean }) {
  const ids = row.ids;
  const at = ids === null ? -1 : ids.indexOf(" · ");
  const count = ids === null || at === -1 ? ids : ids.slice(0, at);
  const names = ids === null || at === -1 ? null : ids.slice(at);
  return (
    <td className="cs-name">
      {row.name}
      {row.trial ? <TrialTag /> : null}
      {ids === null ? null : (
        // A phone draws a written group's title alone (artboard 73).
        <span className={row.section === "written" ? "cs-ids cs-wide-only" : "cs-ids"}>
          {count}
          {panel ? ` · ${row.checker}` : <span className="cs-ids-names">{names}</span>}
        </span>
      )}
    </td>
  );
}

/** Over a page without [matrix]: what sits under each column's name (signed artboard 54). */
const PLAIN_CAPTION =
  "Under each name: the age of its newest report at the snapshot. Under a suite's state: run age · commits since.";

/**
 * A cell in a column with no report: a trial row's dashed chip, the word in
 * the stale colour's chip for a board whose newest report Board refused
 * (artboard 65), on any page, a grouped page's "no report" chip (artboard
 * 74), or the cell's word in grey on a page without [matrix] (signed
 * artboard 54).
 */
function NoReportCell({
  row,
  word,
  grouped,
  refused,
}: {
  readonly row: MatrixRow;
  readonly word: string;
  readonly grouped: boolean;
  readonly refused: boolean;
}) {
  if (row.trial) return <StateChip word={word} trial />;
  if (refused) return <span className={chipClass("stale")}>{word}</span>;
  if (grouped) return <span className={chipClass("stale")}>no report</span>;
  return <span className="cs-cap">{word}</span>;
}

/** One row of the matrix, with a cell for each shown repository. */
function MatrixLine({
  document,
  grouped,
  added,
  row,
  columns,
  panel,
  openPanel,
}: LineProps & { readonly row: MatrixRow }) {
  const suite = row.section === "suite";
  const wide = columns.length <= 2;
  return (
    <tr>
      <RowName row={row} panel={panel !== null} />
      {panel !== null ? null : (
        <td className="cs-kind">
          {/* A suite's checker is its pattern, set in mono; a group's
              "suite, written" is words, in the column's plain face. */}
          {suite && row.joined === null ? (
            <span className="cs-mono" style={{ fontSize: 12 }}>
              {row.checker}
            </span>
          ) : (
            row.checker
          )}
        </td>
      )}
      {columns.map((index) => {
        const cell = row.cells[index];
        const column = document.repositories[index];
        if (cell === undefined || column === undefined) return <td key={index} className="cs-r" />;
        // A column added on this visit keeps its tint down every cell (artboard 68).
        // A board's own column is tinted down every cell (artboard 63).
        const tint = isBoard(column) ? "cs-r cs-boardcol" : "cs-r";
        const r = added.includes(column.name) ? `${tint} cs-added` : tint;
        if (cell.state === "absent") {
          return (
            <td key={cell.repository} className={`${r} cs-dash`}>
              <span aria-hidden="true">{cell.word}</span>
              <span className="cs-visually-hidden">{cell.spoken}</span>
            </td>
          );
        }
        if (column.report === "no_report" || column.report === "invalid_report") {
          return (
            <td key={cell.repository} className={r}>
              <NoReportCell
                row={row}
                word={cell.word}
                grouped={grouped}
                refused={(column.fetch_failure ?? null) !== null}
              />
            </td>
          );
        }
        const valueSpans = (values: MatrixRow["cells"][number]["values"], className: string) =>
          values.map((value) => (
            <span
              key={value.text}
              className={value.bad ? `cs-cap cs-bad ${className}` : `cs-cap ${className}`}
              aria-hidden="true"
            >
              {value.text}
            </span>
          ));
        // Two columns leave room for every member's value, except on a phone,
        // which keeps the one value artboard 73 shows.
        const shown = wide ? (
          <>
            {valueSpans(cell.wide, "cs-vals-wide")}
            {valueSpans(cell.values, "cs-vals-narrow")}
          </>
        ) : (
          valueSpans(cell.values, "")
        );
        if (row.joined !== null) {
          const selected = panel?.key === row.key && panel.index === index;
          return (
            <td key={cell.repository} className={selected ? `${r} cs-sel` : r}>
              <button
                type="button"
                className="cs-plain cs-cellbtn"
                aria-label={cell.spoken}
                aria-pressed={selected}
                onClick={() => openPanel(selected ? null : { key: row.key, index })}
              >
                <StateChip word={cell.word} />
              </button>
              {shown}
            </td>
          );
        }
        const refused = refusalCode(row, index, column.name);
        return (
          <td key={cell.repository} className={r}>
            <a
              href={repositoryHash(column.name, cellRule(row, column.name))}
              aria-label={refused === null ? cell.spoken : `${cell.spoken}, ${refused}`}
            >
              <StateChip word={cell.word} trial={row.trial} />
            </a>
            {refused === null ? null : (
              <span className="cs-cap cs-mono" aria-hidden="true">
                {refused}
              </span>
            )}
            {shown}
          </td>
        );
      })}
    </tr>
  );
}

/** A section's heading row, with the button that hides its category. */
function SectionHeading({
  heading,
  span,
  onHide,
}: {
  readonly heading: { long: string; short: string };
  readonly span: number;
  readonly onHide: () => void;
}) {
  return (
    <tr className="cs-grp">
      <td colSpan={span}>
        <span className="cs-row cs-between cs-nowrap">
          <span>
            <span className="cs-wide-only">{heading.long}</span>
            <span className="cs-narrow-only">{heading.short}</span>
          </span>
          <button type="button" className="cs-btn cs-inline cs-hide" onClick={onHide}>
            Hide
          </button>
        </span>
      </td>
    </tr>
  );
}

/** The matrix card. */
export function MatrixCard({
  document,
  page,
  layout,
  columns,
  filters,
  stored,
  panel,
  openPanel,
  dim,
}: {
  readonly document: ComplianceDocument;
  readonly page: ReturnType<typeof useCompliance>;
  readonly layout: MatrixLayout;
  readonly columns: readonly number[];
  readonly filters: Filters;
  readonly stored: StoredView;
  readonly panel: PanelPlace | null;
  readonly openPanel: (place: PanelPlace | null) => void;
  readonly dim: boolean;
}) {
  const view = page.view;
  const key = captionKey(view);
  const [menu, setMenu] = useState<string | null>(null);
  const span = columns.length + (panel === null ? 2 : 1);
  const grouped = (document.joined ?? []).length > 0;
  const line = { document, grouped, added: stored.added, columns, panel, openPanel };
  const writtenJoined = view.written.rows.some((row) => row.joined !== null);
  const trial = view.trial;
  const hiddenLine = (category: Category) => {
    const hidden = layout.hidden.find((each) => each.category === category);
    if (hidden === undefined) return null;
    return (
      <tr key={`hidden ${category}`} className="cs-hid">
        <td colSpan={span} className="cs-hid-cell">
          <span className="cs-row cs-between cs-nowrap">
            <span>{hidden.text}</span>
            <button
              type="button"
              className="cs-btn cs-inline"
              onClick={() => stored.toggle(category)}
            >
              Show
            </button>
          </span>
        </td>
      </tr>
    );
  };
  const section = (key: "measured" | "zero" | "suite") => {
    const found = layout.sections.find((each) => each.key === key);
    const rows = found === undefined ? [] : shownRows(found.rows, filters, columns);
    if (found === undefined || rows.length === 0) return null;
    return (
      <Fragment key={key}>
        <SectionHeading
          heading={heading(key)}
          span={span}
          onHide={() => stored.toggle(found.category)}
        />
        {rows.map((row) => (
          <MatrixLine key={row.key} row={row} {...line} />
        ))}
      </Fragment>
    );
  };
  // A page without [matrix] keeps signed artboard 54's section headings.
  const heading = (key: string) => {
    const own = HEADINGS[key] ?? { long: key, short: key };
    const plain =
      key === "written"
        ? view.written.heading
        : view.sections.find((each) => each.key === key)?.heading;
    return grouped || plain === undefined ? own : { ...own, long: plain };
  };
  const orgs = orgRuns(document, columns);
  const writtenSection = layout.sections.find((each) => each.key === "written");
  const written =
    writtenSection === undefined ? [] : shownRows(writtenSection.rows, filters, columns);
  const drawnTrial = (rows: readonly MatrixRow[]) =>
    shownTrialRows(
      rows.filter((row) => layout.trial.includes(row)),
      filters,
    );
  const trialRows = trial === null ? [] : drawnTrial(trial.rows);
  const trialWritten = trial === null ? [] : drawnTrial(trial.written.rows);
  // A board's own column is left out. When Board refused the board's
  // newest report, the board's note under the matrix speaks for it; a board
  // with no readable report and no refused fetch gets no line here, and its
  // column header and the Missing list say it has no report.
  const degraded = columns.flatMap((index) => {
    const column = document.repositories[index];
    return column !== undefined &&
      !isBoard(column) &&
      (column.report === "no_report" || column.report === "invalid_report")
      ? [column]
      : [];
  });
  const stays = stored.kept ? "for your next visit" : "for this visit";
  const phoneShared = grouped && layout.sharing && filters.rows === "shared";
  const left = layout.single.length;
  return (
    <section className={dim ? "cs-card cs-dim" : "cs-card"} aria-labelledby="matrix-heading">
      <div className="cs-head">
        <h2 className="cs-lab" id="matrix-heading">
          <span className="cs-wide-only">{matrixHeading(document, columns)}</span>
          <span className="cs-narrow-only">
            By repository ·{" "}
            {phoneShared ? counted(layout.drawn, "shared row") : columnsCounted(document, columns)}
          </span>
        </h2>
        {grouped && layout.caption === "" ? null : (
          // A phone names the shared rows in the heading instead (artboard 73).
          <span className={grouped ? "cs-cap cs-wide-only" : "cs-cap"}>
            {grouped ? layout.caption : PLAIN_CAPTION}
          </span>
        )}
      </div>
      <div className="cs-scroll">
        <table className={grouped ? `cs-mx cs-grouped ${columnWidth(columns.length)}` : "cs-mx"}>
          <thead>
            {orgs.some((run) => run.owner !== "") ? (
              <tr className="cs-orgs">
                <td />
                {/* The Checker column's place, which a phone drops with the column. */}
                {panel === null ? <td className="cs-kind" /> : null}
                {orgs.map((run, at) => (
                  <td
                    // biome-ignore lint/suspicious/noArrayIndexKey: an owner's runs are told apart by their place.
                    key={`${run.owner} ${at}`}
                    className="cs-org"
                    colSpan={run.count}
                  >
                    {run.owner === "" ? null : <span>{run.owner}</span>}
                  </td>
                ))}
              </tr>
            ) : null}
            <MatrixHead
              document={document}
              view={view}
              columns={columns}
              grouped={grouped}
              stored={stored}
              panel={panel}
              openPanel={openPanel}
              menu={menu}
              setMenu={setMenu}
            />
          </thead>
          <tbody>
            {section("measured")}
            {section("zero")}
            {hiddenLine("measured")}
            {section("suite")}
            {hiddenLine("suites")}
            {written.length === 0 || !writtenJoined ? null : (
              <>
                <SectionHeading
                  heading={HEADINGS.grouped ?? { long: "", short: "" }}
                  span={span}
                  onHide={() => stored.toggle("written")}
                />
                {written.map((row) => (
                  <MatrixLine key={row.key} row={row} {...line} />
                ))}
              </>
            )}
            {written.length === 0 || writtenJoined ? null : (
              <>
                <SectionHeading
                  heading={heading("written")}
                  span={span}
                  onHide={() => stored.toggle("written")}
                />
                <tr>
                  <td className="cs-name" colSpan={panel === null ? 2 : 1}>
                    <button className="cs-ghost" {...page.getWrittenToggleProps()}>
                      {page.writtenOpen
                        ? `Hide the ${counted(written.length, "written rule")} ▾`
                        : `Show ${counted(written.length, "written rule")} ▸`}
                    </button>
                  </td>
                  <td colSpan={columns.length} className="cs-cap">
                    {view.written.note}
                  </td>
                </tr>
              </>
            )}
            {hiddenLine("written")}
          </tbody>
          {written.length === 0 || writtenJoined ? null : (
            <tbody {...page.getWrittenRegionProps()}>
              {written.map((row) => (
                <MatrixLine key={row.key} row={row} {...line} />
              ))}
            </tbody>
          )}
          {trial === null ? null : (
            <TrialSection
              trial={trial}
              rows={trialRows}
              written={trialWritten}
              span={span}
              nameSpan={panel === null ? 2 : 1}
              columns={columns.length}
              page={page}
              line={(row) => <MatrixLine key={row.key} row={row} {...line} />}
              grouped={grouped}
            />
          )}
          {layout.hidden.some((each) => each.category === "trial") ? (
            <tbody>{hiddenLine("trial")}</tbody>
          ) : null}
        </table>
      </div>
      {view.boards.flatMap(({ index, note }) =>
        note === null || !columns.includes(index)
          ? []
          : [
              <div key={index} className="cs-cap">
                <PhraseText phrase={note} />
              </div>,
            ],
      )}
      {key.length === 0 ? null : (
        <dl className="cs-key" aria-label="What a failing caption says">
          {key.map((entry) => (
            <div key={entry.caption}>
              <dt>{entry.caption}</dt>
              <dd>{entry.meaning}</dd>
            </div>
          ))}
        </dl>
      )}
      {(grouped ? degraded : []).map((column) => (
        <div key={column.name} className="cs-cap">
          <span className="cs-mono">{column.name}</span>
          {column.report === "invalid_report" ? (
            <>
              : the newest report could not be read (<span className="cs-mono">{column.code}</span>
              {column.field === null ? null : (
                <>
                  {" "}
                  at <span className="cs-mono">{column.field}</span>
                </>
              )}
              ).{column.field === "$type" && column.message !== null ? ` ${column.message}` : ""}
            </>
          ) : (
            ": no report was found for it."
          )}{" "}
          It stays on this page {stays} until you remove it.
        </div>
      ))}
      {grouped && left > 0 ? (
        <div className="cs-cap cs-narrow-only">
          {counted(left, "row")} {left === 1 ? "reaches" : "reach"} only one of them. All rules
          shows them.
        </div>
      ) : null}
      {grouped ? (
        <div className="cs-cap cs-wide-only">
          Under a version rule: the pinned version. Under a budget: used / limit. Under a suite: age
          of its newest clean run, and the commits since.
          {writtenJoined
            ? " A written cell counts the group's rules that reach the repository."
            : ""}
        </div>
      ) : null}
      <div className={grouped ? "cs-row cs-wide-only" : "cs-row"}>
        <span className="cs-cap">{view.staleNote}</span>
      </div>
    </section>
  );
}
