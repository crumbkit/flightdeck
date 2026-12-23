import type { AppTree, Last, Node } from "@/api/journeys";

// What the Journeys page reads from the plugin's tree and from a journey's
// record. The plugin works the tree out; the page only folds a chain of
// branches into one row for display, counts results and reads a record's
// steps for the side panel.

/** Who was at fault for a failed journey, as the runner's note names it. */
export type Fault = "product" | "journey" | "environment";

/** A journey's last result as the page shows it. */
export type Status = {
  kind: "passed" | "failed" | "blocked" | "skipped" | "unknown" | "never";
  fault: Fault | null;
  /** The id of the step that failed or was blocked, a heading's slug, or null. */
  step: string | null;
  /** The note without its fault and step, or null. */
  message: string | null;
};

const faults: Record<string, Fault> = {
  product: "product",
  journey: "journey",
  environment: "environment",
};

const faultNote = /^(product|journey|environment) defect at step ([a-z0-9-]+): ?([\s\S]*)$/;
const blockedNote = /^blocked: (?:at step ([a-z0-9-]+): ?)?([\s\S]*)$/;

/**
 * Returns the status of `last`, reading the fault and the step from the
 * note that the runner writes, such as `product defect at step sign-in:
 * ...` or `blocked: at step open: ...`. A note in another shape is kept
 * whole and names no fault.
 */
export function statusOf(last: Last | null): Status {
  if (last === null) {
    return { kind: "never", fault: null, step: null, message: null };
  }
  const note = last.note;
  if (last.outcome === "pass") {
    return { kind: "passed", fault: null, step: null, message: note };
  }
  if (last.outcome === "skipped") {
    const blocked = note === null ? null : blockedNote.exec(note);
    if (blocked !== null) {
      return {
        kind: "blocked",
        fault: null,
        step: blocked[1] ?? null,
        message: blocked[2] ?? null,
      };
    }
    return { kind: "skipped", fault: null, step: null, message: note };
  }
  if (last.outcome !== "fail" && last.outcome !== "error") {
    return { kind: "unknown", fault: null, step: null, message: note };
  }
  const failed = note === null ? null : faultNote.exec(note);
  if (failed !== null) {
    return {
      kind: "failed",
      fault: faults[failed[1] ?? ""] ?? null,
      step: failed[2] ?? null,
      message: failed[3] ?? null,
    };
  }
  return { kind: "failed", fault: null, step: null, message: note };
}

/** The words of the statuses whose word is not their kind. */
const words: Partial<Record<Status["kind"], string>> = {
  never: "never run",
  unknown: "unknown result",
};

/** The words of a status in the tree, such as `failed, product`. */
export function statusWords(status: Status): string {
  const word = words[status.kind] ?? status.kind;
  return status.fault === null ? word : `${word}, ${status.fault}`;
}

/** The journeys at or below a node, and how many of them last passed and failed. */
export type Tally = { journeys: number; passed: number; failed: number };

/** Counts the results of the journeys at or below `node`. */
export function tally(node: Node): Tally {
  if (node.kind === "journey") {
    const kind = statusOf(node.journey?.last ?? null).kind;
    return { journeys: 1, passed: kind === "passed" ? 1 : 0, failed: kind === "failed" ? 1 : 0 };
  }
  return node.children.reduce<Tally>(
    (sum, child) => {
      const each = tally(child);
      return {
        journeys: sum.journeys + each.journeys,
        passed: sum.passed + each.passed,
        failed: sum.failed + each.failed,
      };
    },
    { journeys: 0, passed: 0, failed: 0 },
  );
}

/** A branch as one row: the labels of a chain of branches, and the children of the last. */
export type Folded = { labels: Node[]; last: Node; children: Node[] };

/**
 * Folds `node` with each branch below it that is its only child, as the
 * mockup draws `search type:task → get` on one row. An entry never folds
 * into its child, so each entry keeps a row of its own.
 */
export function folded(node: Node): Folded {
  const labels = [node];
  let last = node;
  while (last.children.length === 1) {
    const only = last.children[0];
    if (
      only === undefined ||
      only.kind === "journey" ||
      only.kind === "entry" ||
      node.kind === "entry"
    ) {
      break;
    }
    labels.push(only);
    last = only;
  }
  return { labels, last, children: last.children };
}

/** One row under an app: an entry, or a command that no journey starts at or covers. */
export type AppRow = { kind: "entry"; name: string; node: Node } | { kind: "gap"; name: string };

/** Returns the app's entries and its gaps in one list, by name. */
export function rowsOf(app: AppTree): AppRow[] {
  const rows: AppRow[] = [
    ...app.tree.map((node): AppRow => ({ kind: "entry", name: node.name, node })),
    ...(app.gaps ?? []).map((name): AppRow => ({ kind: "gap", name })),
  ];
  return rows.sort((a, b) => a.name.localeCompare(b.name, "en"));
}

/** A journey found in the tree, with its app and the entry it sits under. */
export type Found = { app: AppTree; entry: string; node: Node };

/** Returns the journey at `path` in `apps`, or null when no tree holds it. */
export function findJourney(apps: AppTree[], path: string): Found | null {
  const search = (node: Node): Node | null => {
    if (node.kind === "journey") {
      return node.path === path ? node : null;
    }
    for (const child of node.children) {
      const found = search(child);
      if (found !== null) {
        return found;
      }
    }
    return null;
  };
  for (const app of apps) {
    for (const entry of app.tree) {
      const node = search(entry);
      if (node !== null) {
        return { app, entry: entry.name, node };
      }
    }
  }
  return null;
}

