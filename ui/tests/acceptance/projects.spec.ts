import { expect } from "@playwright/test";
import { boardProject, flightdeckProject, projectsList } from "../fixtures/projects";
import { expectNoAccessibilityViolations } from "./checks";
import { test } from "./real";

// The page's address holds the launch code until the page removes it, so
// no trace is kept of these tests.
test.use({ trace: "off", tool: "no tool" });

test("the rail's Projects lists the fake board's projects and opens one", async ({
  page,
  served,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const list = page.waitForResponse((response) => response.url().endsWith("/api/projects"));
  await page.goto(served.opener);
  expect(await (await list).json()).toEqual(projectsList);
  const views = page.getByRole("navigation", { name: "Views" });
  const projects = views.getByRole("link", { name: /^Projects/ });
  await expect(projects).toContainText("6 for you");

  await projects.click();

  await expect(
    page.getByRole("heading", {
      level: 1,
      name: "4 projects wait on you: 6 questions to answer and 1 change ready to land",
    }),
  ).toBeVisible();
  await expectNoAccessibilityViolations(page);

  const shown = page.waitForResponse((response) => response.url().endsWith("/api/projects/board"));
  await page
    .getByRole("region", { name: "crumbverse" })
    .getByRole("link", { name: "Board keeps typed records in git" })
    .click();
  expect(await (await shown).json()).toEqual(boardProject);
  await expect(
    page.getByRole("heading", {
      level: 1,
      name: "board has 2 questions for you, 1 change ready to land and 12 open tasks",
    }),
  ).toBeVisible();
  await expectNoAccessibilityViolations(page);
});

test("each section page of a project draws and passes axe", async ({ page, served }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto(served.opener);
  await page.getByRole("navigation", { name: "Views" }).waitFor();

  await page.evaluate(() => {
    window.location.hash = "#/projects/board/tasks";
  });
  await expect(page.getByRole("region", { name: "Selected task" })).toContainText(
    "Release Board 0.1.0 to colleagues",
  );
  await expectNoAccessibilityViolations(page);

  await page.evaluate(() => {
    window.location.hash = "#/projects/board/changes";
  });
  await expect(
    page.getByRole("heading", {
      level: 1,
      name: "1 change is ready to land and 1 waits on your approval",
    }),
  ).toBeVisible();
  await expectNoAccessibilityViolations(page);

  await page.evaluate(() => {
    window.location.hash = "#/projects/board/questions";
  });
  const card = page.getByRole("region", { name: "Approve the plan for typed refs on tasks?" });
  await card.getByRole("radio", { name: /^a\./ }).check();
  await expect(card).toContainText("Board then asks you for Touch ID");
  await expectNoAccessibilityViolations(page);

  await card.getByRole("button", { name: "Answer with a" }).click();
  await expect(card.getByRole("status")).toContainText("Ran board plans answer");
  await expect(card.getByRole("status")).toContainText(
    "Approved /changes/a-task-names-its-records-in-a-typed-refs-list.",
  );
});

test("a project whose sections Board cannot fill says so for each", async ({ page, served }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto(served.opener);
  await page.getByRole("navigation", { name: "Views" }).waitFor();
  const shown = page.waitForResponse((response) =>
    response.url().endsWith("/api/projects/flightdeck"),
  );

  await page.evaluate(() => {
    window.location.hash = "#/projects/flightdeck";
  });

  expect(await (await shown).json()).toEqual(flightdeckProject);
  await expect(page.getByRole("region", { name: "Changes" })).toContainText(
    "projects::changes::unlinked",
  );
  await expect(page.getByRole("region", { name: "Questions" })).toContainText(
    "plans::open::timeout",
  );
  await expect(page.getByRole("region", { name: "Questions" })).toContainText(
    "Board's plans plugin failed, so this poll has no questions.",
  );
  await expect(page.getByRole("button", { name: "Open the checkout" })).toHaveCount(0);
  await expectNoAccessibilityViolations(page);
});
