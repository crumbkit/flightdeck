import { createContext, useContext } from "react";

// What the Journeys pages keep in the page's address. lib/place.ts, which
// the first load carries, keeps the Journeys page's query as one string,
// and this file, which loads with the Journeys page, reads it, so the
// first load stays within its size budget.

/**
 * The Journeys page's address: the board it shows, `null` for the board
 * flightdeck started on, the filter's words, whether only journeys that
 * failed or have not run show, and the selected journey's path. A journey
 * run's page adds the run's steps record in its evidence.
 */
export type Address = {
  board: string | null;
  q: string;
  only: boolean;
  selected: string | null;
  evidence: string | null;
};

/** The word that the address keeps for the Failed or not run button. */
const onlyWord = "failed-or-not-run";

/** Returns the value of `key` in `query`, or null when it is absent or empty. */
function value(query: URLSearchParams, key: string): string | null {
  const found = query.get(key);
  return found === null || found === "" ? null : found;
}

/** Reads the Journeys page's query, the part of the fragment after `?`. */
export function addressOf(query: string): Address {
  const params = new URLSearchParams(query);
  return {
    board: value(params, "board"),
    q: params.get("q") ?? "",
    only: params.get("only") === onlyWord,
    // A journey run's page names its journey as `journey`.
    selected: value(params, "selected") ?? value(params, "journey"),
    evidence: value(params, "evidence"),
  };
}

/** Returns `values` as a query, leaving out each one that is null or empty. */
function queryOf(values: [string, string | null][]): string {
  const kept = values.filter((entry): entry is [string, string] => (entry[1] ?? "") !== "");
  return kept.length === 0 ? "" : `?${new URLSearchParams(kept).toString()}`;
}

/** Returns the fragment of the Journeys page at `address`. */
export function journeysHref(address: Partial<Address>): string {
  return `#/journeys${queryOf([
    ["board", address.board ?? null],
    ["q", address.q ?? null],
    ["only", address.only === true ? onlyWord : null],
    ["selected", address.selected ?? null],
  ])}`;
}

/** Returns the fragment of the page of the run `evidence` of the journey `journey` on `board`. */
export function runHref(board: string | null, journey: string, evidence: string): string {
  return `#/journeys/run${queryOf([
    ["board", board],
    ["journey", journey],
    ["evidence", evidence],
  ])}`;
}

/**
 * Moves the page to `href` in place of the current address, so a filter
 * typed one letter at a time leaves one entry in the browser's history.
 */
export function replaceWith(href: string): void {
  window.location.replace(href);
}

/** The board that the Journeys page shows, `null` for the start board. */
export const ShownBoard = createContext<string | null>(null);

/** Returns the board that the Journeys page shows, `null` for the start board. */
export function useBoard(): string | null {
  return useContext(ShownBoard);
}
