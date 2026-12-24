import { describe, expect, it } from "vitest";
import type { UnitDetail, WorkspaceRow } from "@/api/workspaces";
import { addressesOf, dotsOf, unitsLine, unitTone, unitWord } from "./workspaces";

/** A workspace row with two running units, to change one field at a time. */
const row: WorkspaceRow = {
  name: "reading-list",
  branch: "reading-list",
  checkouts: ["reading", "shelf"],
  ports: { web: 41001, api: 41002 },
  problem: null,
  routes: [{ route: "web", url: "https://web.reading-list.mxv.localhost", unit: "web" }],
  declared: 3,
  running: 2,
  pinned: false,
  units: [
    { name: "api", state: "running" },
    { name: "web", state: "running" },
    { name: "cache", state: "stopped" },
  ],
  status_error: null,
};

/** Returns `row` with `units`, counting the running ones as the server does. */
function withUnits(units: NonNullable<WorkspaceRow["units"]>): WorkspaceRow {
  const running = units.filter((one) => one.state === "running").length;
  return { ...row, units, declared: units.length, running };
}

/** A running, ready unit, to change one field at a time. */
const unit: UnitDetail = {
  name: "api",
  kind: "process",
  state: "running",
  ready: true,
  ports: ["READING_API_PORT=41002"],
  code: null,
  signal: null,
  reason: null,
  routes: [],
};

describe("unitsLine", () => {
  it("counts the running units out of the declared ones", () => {
    expect(unitsLine(row)).toBe("2 of 3 running");
  });

  it("says stopped when units are declared and none runs", () => {
    expect(unitsLine(withUnits([{ name: "api", state: "stopped" }]))).toBe("stopped");
  });

  it("names the units that finished beside the running ones", () => {
    const units = [
      { name: "api", state: "running" },
      { name: "web", state: "running" },
      { name: "worker", state: "running" },
      { name: "mxv-provision", state: "exited", code: 0 },
    ];

    expect(unitsLine(withUnits(units))).toBe("3 of 4 running, 1 finished");
  });

  it("names starting units and never calls their workspace stopped", () => {
    const units = [
      { name: "api", state: "starting" },
      { name: "web", state: "starting" },
    ];

    expect(unitsLine(withUnits(units))).toBe("0 of 2 running, 2 starting");
  });

  it("names a restarting unit and a failed one", () => {
    const units = [
      { name: "api", state: "running" },
      { name: "db", state: "restarting" },
      { name: "cache", state: "exited", code: 1 },
    ];

    expect(unitsLine(withUnits(units))).toBe("1 of 3 running, 1 restarting, 1 failed");
  });

  it("names a stopping unit", () => {
    const units = [
      { name: "api", state: "running" },
      { name: "web", state: "stopping" },
    ];

    expect(unitsLine(withUnits(units))).toBe("1 of 2 running, 1 stopping");
  });

  it("says none declared for a workspace without units", () => {
    expect(unitsLine({ ...row, running: 0, declared: 0, units: [] })).toBe("none declared");
  });

  it("says units unknown with mxv's code when its status failed", () => {
    const failed = {
      ...row,
      running: null,
      declared: null,
      units: null,
      status_error: { code: "mxv::manifest::invalid", message: "bad manifest" },
    };

    expect(unitsLine(failed)).toBe("units unknown · mxv::manifest::invalid");
    expect(unitsLine({ ...failed, status_error: { code: null, message: "timed out" } })).toBe(
      "units unknown",
    );
  });
});

describe("dotsOf", () => {
  it("draws a running unit filled, a failed one red, a changing one amber and any other hollow", () => {
    const units = [
      { name: "api", state: "running" },
      { name: "cache", state: "exited", code: 137 },
      { name: "lost", state: "exited", code: null },
      { name: "db", state: "starting" },
      { name: "queue", state: "stopping" },
      { name: "proxy", state: "restarting" },
      { name: "mxv-provision", state: "exited", code: 0 },
      { name: "web", state: "stopped" },
    ];

    expect(dotsOf({ ...row, units })).toEqual([
      "on",
      "bad",
      "bad",
      "wait",
      "wait",
      "wait",
      "off",
      "off",
    ]);
  });

  it("draws no dot for a workspace whose units are unknown", () => {
    expect(dotsOf({ ...row, units: null })).toEqual([]);
  });
});

describe("addressesOf", () => {
  it("gives the proxy's routes by host name, linked to their URL", () => {
    expect(addressesOf(row)).toEqual(["web.reading-list.mxv.localhost"]);
  });

  it("falls back to each host port on 127.0.0.1 in name order when the workspace has no route", () => {
    expect(addressesOf({ ...row, routes: [] })).toEqual(["127.0.0.1:41002", "127.0.0.1:41001"]);
  });

  it("gives nothing for a workspace with neither", () => {
    expect(addressesOf({ ...row, routes: [], ports: {} })).toEqual([]);
  });
});

describe("unitWord and unitTone", () => {
  it("call a running unit that passed its readiness check ready", () => {
    expect(unitWord(unit)).toBe("ready");
    expect(unitTone(unit)).toBe("on");
  });

  it("call a running unit that is not ready yet running, not ready", () => {
    expect(unitWord({ ...unit, ready: false })).toBe("running, not ready");
  });

  it("give an exited unit its exit code or signal and mark it failed", () => {
    const exited = { ...unit, state: "exited", ready: null, code: 137 };

    expect(unitWord(exited)).toBe("exited with 137");
    expect(unitWord({ ...exited, code: null, signal: 15 })).toBe("exited on signal 15");
    expect(unitTone(exited)).toBe("bad");
  });

  it("call a unit that exited with 0 finished and draw it hollow", () => {
    const finished = { ...unit, state: "exited", ready: null, code: 0 };

    expect(unitWord(finished)).toBe("finished");
    expect(unitTone(finished)).toBe("off");
  });

  it("draw a unit that exited on a signal as failed", () => {
    expect(unitTone({ ...unit, state: "exited", ready: null, signal: 9 })).toBe("bad");
  });

  it("give a changing unit mxv's word and an amber dot", () => {
    for (const state of ["starting", "stopping", "restarting"]) {
      const changing = { ...unit, state, ready: null };

      expect(unitWord(changing)).toBe(state);
      expect(unitTone(changing)).toBe("wait");
    }
  });

  it("give any other state as mxv words it", () => {
    const stopped = { ...unit, state: "stopped", ready: null };

    expect(unitWord(stopped)).toBe("stopped");
    expect(unitTone(stopped)).toBe("off");
  });
});
