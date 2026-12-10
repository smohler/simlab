// The recorder: presses, choices, server answers and failures land in the trail; typed text and
// the report's own buttons do not; a recorded fetch answers exactly as the real one.
import { beforeEach, expect, it, vi } from "vitest";
import { KEEP, note, resetTrail, trail } from "../../../lib/bugreport/trail.js";
import { recorded, startRecording } from "../../../apps/report/record.js";
import { showAwaitingRun, showRunError } from "../../../apps/render/runstatus.js";

startRecording();
const said = () => trail().map((e) => e.text);

beforeEach(() => {
  resetTrail();
  document.body.innerHTML =
    `<button id="b"><span>Deploy fleet</span></button><dialog id="report"><button id="own">x</button></dialog>` +
    `<select id="rule"><option>fcfs</option><option>edf</option></select><input id="t" type="text" value="secret">`;
});

it("records a press on a control, even one whose handler throws or stops the event", () => {
  document.getElementById("b")!.addEventListener("click", (e) => e.stopImmediatePropagation());
  document.querySelector<HTMLElement>("#b span")!.click();
  expect(said()[0]).toContain('press button "Deploy fleet"');
});

it("records a chosen value, never typed text, never the report's own buttons", () => {
  const rule = document.getElementById("rule") as HTMLSelectElement;
  rule.value = "edf";
  rule.dispatchEvent(new Event("change", { bubbles: true }));
  document.getElementById("t")!.dispatchEvent(new Event("change", { bubbles: true }));
  document.getElementById("own")!.click();
  expect(said()).toHaveLength(1);
  expect(said()[0]).toContain("set rule = edf");
});

it("names the deploy verb and keeps the server's refusal, leaving the answer readable", async () => {
  const f = recorded(async () => new Response("port 8000 is taken", { status: 500 }));
  const res = await f("/api/deploy", { method: "POST", body: '{"verb":"up"}' });
  expect(await res.text()).toBe("port 8000 is taken");
  await vi.waitFor(() => expect(said().at(-1)).toMatch(/POST \/api\/deploy up -> 500 .*port 8000 is taken/));
});

it("passes a rejection on and records it; a poll that works leaves no line", async () => {
  await expect(recorded(async () => { throw new Error("offline"); })("/api/simulate")).rejects.toThrow("offline");
  expect(said().at(-1)).toContain("got no answer");
  resetTrail();
  await recorded(async () => new Response("{}"))("/api/console?since=3");
  await Promise.resolve();
  expect(said()).toEqual([]);
});

it("says which way a run left the screen", () => {
  const state = { simData: {}, playing: true } as any;
  showAwaitingRun(state, true);
  showRunError(state, "no fleet");
  expect(said()).toEqual(["run cleared from the screen: waiting for a cloud run", "no run on screen: no fleet"]);
});

it("keeps the newest lines, and they survive a reload", async () => {
  for (let i = 0; i < KEEP + 5; i++) note("did", `line ${i}`);
  expect(trail()).toHaveLength(KEEP);
  vi.resetModules();
  const again = await import("../../../lib/bugreport/trail.js");
  expect(again.trail().at(-1)!.text).toBe(`line ${KEEP + 4}`);
});
