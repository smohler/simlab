// Moved from __tests__/unit/lab/ into lab/start/ when that folder passed 16 files; behaviour-preserving.
// The Start view's answer for a lab (apps/render/shell/startanswer.ts): the week on screen as three
// tiles (how long results took, the time at twice the work from the engine's load study, how busy
// each kind was); what to ask next of its busiest kind; a what-if run once and load-studied, drawn
// over the same tiles as "now → then"; a refusal said; a study still measuring stopped when left.
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Lab } from "../../../../lib/labmodel.js";
import type { LoadRow } from "../../../../lib/analysis/sizing.js";
import { base, summary } from "../../analysis/fixtures.js";

type Heard = { row: (r: LoadRow) => void; end: (why?: string) => void };
const studies: { study: { kind: string; job: { lab: Lab | null } }; heard: Heard }[] = [];
vi.mock("../../../../apps/analysis/client.js", () => ({ runStudy: (study: never, heard: Heard) => studies.push({ study, heard }), stopStudy: vi.fn(), runLatest: vi.fn() }));
const lab: Lab = { lab: { name: "Mine" }, transit: {}, bench: [{ name: "Bench 1", instruments: [{ name: "LH 1", capacity: "multi", duration: "short", type: "Liquid handler" }, { name: "Inc 1", capacity: "single", duration: "long", type: "Incubator" }] }] };
vi.mock("../../../../apps/analysis/ranking.js", () => ({ currentBase: () => base({ lab }) }));
const heard: ((d: unknown) => void)[] = [];
vi.mock("../../../../apps/render/state.js", () => ({ onRunApplied: (fn: (d: unknown) => void) => heard.push(fn) }));
vi.mock("../../../../apps/render/shell/router.js", () => ({ showView: vi.fn() }));
vi.mock("../../../../apps/render/shell/sheets.js", () => ({ closeSheet: vi.fn() }));

const { runLatest, stopStudy } = await import("../../../../apps/analysis/client.js");
const { showView } = await import("../../../../apps/render/shell/router.js");
const { haveView, leaveAnswer } = await import("../../../../apps/render/shell/startanswer.js");

const results = {
  experiments: [{ requested: 0, finish: 60 }, { requested: 10, finish: 40 }, { requested: 20, finish: 140 }],
  type_use: [{ class: "Multi/Short", type: "Liquid handler", instruments: 2, busy_pct: 81.6 }, { class: "Single/Long", type: "Incubator", instruments: 1, busy_pct: 20 }],
};
const row = (title: string, _tip: string, _id: string, act: () => void): HTMLElement => {
  const b = document.createElement("button");
  b.className = "q-title";
  b.textContent = title;
  b.addEventListener("click", act);
  return b;
};
const point = (multiple: number, avg: number): LoadRow => ({ goal: "time_to_result", row: { point: { multiple, figures: { experiments: 100 * multiple, avg_result_time: avg } as never, busiest: null, short: [] }, of: 100, window: "a week", timed: null } });
const tiles = (v: HTMLElement) => [...v.querySelectorAll(".answer-tile")];
const figs = (v: HTMLElement) => tiles(v).map((t) => t.querySelector(".answer-fig")?.textContent);
const click = (v: HTMLElement, title: string) => [...v.querySelectorAll<HTMLElement>(".q-title")].find((b) => b.textContent === title)!.click();

describe("the Start view's answer for a lab", () => {
  beforeEach(() => void (studies.length = 0));

  it("says when no week has run yet", () => {
    expect(haveView(row).querySelector(".answer-tiles")?.textContent).toBe("No week has run yet.");
    expect(studies.length).toBe(0);
  });

  it("says the week in three tiles, the time at twice the work from the load study, then what next of its busiest kind", () => {
    heard.forEach((fn) => fn({ results }));
    const view = haveView(row);
    expect(studies[0].study.kind).toBe("load");
    expect(figs(view)).toEqual(["70 min", "…", undefined]);
    studies[0].heard.row(point(1, 60));
    studies[0].heard.row(point(2, 180));
    studies[0].heard.end();
    expect(figs(view)).toEqual(["70 min", "3.0 h", undefined]);
    expect([...tiles(view)[1].querySelectorAll("text.answer-name")].map((t) => t.textContent)).toContain("you");
    expect([...view.querySelectorAll(".answer-busy")].map((r) => r.textContent)).toEqual(["Liquid handler82%", "Incubator20%"]);
    expect([...view.querySelectorAll(".q-title")].map((b) => b.textContent)).toEqual(["What if the liquid handler fails?", "What if there were one more liquid handler?", "Watch the week"]);
    click(view, "Watch the week");
    expect(vi.mocked(showView)).toHaveBeenCalledWith("lab");
  });

  it("runs a what-if once its own study is done, load-studies it, and reads each tile now → then", async () => {
    heard.forEach((fn) => fn({ results }));
    const view = haveView(row);
    studies[0].heard.row(point(2, 180));
    const then = summary({ result_times: [100, 200], type_use: [{ class: "Multi/Short", type: "Liquid handler", instruments: 2, busy_pct: 40 }] });
    vi.mocked(runLatest).mockResolvedValueOnce([then]);
    click(view, "What if the liquid handler fails?");
    expect([studies.length, view.querySelector(".answer-whatif-bar")?.textContent]).toEqual([1, "What if the liquid handler fails?Clear"]);
    studies[0].heard.end();
    const job = vi.mocked(runLatest).mock.calls.at(-1)![1][0];
    expect(job.lab!.bench[0].instruments.map((i) => i.fail_rate)).toEqual([0.2, undefined]);
    expect([studies.length, studies[1].study.job.lab]).toEqual([2, job.lab]);
    await vi.waitFor(() => expect(figs(view)[0]).toBe("70 min → 2.5 h"));
    studies[1].heard.row(point(2, 600));
    expect(figs(view)[1]).toBe("3.0 h → 10.0 h");
    expect(view.querySelector(".answer-busy")?.textContent).toBe("Liquid handler82% → 40%");
    expect(view.querySelectorAll(".answer-then").length).toBe(2);
  });

  it("says why when the what-if's week does not run", async () => {
    heard.forEach((fn) => fn({ results }));
    const view = haveView(row);
    studies[0].heard.end();
    vi.mocked(runLatest).mockResolvedValueOnce([{ error: "no trash" }]);
    click(view, "What if there were one more liquid handler?");
    await vi.waitFor(() => expect(view.querySelector(".cmp-sub")?.textContent).toBe("This lab does not run as set: no trash."));
  });

  it("stops a study still measuring when it is left", () => {
    vi.mocked(stopStudy).mockClear();
    leaveAnswer();
    expect(stopStudy).toHaveBeenCalledTimes(1);
  });
});