/** A step of a record, or a `use:` line that includes a shared steps record. */
export type RecordStep =
  | {
      kind: "step";
      /** The number the heading gives, such as `3`. */
      number: string;
      title: string;
      /** The heading's slug, which run notes name. */
      id: string;
      /** The step's first command, without its `$ `, or null. */
      command: string | null;
      /** The step's first line of prose when it has no command, or null. */
      action: string | null;
    }
  | { kind: "use"; path: string; params: string };

/** A journey or steps record as the side panel reads it. */
export type ParsedRecord = {
  /** The frontmatter's top-level words, such as `title` and `actor`. */
  fields: Record<string, string>;
  steps: RecordStep[];
};

/** Returns a heading's slug, as the runner names steps: lowercase words joined by `-`. */
export function slug(title: string): string {
  return title
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");
}

const useLine = /^(?:- )?use: (\S+)\s*(.*)$/;

/**
 * Reads a record's frontmatter words and its Steps section. Each `###`
 * heading is a step, with its first `$` command or, for a step with none,
 * its first line of prose. A `use:` line, bare or as a list item, includes
 * a shared steps record. The checks below a step are left out.
 */
export function parseRecord(text: string): ParsedRecord {
  const fields: Record<string, string> = {};
  let body = text;
  if (text.startsWith("---\n")) {
    const end = text.indexOf("\n---", 4);
    for (const line of text.slice(4, end === -1 ? undefined : end).split("\n")) {
      const field = /^([a-z_$]+):\s*"?(.+?)"?\s*$/.exec(line);
      if (field?.[1] !== undefined && field[2] !== undefined) {
        fields[field[1]] = field[2];
      }
    }
    body = end === -1 ? "" : text.slice(end + 4);
  }
  const steps: RecordStep[] = [];
  let inSteps = false;
  let fenced = false;
  let current: Extract<RecordStep, { kind: "step" }> | null = null;
  for (const raw of body.split("\n")) {
    const line = raw.trim();
    if (raw.startsWith("## ")) {
      inSteps = raw.slice(3).trim().toLowerCase() === "steps";
      current = null;
      continue;
    }
    if (!inSteps) {
      continue;
    }
    if (line.startsWith("```")) {
      fenced = !fenced;
      continue;
    }
    if (fenced) {
      if (current !== null && current.command === null && line.startsWith("$ ")) {
        current.command = line.slice(2);
      }
      continue;
    }
    const heading = /^### (?:(\d+)\.\s*)?(.+)$/.exec(raw);
    if (heading !== null) {
      const title = (heading[2] ?? "").trim();
      current = {
        kind: "step",
        number: heading[1] ?? "",
        title,
        id: slug(title),
        command: null,
        action: null,
      };
      steps.push(current);
      continue;
    }
    const use = useLine.exec(line);
    if (use !== null) {
      steps.push({ kind: "use", path: use[1] ?? "", params: (use[2] ?? "").trim() });
      continue;
    }
    if (
      current !== null &&
      current.command === null &&
      current.action === null &&
      line !== "" &&
      !line.startsWith("- ")
    ) {
      current.action = line;
    }
  }
  return { fields, steps };
}

/** What narrows the tree: the filter's words, and whether only journeys that did not pass show. */
export type Narrowing = { q: string; only: boolean };

/** Returns whether `narrowing` narrows the tree at all. */
export function narrows(narrowing: Narrowing): boolean {
  return narrowing.q.trim() !== "" || narrowing.only;
}

/**
 * Returns `apps` with only the journeys that `narrowing` keeps, and the
 * branches that hold one. The words match a journey's title, its file
 * name or its entry, ignoring case; with `only`, a journey whose last run
 * passed is left out, so one that failed, was blocked or never ran stays.
 * Both must match. While the tree is narrowed it lists no gaps.
 */
export function narrowed(apps: AppTree[], narrowing: Narrowing): AppTree[] {
  if (!narrows(narrowing)) {
    return apps;
  }
  const words = narrowing.q.trim().toLowerCase();
  const keep = (node: Node, entry: boolean): Node | null => {
    if (node.kind === "journey") {
      const passed = statusOf(node.journey?.last ?? null).kind === "passed";
      const file = (node.path ?? node.name).split("/").pop() ?? "";
      const said = [node.title ?? node.name, file].some((text) =>
        text.toLowerCase().includes(words),
      );
      return (narrowing.only && passed) || !(entry || said) ? null : node;
    }
    const children = node.children.flatMap((child) => keep(child, entry) ?? []);
    return children.length === 0 ? null : { ...node, children };
  };
  return apps.flatMap((app) => {
    const tree = app.tree.flatMap(
      (entry) => keep(entry, words === "" || entry.name.toLowerCase().includes(words)) ?? [],
    );
    return tree.length === 0 ? [] : [{ ...app, tree, gaps: app.gaps === null ? null : [] }];
  });
}

/** Counts the journeys in `apps`. */
export function journeysIn(apps: AppTree[]): number {
  return apps.reduce(
    (sum, app) => sum + app.tree.reduce((inner, entry) => inner + tally(entry).journeys, 0),
    0,
  );
}

/**
 * Splits `text` around the first place that `words` match, ignoring case,
 * so the page can mark it, or returns null when they do not match.
 */
export function matchIn(text: string, words: string): [string, string, string] | null {
  const trimmed = words.trim();
  const at = trimmed === "" ? -1 : text.toLowerCase().indexOf(trimmed.toLowerCase());
  return at < 0
    ? null
    : [text.slice(0, at), text.slice(at, at + trimmed.length), text.slice(at + trimmed.length)];
}
