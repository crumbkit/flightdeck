// The Compliance page's filter buttons: Show, which narrows the matrix to
// the states it names, Group, which keeps one group's repositories, and
// Rows, which keeps the rows that reach two or more shown repositories or
// every row (the owner's answer d1ee). Each is a group of toggle buttons.
import type { useCompliance } from "@crumbkit/flightdeck-react/useCompliance";
import type { Filters } from "./filters.ts";

/** The Show filter; `wide` hides it at phone width, as artboard 73 does. */
export function ShowFilter({
  page,
  wide = false,
}: {
  readonly page: ReturnType<typeof useCompliance>;
  readonly wide?: boolean;
}) {
  return (
    <>
      <span className={wide ? "cs-cap cs-wide-only" : "cs-cap"} id="show-label">
        Show
      </span>
      {/* biome-ignore lint/a11y/useSemanticElements: a group of toggle buttons, as the Rules page's filters are. */}
      <div
        className={wide ? "cs-seg cs-wide-only" : "cs-seg"}
        role="group"
        aria-labelledby="show-label"
      >
        {page.showOptions.map(({ option, label }) => (
          <button key={option} {...page.getShowProps(option)}>
            {label}
          </button>
        ))}
      </div>
    </>
  );
}

/** The Group filter over `groups`, or nothing when the repositories name no group. */
export function GroupFilter({
  groups,
  chosen,
  change,
}: {
  readonly groups: readonly string[];
  readonly chosen: string;
  readonly change: (next: Partial<Filters>) => void;
}) {
  if (groups.length === 0) return null;
  return (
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
            aria-pressed={chosen === group}
            onClick={() => change({ group })}
          >
            {group === "" ? "All" : group}
          </button>
        ))}
      </div>
    </div>
  );
}

/** The Rows filter: Shared rules or All rules. */
export function RowsFilter({
  rows,
  change,
}: {
  readonly rows: Filters["rows"];
  readonly change: (next: Partial<Filters>) => void;
}) {
  return (
    <>
      <span className="cs-cap cs-wide-only" id="rows-label">
        Rows
      </span>
      {/* biome-ignore lint/a11y/useSemanticElements: a group of toggle buttons, as the Show filter's are. */}
      <div className="cs-seg" role="group" aria-label="Rows">
        <button
          type="button"
          aria-pressed={rows === "shared"}
          onClick={() => change({ rows: "shared" })}
        >
          Shared rules
        </button>
        <button type="button" aria-pressed={rows === "all"} onClick={() => change({ rows: "all" })}>
          All rules
        </button>
      </div>
    </>
  );
}
