// What the Compliance site's acceptance tests share: the page the build
// writes with a sample document inside it, and the pixel comparison with a
// signed artboard.
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import type { Page } from "@playwright/test";

/** The ui folder. */
export const ui = fileURLToPath(new URL("../..", import.meta.url));

/** The signed artboards, kept as text. */
export const artboards = join(ui, "tests/fixtures/compliance/artboards");

/**
 * Writes the built page with `json` inside it, as src/compliance/site.rs
 * writes a document, and returns its path. The sample draws the signed
 * artboards' repositories, which the binary's fixtures do not hold.
 */
export function pageWith(json: unknown): string {
  const template = readFileSync(join(ui, "dist/compliance.html"), "utf8");
  const element = `<script type="application/json" id="compliance-document">${JSON.stringify(
    json,
  ).replaceAll("<", "\\u003c")}</script>`;
  const out = mkdtempSync(join(tmpdir(), "compliance-sample-"));
  const path = join(out, "compliance.html");
  writeFileSync(
    path,
    template.replace("<!--flightdeck:compliance-document-->", () => element),
  );
  return path;
}

/**
 * Returns the share of pixels that differ between two PNG screenshots, over
 * the area both cover: a pixel differs when a channel is more than 48 of 255
 * apart. The comparison runs in the page, which decodes the images.
 */
export async function differingShare(page: Page, a: Buffer, b: Buffer): Promise<number> {
  return page.evaluate(
    async ([first, second]) => {
      const load = async (base64: string) => {
        const image = new Image();
        image.src = `data:image/png;base64,${base64}`;
        await image.decode();
        return image;
      };
      const [one, two] = await Promise.all([load(first), load(second)]);
      const width = Math.min(one.width, two.width);
      const height = Math.min(one.height, two.height);
      const pixels = (image: HTMLImageElement) => {
        const canvas = document.createElement("canvas");
        canvas.width = width;
        canvas.height = height;
        const context = canvas.getContext("2d");
        if (context === null) throw new Error("no canvas");
        context.drawImage(image, 0, 0);
        return context.getImageData(0, 0, width, height).data;
      };
      const p = pixels(one);
      const q = pixels(two);
      let differ = 0;
      for (let at = 0; at < p.length; at += 4) {
        for (let channel = 0; channel < 3; channel += 1) {
          if (Math.abs((p[at + channel] ?? 0) - (q[at + channel] ?? 0)) > 48) {
            differ += 1;
            break;
          }
        }
      }
      return differ / (width * height);
    },
    [a.toString("base64"), b.toString("base64")] as const,
  );
}

/**
 * The most of a page's pixels that may differ from its artboard. The sample
 * holds fewer rules than the artboards show and words the build writes in
 * place of the artboards' sample sentences, so some rows and columns move.
 */
export const MOST_DIFFERING = 0.1;
