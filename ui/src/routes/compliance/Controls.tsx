// The Compliance page's live controls (artboards 67, 69 and 70): Add
// repository, which lists the config's repositories that are not on the
// page with each report's age, and Categories, which hides or shows each
// part of the matrix. Each opens a panel under its button that Escape or a
// click outside closes.
import type { ComplianceDocument, RepositoryColumn } from "@crumbkit/flightdeck-headless/document";
import type { CategoryEntry } from "@crumbkit/flightdeck-headless/shown";
import { ageWord, shortCommit } from "@crumbkit/flightdeck-headless/words";
import { counted } from "@crumbkit/ui/a11y";
import { type ReactNode, useEffect, useId, useRef, useState } from "react";
import type { StoredView } from "./stored.ts";

/** Returns what an option says about a repository's newest report, such as "Report read 1 min ago · commit 7f8909f" (artboard 67). */
function reportLine(column: RepositoryColumn): string {
  if (column.report === "no_report") return "No report";
  if (column.report === "invalid_report") return "The newest report could not be read";
  const age = column.age_s === null ? "Report read" : `Report read ${ageWord(column.age_s)} ago`;
  return column.commit === null ? age : `${age} · commit ${shortCommit(column.commit)}`;
}

/** Returns the line under the options: every repository is on the page, or the others that are not. */
function offLine(off: number, others: readonly RepositoryColumn[]): string | null {
  if (off === 0) return "Every repository in this config is on the page.";
  if (others.length === 0) return null;
  const one = others.length === 1;
  return `${others.length} more ${one ? "repository" : "repositories"} in this config ${one ? "is" : "are"} not on the page: ${others.map((column) => column.name).join(", ")}.`;
}

/** A button that opens a panel under it, which Escape or a click outside the two closes. */
function Popover({
  label,
  button,
  className,
  children,
  open,
  setOpen,
}: {
  readonly label: string;
  readonly button: ReactNode;
  readonly className: string;
  readonly children: ReactNode;
  readonly open: boolean;
  readonly setOpen: (open: boolean) => void;
}) {
  const box = useRef<HTMLDivElement>(null);
  const id = useId();
  useEffect(() => {
    if (!open) return;
    const outside = (event: MouseEvent) => {
      const target = event.target;
      if (box.current !== null && target instanceof Node && !box.current.contains(target)) {
        setOpen(false);
      }
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(false);
    };
    window.addEventListener("mousedown", outside);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("mousedown", outside);
      window.removeEventListener("keydown", onKey);
    };
  }, [open, setOpen]);
  return (
    <div className="cs-pop-anchor" ref={box}>
      <button
        type="button"
        className={open ? `${className} cs-on` : className}
        aria-expanded={open}
        aria-controls={id}
        onClick={() => setOpen(!open)}
      >
        {button}
      </button>
      {open ? (
        <div className="cs-pop" role="dialog" aria-label={label} id={id}>
          {children}
        </div>
      ) : null}
    </div>
  );
}

/** Add repository (artboard 67): a field and the config's repositories that are not on the page. */
export function AddRepository({
  document,
  stored,
  open,
  setOpen,
}: {
  readonly document: ComplianceDocument;
  readonly stored: StoredView;
  readonly open: boolean;
  readonly setOpen: (open: boolean) => void;
}) {
  const [query, setQuery] = useState("");
  const field = useId();
  const off = document.repositories.filter((column) => stored.removed.includes(column.name));
  const needle = query.trim().toLowerCase();
  const matching = off.filter((column) => column.name.toLowerCase().includes(needle));
  const others = off.filter((column) => !matching.includes(column));
  return (
    <Popover
      label="Add a repository"
      button="+ Add repository"
      className="cs-btn cs-strong"
      open={open}
      setOpen={setOpen}
    >
      <div className="cs-field">
        <label htmlFor={field}>Repository, as owner/name</label>
        <input
          className="cs-input"
          id={field}
          value={query}
          // biome-ignore lint/a11y/noAutofocus: the panel opens to take the name the reader types.
          autoFocus
          autoComplete="off"
          onChange={(event) => setQuery(event.target.value)}
        />
      </div>
      {matching.length === 0 ? null : (
        <div className="cs-list-opts">
          {matching.map((column, at) => (
            <div key={column.name} className={at === 0 ? "cs-opt cs-hi" : "cs-opt"}>
              <div>
                <span className="cs-mono">{column.name}</span>
                <div className="cs-cap">{reportLine(column)}</div>
              </div>
              <button
                type="button"
                className="cs-btn cs-primary"
                aria-label={`Add ${column.name}`}
                onClick={() => {
                  stored.add(column.name);
                  setQuery("");
                  setOpen(false);
                }}
              >
                Add
              </button>
            </div>
          ))}
        </div>
      )}
      <div className="cs-cap">{offLine(off.length, others)}</div>
      <div className="cs-cap">{stored.keptNote}</div>
    </Popover>
  );
}

/** Categories (artboard 70): a check box for each part of the matrix, with its row count. */
export function Categories({
  categories,
  stored,
  open,
  setOpen,
}: {
  readonly categories: readonly CategoryEntry[];
  readonly stored: StoredView;
  readonly open: boolean;
  readonly setOpen: (open: boolean) => void;
}) {
  const shown = categories.filter((entry) => entry.shown).length;
  const label =
    shown === categories.length
      ? `All ${categories.length} shown`
      : `${shown} of ${categories.length} shown`;
  return (
    <Popover
      label="Categories"
      button={
        <>
          <span className="cs-wide-only">{label} ▾</span>
          <span className="cs-narrow-only">
            Categories:{" "}
            {shown === categories.length ? `all ${shown}` : `${shown} of ${categories.length}`} ▾
          </span>
        </>
      }
      className="cs-btn"
      open={open}
      setOpen={setOpen}
    >
      {categories.map((entry) => (
        <label key={entry.category} className="cs-check">
          <input
            type="checkbox"
            checked={entry.shown}
            onChange={() => stored.toggle(entry.category)}
          />
          {entry.label}
          <span className="cs-cap">{counted(entry.rows, "row")}</span>
        </label>
      ))}
      <div className="cs-foot cs-row cs-between">
        <span className="cs-cap">{stored.keptNote}</span>
        <button type="button" className="cs-btn cs-inline" onClick={stored.showAll}>
          Show all
        </button>
      </div>
    </Popover>
  );
}
