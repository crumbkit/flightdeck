import { expect, type Page } from "@playwright/test";
import { expectNoAccessibilityViolations } from "./checks";
import { type Served, test } from "./real";

// The page's address holds the launch code until the page removes it, so
// no trace is kept of these tests.
test.use({ trace: "off" });

async function signIn(page: Page, served: Served, tool = "shelf"): Promise<void> {
  await page.goto(served.opener);
  await expect(page.getByRole("region", { name: `Welcome to ${tool}` })).toBeVisible();
}

test("the opener page signs in, drops the launch code, and runs an example command", async ({
  page,
  served,
}) => {
  await signIn(page, served);
  expect(new URL(page.url()).hash).toBe("");

  await page.getByRole("button", { name: "Show books 2 and 5" }).click();

  const card = page.getByRole("region", { name: /^Run 1: shelf books show 2 5, exit 0/ });
  await expect(card).toBeVisible();
  await expect(card.getByRole("table")).toContainText("Middlemarch");
  await expectNoAccessibilityViolations(page);
});

test("⌘K finds a command, fills the composer, and streams a run", async ({ page, served }) => {
  await signIn(page, served);

  await page.keyboard.press("ControlOrMeta+k");
  const palette = page.getByRole("dialog", { name: "Find a command" });
  await palette.getByRole("combobox", { name: "Command" }).fill("Show books 2 and 5");
  await expect(palette.getByRole("option").first()).toContainText("books show");
  await page.keyboard.press("Enter");
  await expect(palette).toBeHidden();

  const composer = page.getByRole("form", { name: "Composer" });
  await composer.getByRole("button", { name: /^Run/ }).click();
  const card = page.getByRole("region", { name: /^Run 1: shelf books show 2 5, exit 0/ });
  await expect(card).toBeVisible();
  await expect(card.getByRole("table")).toContainText("Frankenstein");
});

test.describe("Usage view from usage.jsonl", () => {
  test.use({
    ranBefore: {
      runs: [
        ["books", "show", "2"],
        ["books", "list"],
      ],
    },
  });

  test("shows Figures, Steps, Sessions and Flags from the tool's usage log", async ({
    page,
    served,
  }) => {
    await signIn(page, served);
    const views = page.getByRole("navigation", { name: "Views" });
    await views.getByRole("button", { name: "Usage" }).click();

    const tabs = page.getByRole("navigation", { name: "Usage views" });
    await expect(tabs.getByRole("button")).toHaveText(["Figures", "Steps", "Sessions", "Flags"]);
    await expect(page.getByRole("table", { name: "Figures of each command" })).toContainText(
      "books show",
    );
    await expectNoAccessibilityViolations(page);
  });
});
