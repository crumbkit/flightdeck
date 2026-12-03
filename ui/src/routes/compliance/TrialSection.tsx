// The In trial section at the end of the matrix. A page without [matrix]
// draws every trial row under the section's heading, with the written trial
// rules behind a button (signed artboard 60). A grouped page folds the
// section into one line, "In trial, warns only · 3 rows", whose Show button
// draws its rows (artboards 66, 69 and 70).
import type { ComplianceView } from "@crumbkit/flightdeck-headless/compliance";
import type { MatrixRow } from "@crumbkit/flightdeck-headless/matrix";
import { shortName } from "@crumbkit/flightdeck-headless/words";
import type { useCompliance } from "@crumbkit/flightdeck-react/useCompliance";
import { counted } from "@crumbkit/ui/a11y";
import { type ReactNode, useId, useState } from "react";

/** What the trial section is given. */
interface TrialProps {
  readonly trial: NonNullable<ComplianceView["trial"]>;
  /** The counted sections' trial rows the matrix draws, then its written trial rows. */
  readonly rows: readonly MatrixRow[];
  readonly written: readonly MatrixRow[];
  readonly span: number;
  /** How many cells the row's title takes: 2 beside the Checker column, 1 with a panel open. */
  readonly nameSpan: number;
  readonly columns: number;
  readonly page: ReturnType<typeof useCompliance>;
  readonly line: (row: MatrixRow) => ReactNode;
}

/** The folded section of a grouped page. */
function FoldedTrial({ rows, written, span, line }: TrialProps) {
  const [open, setOpen] = useState(false);
  const id = useId();
  const all = [...rows, ...written];
  return (
    <>
      <tbody>
        <tr className="cs-grp cs-trial">
          <td colSpan={span}>
            <span className="cs-row cs-between cs-nowrap">
              <span>In trial, warns only · {counted(all.length, "row")}</span>
              <button
                type="button"
                className="cs-btn cs-inline"
                aria-expanded={open}
                aria-controls={id}
                onClick={() => setOpen(!open)}
              >
                {open ? "Hide ▾" : "Show ▸"}
              </button>
            </span>
          </td>
        </tr>
      </tbody>
      <tbody id={id} hidden={!open}>
        {open ? all.map(line) : null}
      </tbody>
    </>
  );
}

/** The trial section, or nothing when the matrix draws no trial row. */
export function TrialSection(props: TrialProps & { readonly grouped: boolean }) {
  const { trial, rows, written, span, nameSpan, columns, page, line, grouped } = props;
  if (rows.length + written.length === 0) return null;
  if (grouped) return <FoldedTrial {...props} />;
  return (
    <>
      <tbody>
        <tr className="cs-grp cs-trial">
          <td colSpan={span}>{trial.heading}</td>
        </tr>
        {rows.map(line)}
        {written.length === 0 ? null : (
          <tr>
            <td className="cs-name" colSpan={nameSpan}>
              <button className="cs-ghost" {...page.getTrialWrittenToggleProps()}>
                {page.trialWrittenOpen
                  ? `Hide the ${counted(written.length, "written trial rule")} ▾`
                  : `Show ${counted(written.length, "written trial rule")} ▸`}
              </button>
            </td>
            <td colSpan={columns} className="cs-cap">
              {written.map((row) => shortName(row.id)).join(", ")}
            </td>
          </tr>
        )}
      </tbody>
      {written.length === 0 ? null : (
        <tbody {...page.getTrialWrittenRegionProps()}>{written.map(line)}</tbody>
      )}
    </>
  );
}
