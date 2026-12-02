// The Compliance page's live choices (artboards 67 to 70): the repositories
// its reader took off the page and the categories he hid, kept in the
// browser for his next visit through the storage owner, and for this visit
// alone when the browser refuses. A repository added back on this visit is
// tinted until the next one, and its addition can be undone.
import type { ComplianceDocument } from "@crumbkit/flightdeck-headless/document";
import type { Category } from "@crumbkit/flightdeck-headless/shown";
import { useState } from "react";
import { type ComplianceView, canKeepView, clearView, readView, writeView } from "@/storage";

/** What the page says about where the choices are kept. */
export const KEPT = "Kept for your next visit.";

/** What the page says when the browser refuses to keep the choices. */
export const NOT_KEPT = "Not kept: this browser does not let the page store it";

/** Returns the page's choices for `document`'s imposed set, and the changes it can make to them. */
export function useStoredView(document: ComplianceDocument) {
  const set = document.imposed.name;
  const names = document.repositories.map((column) => column.name);
  const [view, setView] = useState<ComplianceView>(() => readView(set));
  const [kept, setKept] = useState(canKeepView);
  const [added, setAdded] = useState<readonly string[]>([]);
  const [toast, setToast] = useState<string | null>(null);
  const change = (next: ComplianceView) => {
    setView(next);
    setKept(writeView(set, next, names));
  };
  const removed = view.removed.filter((name) => names.includes(name));
  return {
    removed,
    hidden: view.hidden,
    added,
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
      clearView(set);
      setView({ removed: [], hidden: [] });
      setAdded([]);
      setToast(null);
    },
  };
}

/** The page's choices and their changes. */
export type StoredView = ReturnType<typeof useStoredView>;
