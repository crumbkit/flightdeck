import { describe, expect, it } from "vitest";
import { complianceAddress, complianceView } from "./compliance.ts";
import { matrixLayout, sharedCaption } from "./shown.ts";
import { fixtureDocument, withTrial } from "./testDocuments.ts";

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

  it("a column with no report reaches no row, so the rows that reach one read column stay out", () => {
    const shared = matrixLayout(view, { columns: [0, 1], rows: "shared", hidden: [] });
    const withGone = matrixLayout(complianceView(document, every, [0, 1, 3]), {
      columns: [0, 1, 3],
      rows: "shared",
      hidden: [],
    });
    expect(withGone.single.map((item) => item.key)).toContain("/rules/app/handlers repository");
    expect(withGone.single.map((item) => item.key)).toEqual(shared.single.map((item) => item.key));
    expect(drawn(withGone)).toEqual(drawn(shared));
    expect(shared.single).toHaveLength(3);
  });

  it("stops filtering when fewer than two shown columns have a readable report", () => {
    const one = complianceView(document, every, [0, 3]);
    const layout = matrixLayout(one, { columns: [0, 3], rows: "shared", hidden: [] });
    const all = matrixLayout(one, { columns: [0, 3], rows: "all", hidden: [] });
    expect(layout.single).toEqual([]);
    expect(drawn(layout)).toEqual(drawn(all));
    expect(layout.caption).toBe("");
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

describe("the caption over the shared-rules matrix", () => {
  it("says one row reaches one repository and shows on its page", () => {
    expect(sharedCaption(13, 7, 1)).toBe(
      "13 rows reach two or more of them. 1 reaches one and shows on that repository's page.",
    );
  });

  it("says several rows reach one repository and show on its page", () => {
    expect(sharedCaption(13, 7, 21)).toBe(
      "13 rows reach two or more of them. 21 reach one and show on that repository's page.",
    );
  });
});

describe("counts over the shown repositories (artboards 68 and 70)", () => {
  const document = fixtureDocument();

  it("the_categories_menu_counts_the_rows_its_hidden_line_counts_on_shared_rules", () => {
    const view = complianceView(document, every, [0, 1, 2]);
    const layout = matrixLayout(view, { columns: [0, 1, 2], rows: "shared", hidden: ["written"] });
    const entry = layout.categories.find((each) => each.category === "written");
    const line = layout.hidden.find((each) => each.category === "written");
    expect(entry?.rows).toBeGreaterThan(0);
    expect(line?.text).toMatch(new RegExp(`· ${entry?.rows} rows?`));
    const all = matrixLayout(view, { columns: [0, 1, 2], rows: "all", hidden: ["written"] });
    expect(all.categories.find((each) => each.category === "written")?.rows).toBeGreaterThan(
      entry?.rows ?? 0,
    );
  });

  it("rows_shown_counts_the_trial_rows_the_matrix_draws", () => {
    const trial = withTrial(["/rules/rust/file-size"]);
    const view = complianceView(trial, every, [0, 1, 2]);
    const layout = matrixLayout(view, { columns: [0, 1, 2], rows: "shared", hidden: ["suites"] });
    expect(layout.trial.length).toBeGreaterThan(0);
    const sections = drawn(layout).length;
    expect(layout.caption).toMatch(
      new RegExp(`^${sections + layout.trial.length} rows? shown\\. `),
    );
    const menu = layout.categories
      .filter((each) => each.shown)
      .reduce((sum, each) => sum + each.rows, 0);
    expect(menu).toBe(sections + layout.trial.length);
  });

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

  it("says no repository is shown when the reader removes every one", () => {
    expect(complianceView(document, every, []).headline).toBe("No repository is shown");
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

  it("the_hidden_caption_and_each_hidden_line_count_the_same_rows_on_shared_rules", () => {
    const view = complianceView(document, every, [0, 1, 2]);
    const layout = matrixLayout(view, {
      columns: [0, 1, 2],
      rows: "shared",
      hidden: ["written", "suites"],
    });
    const lines = layout.hidden
      .map((line) => Number(/· (\d+) rows?/.exec(line.text)?.[1] ?? Number.NaN))
      .reduce((sum, rows) => sum + rows, 0);
    expect(layout.caption).toBe(
      `${drawn(layout).length} rows shown. ${lines} ${lines === 1 ? "row is" : "rows are"} in hidden categories.`,
    );
  });

  it("the_hidden_caption_on_all_rules_counts_every_hidden_row", () => {
    const view = complianceView(document, every, [0, 1, 2]);
    const layout = matrixLayout(view, { columns: [0, 1, 2], rows: "all", hidden: ["written"] });
    const line = layout.hidden.find((each) => each.category === "written");
    const rows = Number(/· (\d+) rows?/.exec(line?.text ?? "")?.[1]);
    expect(layout.caption).toContain(`${rows} rows are in hidden categories.`);
  });

  it("a_read_column_reaches_its_rows_whatever_its_cells_are_called", () => {
    const view = complianceView(document, every, [0, 1]);
    const renamed = {
      ...view,
      sections: view.sections.map((section) => ({
        ...section,
        rows: section.rows.map((row) => ({
          ...row,
          cells: row.cells.map((cell) =>
            cell.state === "absent" ? cell : { ...cell, word: "no report" },
          ),
        })),
      })),
    };
    const layout = matrixLayout(renamed, { columns: [0, 1], rows: "shared", hidden: [] });
    expect(drawn(layout)).toContain("/rules/docs/tree imposed");
  });
});
