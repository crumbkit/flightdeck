import { afterEach, describe, expect, it, vi } from "vitest";
import { copyText } from "./clipboard";

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("copyText", () => {
  it("writes the text to the clipboard", async () => {
    const writeText = vi.fn(async (_text: string) => {});
    vi.stubGlobal("navigator", { clipboard: { writeText } });

    await copyText("board get /changes/one");

    expect(writeText).toHaveBeenCalledExactlyOnceWith("board get /changes/one");
  });

  it("rejects when the browser offers no clipboard", async () => {
    vi.stubGlobal("navigator", {});

    await expect(copyText("board get /changes/one")).rejects.toThrow(
      "This browser offers no clipboard.",
    );
  });

  it("rejects when the browser refuses the write", async () => {
    const writeText = vi.fn(async (_text: string) => {
      throw new Error("refused");
    });
    vi.stubGlobal("navigator", { clipboard: { writeText } });

    await expect(copyText("board get /changes/one")).rejects.toThrow("refused");
  });
});
