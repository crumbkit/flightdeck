// The matrix of rules and checks by repository (artboards 66 to 74): the
// organisation over its repositories' columns, each column's remove menu,
// one row per rule, suite or joined group with each repository's own value
// under its chip, a line for each hidden category, and the trial rows of
// signed artboard 60. A joined row's cell opens the group panel; any other
// cell links to its rule on the repository's page.
import { captionKey } from "@crumbkit/flightdeck-headless/compliance";
import type { ComplianceDocument } from "@crumbkit/flightdeck-headless/document";
import type { MatrixRow } from "@crumbkit/flightdeck-headless/matrix";
import type { Category, MatrixLayout } from "@crumbkit/flightdeck-headless/shown";
import { shortName } from "@crumbkit/flightdeck-headless/words";
import type { useCompliance } from "@crumbkit/flightdeck-react/useCompliance";
import { counted } from "@crumbkit/ui/a11y";
import { Fragment, useState } from "react";
import { type Filters, shownRows, shownTrialRows } from "./filters.ts";
import { chipClass, repositoryHash, StateChip, TrialTag } from "./parts.tsx";
import type { StoredView } from "./stored.ts";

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

/** What every line of the matrix is given. */
interface LineProps {
  readonly document: ComplianceDocument;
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
        <span className="cs-ids">
          {count}
          {panel ? ` · ${row.checker}` : <span className="cs-ids-names">{names}</span>}
        </span>
      )}
    </td>
  );
}

