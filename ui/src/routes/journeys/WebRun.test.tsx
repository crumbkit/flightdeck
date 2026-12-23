import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { JourneyRun } from "@/api/journeys";
import { makeQueryClient } from "@/queryClient";
import reply from "../../../tests/fixtures/journeys.json";
import WebRun from "./WebRun";

const journey = "/journeys/reading/open-todays-reading.md";
const evidence = "/suites/journeys-reading/evidence/20261221T2200Z-0b9c/open-todays-reading/steps";

const record = `---
$type: journeys/journey/v1
title: A reader opens the page and sees today's entries
---

## Steps

### 1. Open the page

### 2. Read the first entry

### 3. Go back to today's list
`;

/** The run, with its first two steps' pictures from `from` and `why`. */
function runOf(from: string | null, why: string | null, folder: string | null): JourneyRun {
  const step = (id: string, shot: string | null) => ({
    id,
    verdict: "pass",
    reason: null,
    cause: null,
    source: null,
    checks: [{ line: 'see: heading "Today"', ok: true }],
    commands: [],
    shots: shot === null ? [] : [{ file: shot, from, why }],
  });
  return {
    evidence,
    journey,
    started: "2026-12-21T22:01:12Z",
    finished: "2026-12-21T22:01:30Z",
    folder,
    bytes: 0,
    vars: {},
    steps: [
      step("open-the-page", "today.png"),
      step("read-the-first-entry", "entry.png"),
      step("go-back-to-today-s-list", null),
    ],
  };
}

/** Answers the routes the page reads, with `run` as the run's evidence. */
function stubServer(run: JourneyRun) {
  vi.stubGlobal("fetch", async (path: string) => {
    if (path === "/api/journeys") {
      return Response.json(reply);
    }
    if (path.startsWith("/api/journeys/run?")) {
      return Response.json({ schema: "flightdeck/journey-run/v1", ...run });
    }
    if (path.startsWith("/api/journeys/shot?")) {
      const file = new URLSearchParams(path.split("?")[1]).get("file") ?? "";
      return new Response(new TextEncoder().encode(file), {
        headers: { "Content-Type": "image/png" },
      });
    }
    return Response.json({ schema: "flightdeck/journey-record/v1", path: journey, text: record });
  });
}

function renderPage() {
  return render(
    <QueryClientProvider client={makeQueryClient()}>
      <WebRun journey={journey} evidence={evidence} onSignedOut={() => {}} />
    </QueryClientProvider>,
  );
}

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("a web journey's run page", () => {
  it("names each frame by its step's title and shows the chosen step's large screenshot", async () => {
    stubServer(runOf("this-mac", null, "/home/reader/.local/share/journeys/home/reading/x/1"));
    renderPage();

    const strip = await screen.findByRole("list", { name: "Filmstrip" });
    const second = await within(strip).findByRole("button", { name: /2\. Read the first entry/ });
    await userEvent.click(second);

    expect(second).toHaveAttribute("aria-current", "true");
    const big = screen.getByRole("region", { name: "Step 2" });
    const picture = await within(big).findByRole("img", {
      name: "Step 2, Read the first entry, after the step",
    });
    expect(picture.getAttribute("src")).toBe(`data:image/png;base64,${btoa("entry.png")}`);
  });

  it("opens a failed run on its first step that did not pass, as the mockup opens on the step to look at", async () => {
    const run = runOf("this-mac", null, null);
    const second = run.steps[1];
    if (second !== undefined) {
      run.steps[1] = { ...second, verdict: "fail", cause: "product" };
    }
    stubServer(run);
    renderPage();

    expect(await screen.findByRole("region", { name: "Step 2" })).toBeVisible();
    expect(
      within(screen.getByRole("list", { name: "Filmstrip" })).getByRole("button", {
        name: /2\. Read the first entry/,
      }),
    ).toHaveAttribute("aria-current", "true");
  });

  it("says where passing steps' pictures come from only when one came from this Mac's run folder", async () => {
    stubServer(runOf("this-mac", null, "/runs/home/reading/open-todays-reading/1"));
    const { unmount } = renderPage();
    expect(
      await screen.findByText(/Screenshots of passing steps come from this Mac's run folder/),
    ).toBeVisible();
    unmount();

    stubServer(runOf(null, "no-folder", null));
    renderPage();
    await screen.findByRole("list", { name: "Filmstrip" });
    expect(screen.queryByText(/come from this Mac's run folder/)).toBeNull();
  });

  it("shows a frame with no picture as a box that says why", async () => {
    stubServer(runOf(null, "no-folder", null));
    renderPage();

    const big = await screen.findByRole("region", { name: "Step 1" });
    expect(
      within(big).getByRole("img", {
        name: "No screenshot on this Mac: Board keeps failed steps' screenshots only, and this run's folder is not here.",
      }),
    ).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: /3\. Go back to today's list/ }));
    expect(
      within(screen.getByRole("region", { name: "Step 3" })).getByRole("img", {
        name: "No screenshot: this step has no shot: line.",
      }),
    ).toBeVisible();
  });

  it("switches the large screenshot between fitting the column and its actual size", async () => {
    stubServer(runOf("this-mac", null, "/runs/x"));
    renderPage();

    const big = await screen.findByRole("region", { name: "Step 1" });
    const picture = await within(big).findByRole("img", { name: /Step 1/ });
    expect(picture).not.toHaveClass("jr-shot-actual");
    await userEvent.click(within(big).getByRole("button", { name: "Actual size" }));

    expect(within(big).getByRole("img", { name: /Step 1/ })).toHaveClass("jr-shot-actual");
  });
});
