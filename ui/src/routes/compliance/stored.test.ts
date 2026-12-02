import { renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { sampleDocument } from "../../../tests/fixtures/compliance/sample.ts";
import { KEPT, NOT_KEPT, useStoredView } from "./stored.ts";

afterEach(() => {
  vi.restoreAllMocks();
});

describe("the stored view's note before the reader changes anything", () => {
  it("a_refusing_browser_reads_not_kept_from_the_start", () => {
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new DOMException("refused", "SecurityError");
    });
    const { result } = renderHook(() => useStoredView(sampleDocument()));
    expect(result.current.keptNote).toBe(NOT_KEPT);
  });

  it("an_allowing_browser_reads_kept_from_the_start", () => {
    const { result } = renderHook(() => useStoredView(sampleDocument()));
    expect(result.current.keptNote).toBe(KEPT);
  });
});