/** One row of the matrix, with a cell for each shown repository. */
function MatrixLine({
  document,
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
          {suite ? (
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
        if (cell.state === "absent") {
          return (
            <td key={cell.repository} className="cs-r cs-dash">
              <span aria-hidden="true">{cell.word}</span>
              <span className="cs-visually-hidden">{cell.spoken}</span>
            </td>
          );
        }
        if (column.report === "no_report" || column.report === "invalid_report") {
          return (
            <td key={cell.repository} className="cs-r">
              {row.trial ? (
                <StateChip word={cell.word} trial />
              ) : (
                <span className={chipClass("stale")}>no report</span>
              )}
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
            <td key={cell.repository} className={selected ? "cs-r cs-sel" : "cs-r"}>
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
          <td key={cell.repository} className="cs-r">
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
  const line = { document, columns, panel, openPanel };
  const grouped = view.written.rows.some((row) => row.joined !== null);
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
          heading={HEADINGS[key] ?? { long: key, short: key }}
          span={span}
          onHide={() => stored.toggle(found.category)}
        />
        {rows.map((row) => (
          <MatrixLine key={row.key} row={row} {...line} />
        ))}
      </Fragment>
    );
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
  const degraded = columns.flatMap((index) => {
    const column = document.repositories[index];
    return column !== undefined &&
      (column.report === "no_report" || column.report === "invalid_report")
      ? [column]
      : [];
  });
  const stays = stored.kept ? "for your next visit" : "for this visit";
  return (
    <section className={dim ? "cs-card cs-dim" : "cs-card"} aria-labelledby="matrix-heading">
      <div className="cs-head">
        <h2 className="cs-lab" id="matrix-heading">
          <span className="cs-wide-only">Rules and checks by repository</span>
          <span className="cs-narrow-only">By repository</span> ·{" "}
          {counted(columns.length, "repository", "repositories")}
        </h2>
        {layout.caption === "" ? null : <span className="cs-cap">{layout.caption}</span>}
      </div>
      <div className="cs-scroll" style={menu === null ? undefined : { overflow: "visible" }}>
        <table className={(document.joined ?? []).length > 0 ? "cs-mx cs-grouped" : "cs-mx"}>
          <thead>
            {orgs.some((run) => run.owner !== "") ? (
              <tr className="cs-orgs">
                <td />
                {panel === null ? <td /> : null}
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
            <tr className="cs-names">
              <th className="cs-name" scope="col">
                <span className="cs-wide-only">Rule, group or check</span>
                <span className="cs-narrow-only">Rule or group</span>
              </th>
              {panel === null ? (
                <th scope="col" className="cs-kind-head">
                  Checker
                </th>
              ) : null}
              {columns.map((index) => {
                const column = document.repositories[index];
                if (column === undefined) return null;
                const name = column.name;
                const added = stored.added.includes(name);
                const open = menu === name;
                return (
                  <th key={name} className={added ? "cs-r cs-added" : "cs-r"} scope="col">
                    <span className="cs-hcell">
                      <a
                        href={repositoryHash(name)}
                        aria-label={view.columns[index]?.spoken ?? name}
                      >
                        {shortName(name)}
                      </a>
                      <button
                        type="button"
                        className="cs-x"
                        aria-label={`Remove ${name}`}
                        aria-expanded={open}
                        onClick={() => setMenu(open ? null : name)}
                      >
                        ×
                      </button>
                      {open ? (
                        <span className="cs-menu" role="menu">
                          <span className="cs-cap cs-mono">{name}</span>
                          <button
                            type="button"
                            role="menuitem"
                            onClick={() => {
                              setMenu(null);
                              if (panel !== null && panel.index === index) openPanel(null);
                              stored.remove(name);
                            }}
                          >
                            Remove from this page
                          </button>
                          <a role="menuitem" href={repositoryHash(name)}>
                            Open its page
                          </a>
                        </span>
                      ) : null}
                    </span>
                  </th>
                );
              })}
            </tr>
          </thead>
          <tbody>
            {section("measured")}
            {section("zero")}
            {hiddenLine("measured")}
            {section("suite")}
            {hiddenLine("suites")}
            {written.length === 0 || !grouped ? null : (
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
            {written.length === 0 || grouped ? null : (
              <>
                <SectionHeading
                  heading={HEADINGS.written ?? { long: "", short: "" }}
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
          {written.length === 0 || grouped ? null : (
            <tbody {...page.getWrittenRegionProps()}>
              {written.map((row) => (
                <MatrixLine key={row.key} row={row} {...line} />
              ))}
            </tbody>
          )}
          {trial === null || trialRows.length + trialWritten.length === 0 ? null : (
            <tbody>
              <tr className="cs-grp cs-trial">
                <td colSpan={span}>{trial.heading}</td>
              </tr>
              {trialRows.map((row) => (
                <MatrixLine key={row.key} row={row} {...line} />
              ))}
              {trialWritten.length === 0 ? null : (
                <tr>
                  <td className="cs-name" colSpan={panel === null ? 2 : 1}>
                    <button className="cs-ghost" {...page.getTrialWrittenToggleProps()}>
                      {page.trialWrittenOpen
                        ? `Hide the ${counted(trialWritten.length, "written trial rule")} ▾`
                        : `Show ${counted(trialWritten.length, "written trial rule")} ▸`}
                    </button>
                  </td>
                  <td colSpan={columns.length} className="cs-cap">
                    {trialWritten.map((row) => shortName(row.id)).join(", ")}
                  </td>
                </tr>
              )}
            </tbody>
          )}
          {trial === null || trialWritten.length === 0 ? null : (
            <tbody {...page.getTrialWrittenRegionProps()}>
              {trialWritten.map((row) => (
                <MatrixLine key={row.key} row={row} {...line} />
              ))}
            </tbody>
          )}
          {layout.hidden.some((each) => each.category === "trial") ? (
            <tbody>{hiddenLine("trial")}</tbody>
          ) : null}
        </table>
      </div>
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
      {degraded.map((column) => (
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
      <div className="cs-cap">
        Under a version rule: the pinned version. Under a budget: used / limit. Under a suite: age
        of its newest clean run, and the commits since.
        {grouped ? " A written cell counts the group's rules that reach the repository." : ""}
      </div>
      <div className="cs-row">
        <span className="cs-cap">{view.staleNote}</span>
      </div>
    </section>
  );
}
