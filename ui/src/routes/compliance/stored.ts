// The Compliance page's live choices (artboards 67 to 70): the repositories
// its reader took off the page and the categories he hid. The page keeps
// them in two places. Its address holds them, so a reload, a bookmark or a
// link keeps them in every browser, including Chromium on Linux, which can
// drop a page's local storage across a reload when the page is opened from
// disk. The browser's storage, through the storage owner, holds them for the
// next visit that opens the page with no view in its address. A view in the
// address wins over the stored one, because a link is explicit, and the page
// then stores it; a stored view the address lacks is written into the
// address in place of its history entry. A repository added back on this
// visit is tinted until the next one, and its addition can be undone.
import type { ComplianceDocument } from "@crumbkit/flightdeck-headless/document";
import { CATEGORIES, type Category } from "@crumbkit/flightdeck-headless/shown";
import { useEffect, useState } from "react";
import { type ComplianceView, canKeepView, clearView, readView, writeView } from "@/storage";

/** What the page says about where the choices are kept. */
export const KEPT = "Kept for your next visit.";

/** What the page says when the browser refuses to keep the choices. */
export const NOT_KEPT = "Not kept: this browser does not let the page store it";

/** The view of a page its reader has not changed. */
const WHOLE: ComplianceView = { removed: [], hidden: [] };

/** Returns `name` with its percent signs and commas escaped, so commas can separate names. */
function escapeName(name: string): string {
  return name.replaceAll("%", "%25").replaceAll(",", "%2C");
}

/** Returns `text` percent-decoded, or undefined when it does not decode. */
function decode(text: string): string | undefined {
  try {
    return decodeURIComponent(text);
  } catch {
    return undefined;
  }
}

/** Returns the items of the comma-separated `raw` that `read` reads, once each, or undefined when it reads none for one of them. */
function readList<T>(raw: string, read: (part: string) => T | undefined): T[] | undefined {
  const items: T[] = [];
  for (const part of raw.split(",")) {
    const item = read(part);
    if (item === undefined) return undefined;
    if (!items.includes(item)) items.push(item);
  }
  return items;
}

/** How each of the view's keys reads its text. */
const READERS = {
  removed: (raw: string) => readList(raw, (part) => (part === "" ? undefined : decode(part))),
  hidden: (raw: string) => readList(raw, (part) => CATEGORIES.find((each) => each === part)),
};

/**
 * The view's part of the Compliance page's query:
 * `?removed=crumbkit%2Fjumpgate,crumbkit%2Fflare&hidden=suites,written`.
 * Each removed repository's name takes its encoded length plus a comma, so
 * a config of 16 repositories with names near 30 characters writes under
 * 600 characters, and the categories at most 39 more.
 *
 * `parse` returns null, so the stored view applies, when the query names no
 * view, and also when a view key is given twice, does not decode, names an
 * empty repository or names a category the page does not know. A
 * hand-written parser is used here, in place of the address codec, because
 * the codec reads a malformed key as absent and the page must ignore the
 * whole view instead of applying half of it.
 */
export const viewAddress = {
  parse(search: string): ComplianceView | null {
    const found: { removed?: string[]; hidden?: Category[] } = {};
    for (const pair of search.replace(/^\?/, "").split("&")) {
      const at = pair.indexOf("=");
      const key = decode((at === -1 ? pair : pair.slice(0, at)).replaceAll("+", " "));
      if (key !== "removed" && key !== "hidden") continue;
      const value = decode(pair.slice(at + 1).replaceAll("+", " "));
      if (at === -1 || value === undefined || found[key] !== undefined) return null;
      const read = READERS[key](value);
      if (read === undefined) return null;
      Object.assign(found, { [key]: read });
    }
    const { removed, hidden } = found;
    return removed === undefined && hidden === undefined
      ? null
      : { removed: removed ?? [], hidden: hidden ?? [] };
  },
  format(view: ComplianceView): string {
    const lists: [string, readonly string[]][] = [
      ["removed", view.removed.map(escapeName)],
      ["hidden", view.hidden],
    ];
    const parts = lists.flatMap(([key, list]) =>
      list.length === 0
        ? []
        : [`${key}=${encodeURIComponent(list.join(",")).replaceAll("%2C", ",")}`],
    );
    return parts.length === 0 ? "" : `?${parts.join("&")}`;
  },
};

