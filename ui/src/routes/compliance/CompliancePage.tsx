// The Compliance page of the site (signed artboard 54, the snapshot of
// artboard 46): the headline, the Show and Group filters, the count tiles
// that narrow the matrix, the matrix of rules and checks by repository, and
// the lists of failing checks, repositories without a current report and
// stale checks. A document with trial rows (signed artboards 60 and 62) adds
// the trial note, the In trial tile, the In trial section of the matrix, the
// Trial list and the roll-up of the groups that hold a trial member. A
// board's own column (artboards 63 to 65) comes first and tinted, headed
// "this board" with its board path, named "this board" in the lists, and
// described in the "This board's report" card; a board column that nothing
// reaches, or whose newest report Board refused, gets a sentence under the
// matrix. A failing pattern, tree, exists or contains rule's caption and the
// key under the matrix that explains it follow artboard 72. The headless view
// supplies every word.

import { isBoard, matrixHeading, placeName } from "@crumbkit/flightdeck-headless/board";
import {
  type BoardView,
  type CheckItem,
  captionKey,
  complianceAddress,
  type MissingItem,
} from "@crumbkit/flightdeck-headless/compliance";
import type { ComplianceDocument } from "@crumbkit/flightdeck-headless/document";
import type { MatrixRow } from "@crumbkit/flightdeck-headless/matrix";
import type { TrialRollUp } from "@crumbkit/flightdeck-headless/trial";
import { shortName } from "@crumbkit/flightdeck-headless/words";
import { useCompliance } from "@crumbkit/flightdeck-react/useCompliance";
import { counted } from "@crumbkit/ui/a11y";
import { Fragment, useMemo, useRef } from "react";
import { joinSearch, sharedSource } from "@/compliance-site/address";
import {
  type Filters,
  filtersAddress,
  groupsOf,
  shownColumns,
  shownRows,
  shownTrialRows,
} from "./filters.ts";
import {
  PhraseText,
  RepositoryLink,
  RunLink,
  repositoryHash,
  StateChip,
  TrialTag,
} from "./parts.tsx";

/** What every page of the site is given: the document and its page's query. */
export interface PageProps {
  readonly document: ComplianceDocument;
  readonly search: string;
  readonly navigate: (search: string) => void;
}

/** Returns the path of the document row a matrix row's cell in `column` comes from, which the cell's link selects. */
function cellRule(row: MatrixRow, name: string): string {
  if (row.rows.length === 1) return row.rows[0]?.id ?? row.id;
  const own = row.id.replace("<repo>", shortName(name));
  return row.rows.find((each) => each.id === own)?.id ?? row.rows[0]?.id ?? row.id;
}

/** Returns the last segment of a code, such as "invalid_report" for "flightdeck::compliance::invalid_report". */
function codeName(code: string): string {
  return code.split("::").at(-1) ?? code;
}

/**
 * Returns the code of a cell that its report refused, such as a checker's
 * failure, or null. A column with no report or an invalid one draws its
 * cells as words, so this reads only the cells of a readable report.
 */
function refusalCode(row: MatrixRow, index: number, name: string): string | null {
  const own = row.rows.find((each) => each.id === cellRule(row, name));
  const cell = own?.cells[index];
  if (cell === undefined || cell.state !== "not_readable") return null;
  return cell.code;
}

