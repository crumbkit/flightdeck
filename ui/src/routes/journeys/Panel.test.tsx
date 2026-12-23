import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { JourneyRun } from "@/api/journeys";
import { makeQueryClient } from "@/queryClient";
import type { Found } from "./model";
import { Panel } from "./Panel";

const journey = "/journeys/desk/answer-a-letter.md";
const signIn = "/journeys/desk/steps/sign-in.md";
const evidence = "/suites/journeys-desk/evidence/r1/answer-a-letter/steps";

const records: Record<string, string> = {
  [journey]: `---
$type: journeys/journey/v1
title: A clerk answers a letter
---

## Steps

use: ${signIn} clerk=ada

### 1. See the letter waiting

### 2. Send the answer
`,
  [signIn]: `---
$type: journeys/steps/v1
title: A clerk signs in
---

## Steps

### Sign in as {clerk}
`,
};

/** The run: the shared sign-in step first, then the journey's two steps, the first of which failed. */
const run: JourneyRun = {
  evidence,
  journey,
  started: "2026-12-22T23:52:00Z",
  finished: "2026-12-22T23:52:30Z",
  folder: null,
  committed: 0,
  kept_here: null,
  vars: {},
  steps: [
    ["before", "pass", null],
    ["sign-in-as-ada", "pass", signIn],
    ["see-the-letter-waiting", "fail", null],
    ["send-the-answer", "unjudged", null],
  ].map(([id, verdict, source]) => ({
    id: id ?? "",
    verdict: verdict ?? "",
    reason: null,
    cause: null,
    source: source ?? null,
    checks: [],
    commands: [],
    shots: [{ file: `${id}.png`, from: null, why: "no-folder" }],
  })),
};

const found: Found = {
  app: { app: "desk", folder: "/journeys/desk", journeys: 1, tree: [], gaps: null, problems: [] },
  entry: "/",
  node: {
    kind: "journey",
    name: "answer-a-letter",
    path: journey,
    title: "A clerk answers a letter",
    journeys: 1,
    children: [],
    journey: {
      surface: "web",
      changes: "writes",
      last: {
        run: "/suites/journeys-desk/runs/r1",
        outcome: "fail",
        finished: "2026-12-22T23:52:30Z",
        note: "environment defect at step see-the-letter-waiting: see: cell",
        evidence,
      },
    },
  },
};

/** Answers the record and run routes; the run's answer is `runReply`. */
function stubServer(runReply: () => Response) {
  vi.stubGlobal("fetch", async (path: string) => {
    if (path.startsWith("/api/journeys/run?")) {
      return runReply();
    }
    const asked = new URLSearchParams(path.split("?")[1]).get("path") ?? "";
    return Response.json({
      schema: "flightdeck/journey-record/v1",
      path: asked,
      text: records[asked] ?? "",
    });
  });
}

function renderPanel() {
  return render(
    <QueryClientProvider client={makeQueryClient()}>
      <Panel found={found} />
    </QueryClientProvider>,
  );
}

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("the selected journey's panel", () => {
  it("gives each step its position in the run in the Last run box, the filmstrip and the steps", async () => {
    stubServer(() => Response.json({ schema: "flightdeck/journey-run/v1", ...run }));
    renderPanel();

    expect(await screen.findByText("Failed at step 2; the environment was at fault")).toBeVisible();
    const strip = await screen.findByRole("list", { name: "Filmstrip" });
    expect(within(strip).getByText(/2\. See the letter waiting/)).toBeVisible();
    const steps = screen.getByText("See the letter waiting", { selector: ".jr-t" }).closest("li");
    expect(steps).toHaveTextContent(/^2\./);
    const shared = await screen.findByText("Sign in as {clerk}", { selector: ".jr-t" });
    expect(shared.closest("li")).toHaveTextContent(/^1\./);
    const last = screen.getByText("Send the answer", { selector: ".jr-t" }).closest("li");
    expect(last).toHaveTextContent(/^3\./);
  });

  it("names the failed step by its title and numbers no step when the run cannot be read", async () => {
    stubServer(() =>
      Response.json(
        { schema: "crumbkit/failure/v1", code: "flightdeck::journeys::not_found", message: "gone" },
        { status: 404 },
      ),
    );
    renderPanel();

    expect(
      await screen.findByText("Failed at “See the letter waiting”; the environment was at fault"),
    ).toBeVisible();
    const step = screen.getByText("See the letter waiting", { selector: ".jr-t" }).closest("li");
    expect(step).not.toHaveTextContent(/\d\./);
  });
});
