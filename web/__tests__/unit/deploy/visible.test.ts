// S-148/S-144. NOT a layout test, and it cannot be one: vitest runs on happy-dom, which
// has no layout engine, so `getBoundingClientRect()` returns zeros and cannot tell a
// visible element from one pushed exactly one viewport below the fold. That gap is how
// the Deploy view shipped invisible while every offline assertion passed.
import { describe, it, expect } from "vitest";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

// Read from disk, not imported: Vite owns `.css` imports and hands back its own processed
// artifact, and `?raw` comes back empty. `process.cwd()` is `web/` when vitest runs.
const flat = (name: string): string =>
  readFileSync(resolve(process.cwd(), "src/styles", name), "utf8").replace(/\s+/g, " ");

describe("the deploy pane cannot push the lab off screen", () => {
  // S-144 kept the lab drawn beside Deploy. Deploy and Logs are sheets now: the sheet body
  // scrolls inside its own column, so no length of fleet answers or log lines can grow the
  // page, and the stage beside it keeps its height. Uncapped, either reproduces S-148.
  it("scrolls a sheet inside its column", () => {
    expect(flat("labview.css")).toMatch(
      /\.sheet-body \{ flex: 1 1 auto; min-height: 0; overflow-y: auto/,
    );
  });

  // The stage takes the height that is left, never its content's: a canvas sized off it
  // (canvas.ts) must not be able to push it taller.
  it("gives the stage the leftover height, not its content's", () => {
    expect(flat("labview.css")).toMatch(/\.stage \{ flex: 1 1 0; min-height: 0; overflow: hidden/);
  });

  // `.deploy-head` sets display:flex after preflight, so `hidden` alone loses on order.
  it("gives .deploy-head the companion rule its display:flex needs", () => {
    expect(flat("deploy.css")).toMatch(/\.deploy-head\[hidden\] \{ display: none/);
  });

  // Kept from S-148: the canvas's Tailwind `.block` beat `[hidden]` on order alone, and
  // anything else given a display utility will need the same 1-1-0 rule.
  it("still hides the canvas with a rule specific enough to beat Tailwind's .block", () => {
    expect(flat("labview.css")).toMatch(/#canvas\[hidden\] \{ display: none/);
  });
});
