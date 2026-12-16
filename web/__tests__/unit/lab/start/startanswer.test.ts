// Moved from __tests__/unit/lab/ into lab/start/ when that folder passed 16 files; behaviour-preserving.
// The Start view's planning answer (apps/render/shell/startanswer.ts): Compare's own lab-size study
// measured in place on the work and lab set up, what to ask next under it, and a study still
// measuring stopped when the answer is left. The study itself is sizeview.ts's, tested there.
import { describe, expect, it, vi } from "vitest";

vi.mock("../../../../apps/analysis/sizeview.js", () => ({ showSize: vi.fn() }));
vi.mock("../../../../apps/analysis/client.js", () => ({ stopStudy: vi.fn(), runLatest: vi.fn() }));
vi.mock("../../../../apps/analysis/pairview.js", () => ({ paintPair: vi.fn() }));
vi.mock("../../../../lib/analysis/pairs.js", () => ({ failureJobs: vi.fn(() => ["today", "ten times"]), failurePair: vi.fn(() => ({ verdict: "Ten times the failures: 1% slower." })) }));
vi.mock("../../../../apps/analysis/ranking.js", () => ({ currentBase: vi.fn(() => ({ base: true })) }));
const heard: ((d: unknown) => void)[] = [];
vi.mock("../../../../apps/render/state.js", () => ({ onRunApplied: (fn: (d: unknown) => void) => heard.push(fn) }));

const { showSize } = await import("../../../../apps/analysis/sizeview.js");
const { runLatest, stopStudy } = await import("../../../../apps/analysis/client.js");
const { paintPair } = await import("../../../../apps/analysis/pairview.js");
const { failurePair } = await import("../../../../lib/analysis/pairs.js");
const { haveView, leaveAnswer, planView, showWhatIf } = await import("../../../../apps/render/shell/startanswer.js");

const results = {
  experiments: [{ requested: 0, finish: 60 }, { requested: 10, finish: 40 }, { requested: 20, finish: 140 }],
  type_use: [{ class: "Multi/Short", type: "Liquid handler", instruments: 2, busy_pct: 81.6 }, { class: "Single/Long", type: "Incubator", instruments: 1, busy_pct: 20 }],
};

describe("the Start view's planning answer", () => {
  it("measures the labs of every size for the work set up, says where it stands, and offers what next", () => {
    const next = document.createElement("button");
    const view = planView([next]);
    const [topic, base, host, say, again] = vi.mocked(showSize).mock.calls[0];
    expect([topic, base, view.contains(host as HTMLElement)]).toEqual(["need", { base: true }, true]);
    (say as (t: string) => void)("Measuring…");
    expect(view.querySelector(".cmp-sub")?.textContent).toBe("Measuring…");
    (again as () => void)();
    expect(showSize).toHaveBeenCalledTimes(2);
    expect(view.querySelector(".q-list")?.contains(next)).toBe(true);
  });

  it("stops a study still measuring when it is left", () => {
    leaveAnswer();
    expect(stopStudy).toHaveBeenCalledTimes(1);
  });

  it("says the week on the lab: how long results took, how busy each kind was, the work grown, then what next", () => {
    expect(haveView([]).querySelector(".answer-tiles")?.textContent).toBe("No week has run yet.");
    heard.forEach((fn) => fn({ results }));
    vi.mocked(showSize).mockClear();
    const next = document.createElement("button");
    const view = haveView([next]);
    expect([...view.querySelectorAll(".answer-fig")].map((f) => f.textContent)).toEqual(["70 min"]);
    expect(view.querySelector(".answer-tile .muted-text")?.textContent).toBe("9 in 10 within 2.0 h");
    expect([...view.querySelectorAll(".answer-busy")].map((r) => r.textContent)).toEqual(["Liquid handler82%", "Incubator20%"]);
    expect(vi.mocked(showSize).mock.calls[0][0]).toBe("load");
    expect(view.querySelector(".q-list")?.contains(next)).toBe(true);
  });

  it("runs the week with ten times the failures beside it as it is, and shows both on the answer", async () => {
    heard.forEach((fn) => fn({ results }));
    const view = haveView([]);
    document.body.append(view);
    const panel = view.querySelector<HTMLElement>(".answer-whatif")!;
    expect(panel.hidden).toBe(true);
    vi.mocked(runLatest).mockResolvedValueOnce([{ avg_time: 60 }, { avg_time: 61 }] as never);
    const done = showWhatIf("fail");
    expect([panel.hidden, panel.querySelector(".cmp-sub")?.textContent]).toEqual([false, "Running both weeks…"]);
    await done;
    expect(vi.mocked(runLatest).mock.calls.at(-1)).toEqual(["start-whatif", ["today", "ten times"]]);
    expect(vi.mocked(failurePair).mock.calls.at(-1)?.slice(0, 2)).toEqual([{ avg_time: 60 }, { avg_time: 61 }]);
    expect([panel.querySelector(".cmp-sub")?.textContent, vi.mocked(paintPair).mock.calls.length]).toEqual(["Ten times the failures: 1% slower.", 1]);
    [...panel.querySelectorAll("button")].find((b) => b.textContent === "Close")!.click();
    expect(panel.hidden).toBe(true);
    view.remove();
  });

  it("says why when a week does not run, and drops an answer superseded or left", async () => {
    const view = haveView([]);
    document.body.append(view);
    vi.mocked(runLatest).mockResolvedValueOnce([{ error: "no trash" }, { avg_time: 1 }] as never);
    await showWhatIf("fail");
    expect(view.querySelector(".answer-whatif .cmp-sub")?.textContent).toBe("This lab does not run as set: no trash.");
    let release: (v: unknown) => void = () => {};
    vi.mocked(runLatest).mockReturnValueOnce(new Promise((r) => (release = r)) as never);
    const first = showWhatIf("fail");
    view.remove();
    release([{ avg_time: 1 }, { avg_time: 2 }]);
    await first;
    expect(view.querySelector(".answer-whatif .cmp-sub")?.textContent).toBe("Running both weeks…");
  });
});
