import type { UnitDetail, WorkspaceRow } from "@/api/workspaces";

/**
 * How a unit's dot draws: running, starting, stopping or restarting,
 * failed, or anything else, such as stopped or finished.
 */
export type Tone = "on" | "wait" | "bad" | "off";

/** A unit's state and exit code, as both pages have them. */
type UnitLike = { state: string; code?: number | null | undefined };

/** The states in which mxv is starting, stopping or restarting a unit, in the order a card names them. */
const changing: readonly string[] = ["starting", "stopping", "restarting"];

/** Returns whether `unit` exited with 0, which mxv counts as finished, not as a problem. */
function finished(unit: UnitLike): boolean {
  return unit.state === "exited" && unit.code === 0;
}

/**
 * Returns the tone of `unit`: running is on, changing is amber, and an
 * exit is failed unless its code is 0, as mxv counts problems.
 */
function toneOf(unit: UnitLike): Tone {
  if (unit.state === "running") {
    return "on";
  }
  if (changing.includes(unit.state)) {
    return "wait";
  }
  return unit.state === "exited" && !finished(unit) ? "bad" : "off";
}

/**
 * Returns a card's Units line: how many units run out of those declared,
 * then how many finished, are starting, stopping or restarting, or failed;
 * "stopped" when none runs or changes, "none declared", or "units unknown"
 * with mxv's code when its status of the workspace failed or the manifest
 * is broken.
 */
export function unitsLine(row: WorkspaceRow): string {
  if (row.running === null || row.declared === null) {
    const code = row.status_error?.code ?? null;
    return code === null ? "units unknown" : `units unknown · ${code}`;
  }
  if (row.declared === 0) {
    return "none declared";
  }
  const units = row.units ?? [];
  const count = (test: (unit: UnitLike) => boolean) => units.filter(test).length;
  const moving = changing.map((state) => [state, count((unit) => unit.state === state)] as const);
  if (row.running === 0 && moving.every(([, n]) => n === 0)) {
    return "stopped";
  }
  const parts = [
    `${row.running} of ${row.declared} running`,
    ...[
      ["finished", count(finished)] as const,
      ...moving,
      ["failed", count((unit) => toneOf(unit) === "bad")] as const,
    ]
      .filter(([, n]) => n > 0)
      .map(([word, n]) => `${n} ${word}`),
  ];
  return parts.join(", ");
}

/** Returns one dot per unit of a card, in mxv's order, or none when the units are unknown. */
export function dotsOf(row: WorkspaceRow): Tone[] {
  return (row.units ?? []).map(toneOf);
}

/**
 * Returns a card's Routes: each route that the proxy serves, by its host
 * name, or else each host port of the workspace on 127.0.0.1 in the order
 * of the ports' names.
 */
export function addressesOf(row: WorkspaceRow): string[] {
  if (row.routes.length > 0) {
    return row.routes.map((route) => hostOf(route.url));
  }
  return Object.keys(row.ports)
    .sort()
    .map((name) => `127.0.0.1:${row.ports[name]}`);
}

/** Returns the host of `url`, or `url` itself when it does not parse. */
function hostOf(url: string): string {
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
}

/**
 * Returns the State column's words for a unit: "ready" for a running unit
 * that passed its readiness check, "finished" for one that exited with 0,
 * its exit code or signal for another exited one, and mxv's own word
 * otherwise.
 */
export function unitWord(unit: UnitDetail): string {
  if (unit.state === "running") {
    return unit.ready === false ? "running, not ready" : "ready";
  }
  if (unit.state === "exited") {
    if (finished(unit)) {
      return "finished";
    }
    if (unit.code !== null) {
      return `exited with ${unit.code}`;
    }
    if (unit.signal !== null) {
      return `exited on signal ${unit.signal}`;
    }
  }
  return unit.state;
}

/** Returns the tone of a unit's dot in the units table. */
export function unitTone(unit: UnitDetail): Tone {
  return toneOf(unit);
}
