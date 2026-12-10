// The dialog on the page's own markup: it opens with the trail in it whether or not the host
// answers, its link follows what is typed, and a fact that throws is reported, not fatal.
import { readFileSync } from "node:fs";
import { beforeEach, expect, it, vi } from "vitest";
import { note, resetTrail } from "../../../lib/bugreport/trail.js";
import { mountReport } from "../../../apps/report/dialog.js";
import { offerFacts } from "../../../apps/report/facts.js";

const $ = (id: string) => document.getElementById(id) as any;
const sent = () => new URL($("report-send").href).searchParams.get("body")!;

beforeEach(() => {
  resetTrail();
  const html = readFileSync("index.html", "utf8");
  document.body.innerHTML = /<button id="report-open"[^]*?<\/button>/.exec(html)![0] + /<dialog[^]*<\/dialog>/.exec(html)![0];
  mountReport();
});

it("carries the trail and the host's output, and follows what is typed", async () => {
  globalThis.fetch = vi.fn(async () => new Response('{"lines":["fleet: up failed"]}')) as any;
  note("did", "press Deploy");
  $("report-open").click();
  await vi.waitFor(() => expect(sent()).toContain("fleet: up failed"));
  $("report-said").value = "it vanished";
  $("report-said").dispatchEvent(new Event("input", { bubbles: true }));
  expect(sent()).toContain("it vanished");
  expect(sent()).toContain("press Deploy");
  expect($("report").open).toBe(true);
});

it("opens with a dead host and a broken page", async () => {
  globalThis.fetch = vi.fn(async () => { throw new Error("down"); }) as any;
  offerFacts(() => { throw new Error("store is gone"); });
  $("report-open").click();
  await vi.waitFor(() => expect(sent()).toContain("the host did not answer"));
  expect(sent()).toContain("store is gone");
});

// Issue #65: what is shown is what the link carries, and it is shown from the start. Before the
// fix the preview was the uncut report, folded away under "Included".
it("shows exactly what the link sends, open before anything is pressed", async () => {
  globalThis.fetch = vi.fn(async () => new Response(JSON.stringify({ lines: ["no bridge at /srv/acme/target/netbridge"] }))) as any;
  $("report-open").click();
  await vi.waitFor(() => expect(sent()).toContain("…/netbridge"));
  expect($("report-preview").textContent).toBe(sent());
  expect($("report-preview").textContent).not.toContain("acme");
  expect($("report-details").open).toBe(true);
});
