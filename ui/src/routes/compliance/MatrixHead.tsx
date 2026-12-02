// The matrix's row of column headers. On a page without [matrix] each
// repository's name is set in the mono face with its report's age, a stale
// chip or a no-report chip under it (signed artboard 54); on a grouped page
// the name stands alone (artboards 66 to 74). Both carry the column's
// options menu, which shows when the header is pointed at or focused.
import type { ComplianceView } from "@crumbkit/flightdeck-headless/compliance";
import type { ComplianceDocument } from "@crumbkit/flightdeck-headless/document";
import { shortName } from "@crumbkit/flightdeck-headless/words";
import { ColumnMenu } from "./ColumnMenu.tsx";
import type { PanelPlace } from "./Matrix.tsx";
import { repositoryHash, StateChip } from "./parts.tsx";
import type { StoredView } from "./stored.ts";

/** Returns the last part of a failure code, such as "invalid_report". */
function codeName(code: string): string {
  return code.split("::").at(-1) ?? code;
}

/** What sits under a repository's name on a page without [matrix]: its report's age and state. */
function ReportAge({
  document,
  view,
  index,
}: {
  readonly document: ComplianceDocument;
  readonly view: ComplianceView;
  readonly index: number;
}) {
  const head = view.columns[index];
  const column = document.repositories[index];
  if (head === undefined || column === undefined) return null;
  const missing = column.report === "no_report" || column.report === "invalid_report";
  return (
    <>
      {missing ? (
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
          <time dateTime={column.generated ?? undefined} title={column.generated ?? undefined}>
            {head.caption}
          </time>
        </span>
      )}
      {head.stale ? <StateChip word="stale" /> : null}
    </>
  );
}

/** The matrix's header row. */
export function MatrixHead({
  document,
  view,
  columns,
  grouped,
  stored,
  panel,
  openPanel,
  menu,
  setMenu,
}: {
  readonly document: ComplianceDocument;
  readonly view: ComplianceView;
  readonly columns: readonly number[];
  readonly grouped: boolean;
  readonly stored: StoredView;
  readonly panel: PanelPlace | null;
  readonly openPanel: (place: PanelPlace | null) => void;
  readonly menu: string | null;
  readonly setMenu: (name: string | null) => void;
}) {
  return (
    <tr className="cs-names">
      <th className="cs-name" scope="col">
        {grouped ? (
          <>
            <span className="cs-wide-only">Rule, group or check</span>
            <span className="cs-narrow-only">Rule or group</span>
          </>
        ) : (
          "Rule or check"
        )}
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
        const head = view.columns[index];
        const added = stored.added.includes(name);
        // A board's own column is headed "this board", tinted, with its board path under it (artboard 63).
        const tint = head?.board === true ? "cs-r cs-boardcol" : "cs-r";
        let label = grouped ? shortName(name) : name;
        if (head?.board === true) label = head.label;
        return (
          <th key={name} className={added ? `${tint} cs-added` : tint} scope="col">
            <span className="cs-hcell">
              <a href={repositoryHash(name)} aria-label={head?.spoken ?? name}>
                {label}
              </a>
              <ColumnMenu
                name={name}
                href={repositoryHash(name)}
                open={menu === name}
                setOpen={(next) => setMenu(next ? name : null)}
                onRemove={() => {
                  if (panel !== null && panel.index === index) openPanel(null);
                  stored.remove(name);
                }}
              />
            </span>
            {head === undefined || head.tag === null ? null : (
              <span className="cs-tag-board" aria-hidden="true">
                {head.tag}
              </span>
            )}
            {grouped ? null : <ReportAge document={document} view={view} index={index} />}
          </th>
        );
      })}
    </tr>
  );
}
