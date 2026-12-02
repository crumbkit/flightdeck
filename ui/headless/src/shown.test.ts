import { describe, expect, it } from "vitest";
import { complianceAddress, complianceView } from "./compliance.ts";
import { matrixLayout } from "./shown.ts";
import { fixtureDocument } from "./testDocuments.ts";

const every = complianceAddress.parse("");

/** The keys of the rows a layout draws, in every section. */
function drawn(layout: ReturnType<typeof matrixLayout>): string[] {
  return layout.sections.flatMap((section) => section.rows.map((row) => row.key));
}

describe("the shared-rules filter over the shown repositories (artboard 69)", () => {
  const document = fixtureDocument();
  const view = complianceView(document, every, [0, 1]);

  it("a_row_reaching_one_shown_repository_is_left_out", () => {
    const layout = matrixLayout(view, { columns: [0, 1], rows: "shared", hidden: [] });
    expect(drawn(layout)).not.toContain("/rules/app/handlers repository");
    expect(drawn(layout)).toContain("/rules/docs/tree imposed");
    expect(layout.single.map((item) => item.key)).toContain("/rules/app/handlers repository");
    expect(layout.single.find((item) => item.key === "/rules/app/handlers repository")).toEqual({
      key: "/rules/app/handlers repository",
      name: "Keep the app's handlers in src",
      repository: "owner/app",
      word: "written",
    });
    expect(layout.caption).toBe(`${drawn(layout).length} rows reach both.`);
  });

  it("all_rules_lists_it", () => {
    const layout = matrixLayout(view, { columns: [0, 1], rows: "all", hidden: [] });
    expect(drawn(layout)).toContain("/rules/app/handlers repository");
    expect(layout.single).toEqual([]);
  });

  it("a column with no report reaches no row, so it shares none", () => {
    const layout = matrixLayout(complianceView(document, every, [0, 3]), {
      columns: [0, 3],
      rows: "shared",
      hidden: [],
    });
    expect(drawn(layout)).toEqual([]);
  });

  it("with more than two repositories, names the rows that reach one of them", () => {
    const layout = matrixLayout(complianceView(document, every, [0, 1, 2]), {
      columns: [0, 1, 2],
      rows: "shared",
      hidden: [],
    });
    expect(layout.caption).toMatch(
      /^\d+ rows reach two or more of them\. \d+ reach one and show on that repository's page\.$/,
    );
  });
});

describe("counts over the shown repositories (artboards 68 and 70)", () => {
  const document = fixtureDocument();

  it("counts_follow_shown_columns_and_ignore_hidden_categories", () => {
    const view = complianceView(document, every, [0, 1]);
    const count = (key: string) => view.tiles.find((tile) => tile.key === key)?.count;
    expect(count("failing")).toBe(9);
    expect(count("current")).toBe(7);
    expect(count("no_report")).toBe(0);
    expect(view.failing.count).toBe(9);
    expect(view.headline).toBe("9 checks fail in 2 repositories");
    const layout = matrixLayout(view, { columns: [0, 1], rows: "shared", hidden: ["suites"] });
    expect(drawn(layout).some((key) => key.startsWith("/suites/"))).toBe(false);
    expect(layout.hidden).toEqual([
      { category: "suites", text: "Suites are hidden · 1 row, 1 failing cell" },
    ]);
    expect(complianceView(document, every, [0, 1]).tiles).toEqual(view.tiles);
  });

  it("counts every repository when every one is shown, as the document does", () => {
    const view = complianceView(document, every);
    expect(view.tiles.find((tile) => tile.key === "failing")?.count).toBe(document.counts.failing);
  });

  it("gives each category its row count, and says how many rows are hidden", () => {
    const view = complianceView(document, every, [0, 1, 2]);
    const layout = matrixLayout(view, { columns: [0, 1, 2], rows: "all", hidden: ["written"] });
    const written = layout.categories.find((each) => each.category === "written");
    expect(written).toMatchObject({ label: "Written rules", shown: false });
    expect(written?.rows).toBeGreaterThan(0);
    expect(layout.caption).toBe(
      `${drawn(layout).length} rows shown. ${written?.rows} rows are in hidden categories.`,
    );
  });
});
