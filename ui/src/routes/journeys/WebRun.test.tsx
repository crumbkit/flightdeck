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
    committed: 0,
    kept_here: null,
    vars: {},
    steps: [
      step("open-the-page", "today.png"),
      step("read-the-first-entry", "entry.png"),
      step("go-back-to-today-s-list", null),
    ],
  };
}

/** Answers the routes the page reads, with `run` as the run's evidence, and `shared` for any other record. */
function stubServer(
  run: JourneyRun,
  shared?: (path: string) => Promise<Response>,
  picture: (file: string) => string = (file) => file,
) {
  vi.stubGlobal("fetch", async (path: string) => {
    if (shared !== undefined && path.includes("steps%2F")) {
      return shared(path);
    }
    if (path === "/api/journeys") {
      return Response.json(reply);
    }
    if (path.startsWith("/api/journeys/run?")) {
      return Response.json({ schema: "flightdeck/journey-run/v1", ...run });
    }
    if (path.startsWith("/api/journeys/shot?")) {
      const file = new URLSearchParams(path.split("?")[1]).get("file") ?? "";
      return new Response(
        Uint8Array.from(picture(file), (char) => char.charCodeAt(0)),
        {
          headers: { "Content-Type": "image/png" },
        },
      );
    }
    return Response.json({ schema: "flightdeck/journey-record/v1", path: journey, text: record });
  });
}

function renderPage() {
  return render(
    <QueryClientProvider client={makeQueryClient()}>
      <WebRun
        query={new URLSearchParams({ journey, evidence }).toString()}
        onSignedOut={() => {}}
      />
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

  it("puts the box of an actual-size screenshot in the keyboard's reach", async () => {
    stubServer(runOf("this-mac", null, "/runs/x"));
    renderPage();

    const big = await screen.findByRole("region", { name: "Step 1" });
    await within(big).findByRole("img", { name: /Step 1/ });
    expect(screen.queryByRole("region", { name: "Step 1 at actual size" })).toBeNull();
    await userEvent.click(within(big).getByRole("button", { name: "Actual size" }));

    const box = screen.getByRole("region", { name: "Step 1 at actual size" });
    expect(box).toHaveAttribute("tabindex", "0");
    expect(within(box).getByRole("img", { name: /Step 1/ })).toBeVisible();
  });

  it("gives the screenshot's size, read from the picture itself, beside the step", async () => {
    const head =
      "\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR\x00\x00\x05\x00\x00\x00\x03\x20\x08\x06\x00\x00\x00";
    stubServer(runOf("this-mac", null, "/runs/x"), undefined, (file) =>
      file === "today.png" ? `${head}rest` : file,
    );
    renderPage();

    const big = await screen.findByRole("region", { name: "Step 1" });
    expect(await within(big).findByText("1280×800")).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: /2\. Read the first entry/ }));
    const second = screen.getByRole("region", { name: "Step 2" });
    await within(second).findByRole("img", { name: /Step 2/ });
    expect(within(second).queryByText(/×/)).toBeNull();
  });

  it("says a step is no longer in the journey only once its records are read and lack it", async () => {
    const run = runOf("this-mac", null, "/runs/x");
    const first = run.steps[0];
    if (first !== undefined) {
      run.steps[0] = { ...first, id: "a-step-taken-out" };
    }
    stubServer(run);
    renderPage();

    const big = await screen.findByRole("region", { name: "Step 1" });
    expect(
      await within(screen.getByRole("region", { name: "Checks" })).findByText(
        "This step is no longer in the journey.",
      ),
    ).toBeVisible();
    expect(within(big).getByText(/1\. a-step-taken-out/)).toBeVisible();
  });

  it("says nothing of a shared step while its record loads, and names the record when it cannot be read", async () => {
    const sharedRecord = record.replace(
      "### 1. Open the page",
      "use: /journeys/reading/steps/sign-in.md reader=ada\n\n### 1. Open the page",
    );
    const run = runOf("this-mac", null, "/runs/x");
    const first = run.steps[0];
    if (first !== undefined) {
      run.steps[0] = {
        ...first,
        id: "sign-in-as-ada",
        source: "/journeys/reading/steps/sign-in.md",
      };
    }
    let answer: (reply: Response) => void = () => {};
    stubServer(
      run,
      () =>
        new Promise((resolve) => {
          answer = resolve;
        }),
    );
    const fetched = globalThis.fetch;
    vi.stubGlobal("fetch", async (path: string) =>
      path.startsWith("/api/journeys/record?") && !path.includes("steps%2F")
        ? Response.json({
            schema: "flightdeck/journey-record/v1",
            path: journey,
            text: sharedRecord,
          })
        : fetched(path),
    );
    renderPage();

    const checks = await screen.findByRole("region", { name: "Checks" });
    expect(within(checks).queryByText(/no longer in the journey/)).toBeNull();
    expect(within(checks).queryByText(/could not be read/)).toBeNull();
    answer(
      Response.json({ code: "board_failed", message: "Board refused the read." }, { status: 502 }),
    );

    expect(
      await within(checks).findByText(
        /This step's title is not shown: \/journeys\/reading\/steps\/sign-in\.md could not be read\./,
      ),
    ).toBeVisible();
    expect(within(checks).queryByText(/no longer in the journey/)).toBeNull();
  });
});
