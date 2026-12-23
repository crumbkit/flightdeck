// Draws the screenshots of the invented reading app's journey runs, which
// the fake board's evidence and the run folders under tests/fixtures/data
// hold. Every entry, title and word in them is invented. Run it from ui/,
// which has Playwright, then run journeys.py:
//
//   (cd ui && node ../tests/fixtures/board/fake/shots.mjs)
//   python3 tests/fixtures/board/fake/journeys.py
import { mkdirSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

// Playwright is ui/'s, so it is found from the folder the script runs in.
const { chromium } = createRequire(join(process.cwd(), "package.json"))("@playwright/test");

const here = dirname(fileURLToPath(import.meta.url));
const shots = join(here, "journeys", "shots");

const entries = [
  ["The lighthouse keeper's logbook", "6 min"],
  ["Tides of the northern harbour", "4 min"],
  ["A short history of rope", "9 min"],
];

/** Returns the page of today's list with `left` entries still to read. */
function today(left) {
  const rows = entries
    .slice(entries.length - left)
    .map(
      ([title, time]) =>
        `<li><a href="#">${title}</a><span>${time}</span><button>Mark read</button></li>`,
    )
    .join("");
  const count = left === 1 ? "1 entry to read" : `${left} entries to read`;
  return `<header><b>reading</b><nav>Today · Saved · Settings</nav></header>
<main><h1>Today</h1><p class="sub">${count}</p><ol>${rows}</ol></main>`;
}

/** Returns the page of one entry. */
function entry() {
  const [title, time] = entries[0];
  return `<header><b>reading</b><nav>Today · Saved · Settings</nav></header>
<main><p class="sub"><a href="#">← Today</a></p><h1>Entry</h1><h2>${title}</h2>
<p class="sub">${time} read</p>
<p>The keeper wrote the wind's direction at every change of watch, and the
colour of the sea at dawn. Most days the log has three lines. On the night of
the storm it has forty.</p>
<p>This entry is invented for flightdeck's tests.</p></main>`;
}

const style = `<style>
body{margin:0;font:15px/1.5 system-ui,sans-serif;background:#faf8f4;color:#23201c}
header{display:flex;gap:24px;align-items:center;padding:14px 28px;border-bottom:1px solid #e4ddd2;background:#fff}
header nav{color:#6d655b}
main{padding:24px 28px;max-width:760px}
h1{margin:0 0 4px;font-size:26px}h2{margin:12px 0 4px;font-size:19px}
.sub{color:#6d655b;margin:0 0 14px}
ol{list-style:none;margin:0;padding:0;display:flex;flex-direction:column;gap:8px}
li{display:flex;gap:16px;align-items:center;background:#fff;border:1px solid #e4ddd2;border-radius:6px;padding:12px 14px}
li a{flex:1;color:#1f4f7a;font-weight:600;text-decoration:none}
li span{color:#6d655b}
button{font:inherit;padding:4px 12px;border:1px solid #c9bfb1;border-radius:4px;background:#f3efe8}
</style>`;

const pages = {
  "today.png": today(3),
  "entry.png": entry(),
  "today-before.png": today(3),
  "today-after.png": today(2),
};

mkdirSync(shots, { recursive: true });
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 960, height: 600 } });
for (const [name, body] of Object.entries(pages)) {
  await page.setContent(`<!doctype html><html><head>${style}</head><body>${body}</body></html>`);
  await page.screenshot({ path: join(shots, name) });
}
await browser.close();
