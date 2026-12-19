// The installed app (#6): its server has no source checkout, so it cannot bring a fleet up. It
// says so at /api/host, and the page then offers neither Deploy nor Logs, as the static page
// does; a host with a checkout, or one that does not answer, keeps both.
import { readFileSync } from "node:fs";
import { afterEach, describe, expect, it, vi } from "vitest";
import { setCheckout, sheetShown } from "../../../lib/staticmode.js";
import { askHost, openSheet, registerSheet } from "../../../apps/render/shell/sheets.js";

afterEach(() => {
  setCheckout(true);
  vi.unstubAllGlobals();
});

function page(): HTMLElement[] {
  const html = readFileSync("index.html", "utf8");
  const button = (id: string) => new RegExp(`<button[^>]*data-sheet="${id}"[^]*?</button>`).exec(html)![0];
  document.body.innerHTML = button("deploy") + button("logs") + '<div id="sheet"><div id="sheet-title"></div>' +
    '<div id="sheet-lead"></div><div id="sheet-actions"></div><button id="sheet-done"></button><div id="sheet-body"></div></div>';
  for (const id of ["deploy", "logs"]) registerSheet({ id, title: id, pane: document.createElement("div") });
  return [...document.querySelectorAll<HTMLElement>('[data-sheet="deploy"], [data-sheet="logs"]')];
}

function host(answer: unknown, ok = true): void {
  vi.stubGlobal("fetch", vi.fn(async () => new Response(JSON.stringify(answer), { status: ok ? 200 : 500 })));
}

describe("a host with no checkout", () => {
  it("withdraws Deploy and Logs, and closes the one that is open", async () => {
    const buttons = page();
    openSheet("deploy");
    expect(document.body.classList.contains("sheet-open")).toBe(true);
    host({ checkout: false });
    await askHost();
    expect(buttons.length).toBe(2);
    expect(buttons.filter((b) => !b.hidden)).toEqual([]);
    expect(document.body.classList.contains("sheet-open")).toBe(false);
    openSheet("logs");
    expect(document.body.classList.contains("sheet-open")).toBe(false);
    expect(sheetShown("work")).toBe(true);
  });
});

describe("a host with a checkout, or no answer", () => {
  it("keeps both", async () => {
    const buttons = page();
    host({ checkout: true });
    await askHost();
    host("no", false);
    await askHost();
    expect(buttons.filter((b) => b.hidden)).toEqual([]);
    expect(sheetShown("deploy") && sheetShown("logs")).toBe(true);
  });
});