/** One row of the matrix, with a cell for each repository the filters keep. */
function MatrixLine({
  document,
  row,
  columns,
}: {
  readonly document: ComplianceDocument;
  readonly row: MatrixRow;
  readonly columns: readonly number[];
}) {
  const suite = row.section === "suite";
  return (
    <tr>
      <td className="cs-name">
        {row.name}
        {row.trial ? <TrialTag /> : null}
      </td>
      <td className="cs-kind">
        {suite ? (
          <span className="cs-mono" style={{ fontSize: 12 }}>
            {row.checker}
          </span>
        ) : (
          row.checker
        )}
      </td>
      {columns.map((index) => {
        const cell = row.cells[index];
        const column = document.repositories[index];
        if (cell === undefined || column === undefined) return <td key={index} className="cs-r" />;
        const r = isBoard(column) ? "cs-r cs-boardcol" : "cs-r";
        if (cell.state === "absent") {
          return (
            <td key={cell.repository} className={`${r} cs-dash`}>
              <span aria-hidden="true">{cell.word}</span>
              <span className="cs-visually-hidden">{cell.spoken}</span>
            </td>
          );
        }
        if (column.report === "no_report" || column.report === "invalid_report") {
          // A board whose newest report Board refused draws its kept rules
          // with the stale colour's chip, as artboard 65 draws them.
          const refusedBoard = (column.fetch_failure ?? null) !== null;
          let word = <span className="cs-cap">{cell.word}</span>;
          if (row.trial) word = <StateChip word={cell.word} trial />;
          else if (refusedBoard)
            word = <span className="cs-chip cs-state cs-stale">{cell.word}</span>;
          return (
            <td key={cell.repository} className={r}>
              {word}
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
            {cell.caption === null ? null : (
              <span
                className={cell.finding === null ? "cs-cap" : "cs-cap cs-bad"}
                aria-hidden="true"
              >
                {cell.caption}
              </span>
            )}
          </td>
        );
      })}
    </tr>
  );
}

/** An item of the Failing or Stale list. */
function CheckLine({
  document,
  item,
}: {
  readonly document: ComplianceDocument;
  readonly item: CheckItem;
}) {
  const column = document.repositories.find((each) => each.name === item.repositories[0]);
  return (
    <div className="cs-item">
      <div>
        {item.repositories.map((name, at) => (
          <Fragment key={name}>
            {at === 0 ? null : ", "}
            <RepositoryLink name={name} rule={item.rule} label={placeName(document, name)} />
          </Fragment>
        ))}{" "}
        · {item.name}
        <div className="cs-cap">
          <PhraseText phrase={item.phrase} />
        </div>
      </div>
      {item.run === null ? null : <RunLink column={column} label={item.run} className="cs-cap" />}
    </div>
  );
}

/** An item of the list of repositories without a current report. */
function MissingLine({
  document,
  item,
}: {
  readonly document: ComplianceDocument;
  readonly item: MissingItem;
}) {
  const column = document.repositories.find((each) => each.name === item.repository);
  return (
    <div className="cs-item">
      <div>
        <RepositoryLink name={item.repository} label={placeName(document, item.repository)} /> ·{" "}
        {item.word}
        <div className="cs-cap">{item.detail}</div>
        {column?.report === "invalid_report" && column.code !== null ? (
          <div className="cs-cap cs-mono">{column.code}</div>
        ) : null}
      </div>
      {item.run === null ? null : <RunLink column={column} label={item.run} className="cs-cap" />}
    </div>
  );
}

/** The "This board's report" card of a board's own column (artboard 63). */
function BoardReportCard({ board }: { readonly board: BoardView }) {
  const id = `board-report-${board.index}`;
  return (
    <section className="cs-card" aria-labelledby={id}>
      <h2 className="cs-lab" id={id}>
        {board.report.heading}
      </h2>
      <dl className="cs-kv">
        {board.report.rows.map((row) => (
          <Fragment key={row.term}>
            <dt>{row.term}</dt>
            <dd>
              <PhraseText phrase={row.phrase} />
            </dd>
          </Fragment>
        ))}
      </dl>
    </section>
  );
}

/** The roll-up of the groups that hold a trial member, over the repositories the filters keep. */
function RollUpCard({
  document,
  rollUp,
  columns,
}: {
  readonly document: ComplianceDocument;
  readonly rollUp: TrialRollUp;
  readonly columns: readonly number[];
}) {
  return (
    <section className="cs-card" aria-labelledby="rollup-heading">
      <div className="cs-head">
        <h2 className="cs-lab" id="rollup-heading">
          {rollUp.heading}
        </h2>
        <span className="cs-cap">{rollUp.caption}</span>
      </div>
      <div className="cs-scroll">
        <table className="cs-mx">
          <thead>
            <tr>
              <th className="cs-name" scope="col">
                Group
              </th>
              {columns.map((index) => (
                <th key={index} className="cs-r" scope="col">
                  {document.repositories[index]?.name}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rollUp.groups.map((group) => (
              <tr key={group.id}>
                <td className="cs-name">
                  {group.title}
                  <div className="cs-cap">{group.members}</div>
                </td>
                {columns.map((index) => {
                  const cell = group.cells[index];
                  if (cell === undefined) return <td key={index} className="cs-r" />;
                  return (
                    <td
                      key={cell.repository}
                      className={cell.kind === "absent" ? "cs-r cs-dash" : "cs-r"}
                    >
                      <span aria-hidden="true">
                        {cell.kind === "state" ? (
                          <StateChip word={cell.word} />
                        ) : (
                          <span className={cell.kind === "trial" ? "cs-cap" : undefined}>
                            {cell.word}
                          </span>
                        )}
                        {cell.caption === null ? null : (
                          <span className="cs-cap">{cell.caption}</span>
                        )}
                      </span>
                      <span className="cs-visually-hidden">{cell.spoken}</span>
                    </td>
                  );
                })}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <div className="cs-cap">{rollUp.note}</div>
    </section>
  );
}

/** The Compliance page of `document`, with its filters in `search`. */
export function CompliancePage({ document, search, navigate }: PageProps) {
  const filters = filtersAddress.parse(search);
  const filtersSearch = filtersAddress.format(filters);
  const source = useMemo(
    () => sharedSource(search, filtersSearch, navigate),
    [search, filtersSearch, navigate],
  );
  const page = useCompliance(document, source);
  const view = page.view;
  const key = captionKey(view);
  const change = (next: Partial<Filters>) =>
    navigate(
      joinSearch(
        complianceAddress.format(complianceAddress.parse(search)),
        filtersAddress.format({ ...filters, ...next }),
      ),
    );
  const columns = shownColumns(document, filters);
  const shownNames = new Set(columns.map((index) => document.repositories[index]?.name));
  const keeps = (names: readonly string[]) => names.some((name) => shownNames.has(name));
  const groups = groupsOf(document);
  const span = columns.length + 2;
  const written = shownRows(view.written.rows, filters, columns);
  const failing = view.failing.items.filter((item) => keeps(item.repositories));
  const stale = view.stale.items.filter((item) => keeps(item.repositories));
  const missing = view.missing.items.filter((item) => shownNames.has(item.repository));
  const trial = view.trial;
  const trialRows = trial === null ? [] : shownTrialRows(trial.rows, filters);
  const trialWritten = trial === null ? [] : shownTrialRows(trial.written.rows, filters);
  const trialItems = trial === null ? [] : trial.items.filter((item) => keeps(item.repositories));
  const trialList = useRef<HTMLElement>(null);
  const imposed = document.imposed;
  const shownBoards = view.boards.filter((board) => columns.includes(board.index));
  const boardNotes = shownBoards.flatMap(({ index, note }) =>
    note === null ? [] : [{ index, note }],
  );
  return (
    <>
      <div>
        <div className="cs-sub">Compliance</div>
        <h1>{view.headline}</h1>
        {view.trialNote === null ? null : (
          <div className="cs-cap">
            {view.trialNote}{" "}
            <button
              type="button"
              className="cs-plain cs-link"
              // Focus scrolls the list into view and moves a keyboard there.
              onClick={() => trialList.current?.focus()}
            >
              {view.trialLink}
            </button>
          </div>
        )}
      </div>

      <div className="cs-row cs-between cs-nowrap">
        <div className="cs-row cs-nowrap">
          <span className="cs-cap" id="show-label">
            Show
          </span>
          {/* biome-ignore lint/a11y/useSemanticElements: a group of toggle buttons, as the Rules page's filters are. */}
          <div className="cs-seg" role="group" aria-labelledby="show-label">
            {page.showOptions.map(({ option, label }) => (
              <button key={option} {...page.getShowProps(option)}>
                {label}
              </button>
            ))}
          </div>
          <span className="cs-cap">Filters run in the page, and they change nothing.</span>
        </div>
        {groups.length === 0 ? null : (
          <div className="cs-row cs-nowrap">
            <span className="cs-cap" id="group-label">
              Group
            </span>
            {/* biome-ignore lint/a11y/useSemanticElements: a group of toggle buttons. */}
            <div className="cs-seg" role="group" aria-labelledby="group-label">
              {["", ...groups].map((group) => (
                <button
                  key={group}
                  type="button"
                  aria-pressed={filters.group === group}
                  onClick={() => change({ group })}
                >
                  {group === "" ? "All" : group}
                </button>
              ))}
            </div>
          </div>
        )}
      </div>

      {/* biome-ignore lint/a11y/useSemanticElements: the tiles are toggle buttons that narrow the matrix. */}
      <div
        className={view.tiles.length === 5 ? "cs-tiles cs-five" : "cs-tiles"}
        role="group"
        aria-label="Filter the matrix by state"
      >
        {view.tiles.map((tile) => {
          const on = filters.tile === tile.key;
          return (
            <button
              key={tile.key}
              type="button"
              className={tile.key === "trial" ? "cs-tile cs-muted" : "cs-tile"}
              aria-pressed={on}
              onClick={() => change({ tile: on ? "all" : tile.key })}
            >
              <span>{tile.label}</span>
              <span className="cs-row">
                <span className="cs-big">{tile.count}</span>
                {tile.caption === undefined ? (
                  <StateChip word={tile.word} />
                ) : (
                  <span className="cs-cap">{tile.caption}</span>
                )}
              </span>
            </button>
          );
        })}
      </div>

      <section className="cs-card" aria-labelledby="matrix-heading">
        <div className="cs-head">
          <h2 className="cs-lab" id="matrix-heading">
            {matrixHeading(document, columns)}
          </h2>
          <span className="cs-cap">
            Under each name: the age of its newest report at the snapshot. Under a suite's state:
            run age · commits since.
          </span>
        </div>
        <div className="cs-scroll">
          <table className="cs-mx">
            <thead>
              <tr>
                <th className="cs-name" scope="col">
                  Rule or check
                </th>
                <th scope="col" style={{ width: 196 }}>
                  Checker
                </th>
                {columns.map((index) => {
                  const head = view.columns[index];
                  const column = document.repositories[index];
                  if (head === undefined || column === undefined) return null;
                  const missingReport =
                    column.report === "no_report" || column.report === "invalid_report";
                  return (
                    <th
                      key={head.name}
                      className={head.board ? "cs-r cs-boardcol" : "cs-r"}
                      scope="col"
                    >
                      <a href={repositoryHash(head.name)} aria-label={head.spoken}>
                        {head.label}
                      </a>
                      {head.tag === null ? null : (
                        <span className="cs-tag-board" aria-hidden="true">
                          {head.tag}
                        </span>
                      )}
                      {missingReport ? (
                        <>
                          <StateChip word={head.caption} />
                          {column.report === "invalid_report" && column.code !== null ? (
                            <span className="cs-cap cs-mono" title={column.code}>
                              {codeName(column.code)}
                            </span>
                          ) : null}
                        </>
                      ) : (
                        <span className="cs-cap">
                          <time
                            dateTime={column.generated ?? undefined}
                            title={column.generated ?? undefined}
                          >
                            {head.caption}
                          </time>
                        </span>
                      )}
                      {head.stale ? <StateChip word="stale" /> : null}
                    </th>
                  );
                })}
              </tr>
            </thead>
            <tbody>
              {view.sections.map((section) => {
                const rows = shownRows(section.rows, filters, columns);
                if (rows.length === 0) return null;
                return (
                  <Fragment key={section.key}>
                    <tr className="cs-grp">
                      <td colSpan={span}>{section.heading}</td>
                    </tr>
                    {rows.map((row) => (
                      <MatrixLine key={row.key} document={document} row={row} columns={columns} />
                    ))}
                  </Fragment>
                );
              })}
              {written.length === 0 ? null : (
                <>
                  <tr className="cs-grp">
                    <td colSpan={span}>{view.written.heading}</td>
                  </tr>
                  <tr>
                    <td className="cs-name" colSpan={2}>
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
            </tbody>
            {written.length === 0 ? null : (
              <tbody {...page.getWrittenRegionProps()}>
                {written.map((row) => (
                  <MatrixLine key={row.key} document={document} row={row} columns={columns} />
                ))}
              </tbody>
            )}
            {trial === null || trialRows.length + trialWritten.length === 0 ? null : (
              <tbody>
                <tr className="cs-grp cs-trial">
                  <td colSpan={span}>{trial.heading}</td>
                </tr>
                {trialRows.map((row) => (
                  <MatrixLine key={row.key} document={document} row={row} columns={columns} />
                ))}
                {trialWritten.length === 0 ? null : (
                  <tr>
                    <td className="cs-name" colSpan={2}>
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
                  <MatrixLine key={row.key} document={document} row={row} columns={columns} />
                ))}
              </tbody>
            )}
          </table>
        </div>
        {boardNotes.map(({ index, note }) => (
          <div key={index} className="cs-cap">
            <PhraseText phrase={note} />
          </div>
        ))}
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
        <div className="cs-row">
          <span className="cs-cap">{view.staleNote}</span>
        </div>
      </section>

      <div className="cs-cols2">
        <section className="cs-card cs-list" aria-labelledby="failing-heading">
          <div className="cs-head">
            <h2 className="cs-lab" id="failing-heading">
              Failing · {view.failing.count}
            </h2>
            <span className="cs-cap">Each links to the run that reported it</span>
          </div>
          {failing.map((item) => (
            <CheckLine key={item.key} document={document} item={item} />
          ))}
          {failing.length === 0 && view.failing.empty !== null ? (
            <div className="cs-cap">{view.failing.empty}</div>
          ) : null}
        </section>
        <div className="cs-colm">
          {shownBoards.map((board) => (
            <BoardReportCard key={board.index} board={board} />
          ))}
          {trial === null ? null : (
            <section
              className="cs-card cs-list"
              aria-labelledby="trial-heading"
              ref={trialList}
              tabIndex={-1}
            >
              <div className="cs-head">
                <h2 className="cs-lab" id="trial-heading">
                  {trial.listHeading}
                </h2>
                <span className="cs-cap">{trial.listCaption}</span>
              </div>
              {trial.older === null ? null : <div className="cs-cap">{trial.older}</div>}
              {trialItems.map((item) => (
                <CheckLine key={item.key} document={document} item={item} />
              ))}
            </section>
          )}
          <section className="cs-card cs-list" aria-labelledby="missing-heading">
            <div className="cs-head">
              <h2 className="cs-lab" id="missing-heading">
                Repositories without a current report · {view.missing.count}
              </h2>
            </div>
            {missing.map((item) => (
              <MissingLine key={item.key} document={document} item={item} />
            ))}
          </section>
          <section className="cs-card cs-list" aria-labelledby="stale-heading">
            <div className="cs-head">
              <h2 className="cs-lab" id="stale-heading">
                Stale checks · {view.stale.count}
              </h2>
              <span className="cs-cap">Oldest first</span>
            </div>
            {stale.map((item) => (
              <CheckLine key={item.key} document={document} item={{ ...item, run: null }} />
            ))}
          </section>
        </div>
      </div>

      {view.rollUp === null ? null : (
        <RollUpCard document={document} rollUp={view.rollUp} columns={columns} />
      )}

      <div className="cs-cap">
        Built against {imposed.name} in <span className="cs-mono">{imposed.from}</span>
        {imposed.commit === null ? null : (
          <>
            {" "}
            at <span className="cs-mono">{imposed.commit.slice(0, 7)}</span>
          </>
        )}
        . The snapshot is one file, <span className="cs-mono">compliance.html</span>, with its
        document inside it; whoever hosts it decides who can open it.
      </div>
    </>
  );
}