/** Where the page's view lives in its address: the page's whole query, and a move to another view's query that keeps the page's other filters. */
export interface ViewPlace {
  readonly search: string;
  readonly navigate: (search: string, options?: { readonly replace?: boolean }) => void;
}

/** Returns whether `view` is the page its reader has not changed. */
function isWhole(view: ComplianceView): boolean {
  return view.removed.length === 0 && view.hidden.length === 0;
}

/** Returns the page's choices for `document`'s imposed set, and the changes it can make to them. */
export function useStoredView(document: ComplianceDocument, place: ViewPlace) {
  const set = document.imposed.name;
  const names = document.repositories.map((column) => column.name);
  const linked = viewAddress.parse(place.search);
  const linkedQuery = linked === null ? null : viewAddress.format(linked);
  // The view the page shows. It starts from the address, or from storage
  // when the address names no view, and takes each view the address later
  // names, so Back or Forward to an entry that names a view shows that
  // view. An address that names no view, which is how the whole page is
  // written and how a link to the bare page reads, keeps the view shown,
  // and the effect below writes it into that entry. So Back and Forward do
  // not undo every change: Back from the first change to a whole page
  // keeps the change, and Back then Forward after Reset brings the earlier
  // view back.
  const [stored, setStored] = useState<ComplianceView>(() => linked ?? readView(set));
  const [seen, setSeen] = useState(linkedQuery);
  if (linkedQuery !== seen) {
    setSeen(linkedQuery);
    if (linked !== null) setStored(linked);
  }
  const [kept, setKept] = useState(canKeepView);
  const [added, setAdded] = useState<readonly string[]>([]);
  const [toast, setToast] = useState<string | null>(null);
  const view: ComplianceView = {
    removed: stored.removed.filter((name) => names.includes(name)),
    hidden: stored.hidden,
  };
  const address = viewAddress.format(view);
  const inAddress = linked !== null;
  const { navigate } = place;
  // The browser's storage follows the view the page shows, and the address
  // gains a view it lacks without a new history entry. The effect runs when
  // the view or the address's hold on it changes; `address` stands for the
  // view, which each render rebuilds, and `navigate` is the latest render's.
  // biome-ignore lint/correctness/useExhaustiveDependencies: see the comment above.
  useEffect(() => {
    if (isWhole(view)) clearView(set);
    else setKept(writeView(set, view, names));
    if (!inAddress && !isWhole(view)) navigate(address, { replace: true });
  }, [set, address, inAddress]);
  const change = (next: ComplianceView) => {
    setStored(next);
    navigate(viewAddress.format(next));
  };
  const removed = view.removed;
  return {
    removed,
    hidden: view.hidden,
    added,
    /** The view's part of the page's query, for the page's other filters to keep. */
    address,
    /** The repository the toast says was added, or null. */
    toast,
    /** Where the choices are kept, as the page words it. */
    keptNote: kept ? KEPT : NOT_KEPT,
    kept,
    /** Takes `name`'s column off the page. */
    remove: (name: string) => {
      change({ ...view, removed: [...removed.filter((each) => each !== name), name] });
      setAdded(added.filter((each) => each !== name));
      if (toast === name) setToast(null);
    },
    /** Puts `name`'s column back on the page, tinted until the next visit. */
    add: (name: string) => {
      change({ ...view, removed: removed.filter((each) => each !== name) });
      setAdded([...added.filter((each) => each !== name), name]);
      setToast(name);
    },
    /** Takes the repository the toast names off the page again. */
    undo: () => {
      if (toast === null) return;
      change({ ...view, removed: [...removed, toast] });
      setAdded(added.filter((each) => each !== toast));
      setToast(null);
    },
    dismiss: () => setToast(null),
    /** Hides `category` when it is shown, and shows it when it is hidden. */
    toggle: (category: Category) =>
      change({
        ...view,
        hidden: view.hidden.includes(category)
          ? view.hidden.filter((each) => each !== category)
          : [...view.hidden, category],
      }),
    showAll: () => change({ ...view, hidden: [] }),
    /** Shows every repository of the config and every category, and forgets the stored choices. */
    reset: () => {
      change(WHOLE);
      setAdded([]);
      setToast(null);
    },
  };
}

/** The page's choices and their changes. */
export type StoredView = ReturnType<typeof useStoredView>;
