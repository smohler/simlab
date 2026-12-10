// The static build (#76, lib/staticmode.ts): a page with no simlab server behind it. Nothing it
// shows may need one: no Cloud, no Deploy or Logs, no server-only settings or docs, no host
// block in a bug report, and a run past the WASM ceilings is refused by name, never POSTed.
// `SIMLAB_STATIC` is a build-time define; here it is the global the bare name falls back to.
import { readFileSync } from "node:fs";
import { afterEach, describe, expect, it, vi } from "vitest";
import { isStatic, TOO_LARGE_FOR_BROWSER } from "../../../lib/staticmode.js";
import { fidelityMode, resetFidelityMode, setFidelityMode } from "../../../lib/fidelitymode.js";
import { settingsIn } from "../../../lib/settings/registry.js";
import { groupIndex } from "../../../lib/settings/filter.js";
import { body } from "../../../lib/bugreport/issue.js";
import { mountReport } from "../../../apps/report/dialog.js";
import { startSim } from "../../../apps/render/state.js";
import { openSheet, registerSheet } from "../../../apps/render/shell/sheets.js";
import { idleState, stubPanel } from "../deploy/harness.js";

const g = globalThis as { SIMLAB_STATIC?: string };

function build(kind: "static" | "served"): void {
  if (kind === "static") g.SIMLAB_STATIC = "1";
  else delete g.SIMLAB_STATIC;
}

afterEach(() => {
  build("served");
  resetFidelityMode();
  vi.unstubAllGlobals();
  vi.resetModules();
});

const runKeys = () => settingsIn("Run").map((s) => s.key);

describe("which build this is", () => {
  it("is the served one unless the define says 1", () => {
    expect(isStatic()).toBe(false);
    g.SIMLAB_STATIC = "";
    expect(isStatic()).toBe(false);
    build("static");
    expect(isStatic()).toBe(true);
  });
});

describe("settings", () => {
  it("leaves out the cloud's settings, and counts only what it shows", () => {
    expect(runKeys()).toEqual(expect.arrayContaining(["fidelity", "time_factor", "time_budget"]));
    const served = groupIndex()[0].count;
    build("static");
    expect(runKeys()).not.toEqual(expect.arrayContaining(["fidelity"]));
    expect(runKeys().filter((k) => ["fidelity", "time_factor", "time_budget"].includes(k))).toEqual([]);
    expect(groupIndex()[0].count).toBe(served - 3);
  });

  it("stays Local whatever asks for Cloud", () => {
    build("static");
    setFidelityMode("cloud");
    expect(fidelityMode()).toBe("local");
  });
});

describe("docs", () => {
  const HIDDEN = ["guide-local-cloud", "guide-deploy", "guide-logs", "guide-desktop", "fidelity", "time-factor", "time-budget"];

  it("has no entry about the server, the fleet or the desktop app, and no link to one", async () => {
    const served = await import("../../../lib/docs/index.js");
    expect(HIDDEN.every((id) => served.entryById(id))).toBe(true);
    vi.resetModules();
    build("static");
    const docs = await import("../../../lib/docs/index.js");
    expect(HIDDEN.filter((id) => docs.entryById(id))).toEqual([]);
    const links = docs.CHAPTERS.flatMap((c) => docs.chapterEntries(c.id)).flatMap((e) => e.see);
    expect(links.filter((id) => !docs.entryById(id))).toEqual([]);
  });
});

describe("a run past the WASM ceilings", () => {
  it("is refused by name, and nothing is sent", async () => {
    build("static");
    stubPanel({ total_experiments: 9000 });
    const fetch = vi.fn();
    vi.stubGlobal("fetch", fetch);
    const why = await startSim(idleState(), document.createElement("canvas"), 1);
    expect(why).toBe(TOO_LARGE_FOR_BROWSER);
    expect(fetch).not.toHaveBeenCalled();
  });
});

describe("the page", () => {
  it("has no Deploy or Logs button, and neither sheet opens", () => {
    const html = readFileSync("index.html", "utf8");
    const button = (id: string) => new RegExp(`<button[^>]*data-sheet="${id}"[^]*?</button>`).exec(html)![0];
    document.body.innerHTML = button("deploy") + button("logs");
    build("static");
    for (const id of ["deploy", "logs"]) registerSheet({ id, title: id, pane: document.createElement("div") });
    const buttons = [...document.querySelectorAll<HTMLElement>('[data-sheet="deploy"], [data-sheet="logs"]')];
    expect(buttons.length).toBe(2);
    expect(buttons.filter((b) => !b.hidden)).toEqual([]);
    openSheet("deploy");
    expect(document.body.classList.contains("sheet-open")).toBe(false);
  });

  it("does not ask a host it does not have for a bug report's output", async () => {
    const html = readFileSync("index.html", "utf8");
    document.body.innerHTML = /<button id="report-open"[^]*?<\/button>/.exec(html)![0] + /<dialog[^]*<\/dialog>/.exec(html)![0];
    mountReport();
    build("static");
    const fetch = vi.fn();
    vi.stubGlobal("fetch", fetch);
    document.getElementById("report-open")!.click();
    await Promise.resolve();
    expect(fetch).not.toHaveBeenCalled();
    const sent = new URL((document.getElementById("report-send") as HTMLAnchorElement).href).searchParams.get("body")!;
    expect(sent).not.toContain("Host output");
  });

  it("files a bug report with no host block when there is no host", () => {
    const report = { title: "t", said: "s", facts: [], trail: [] };
    expect(body(report)).not.toContain("Host output");
    expect(body({ ...report, host: ["fleet: up"] })).toContain("Host output");
  });
});
