// Moved from __tests__/unit/lab/ into lab/start/ when that folder passed 16 files; behaviour-preserving.
// The Start view's planning answer (apps/render/shell/startanswer.ts): Compare's own lab-size study
// measured in place on the work and lab set up, what to ask next under it, and a study still
// measuring stopped when the answer is left. The study itself is sizeview.ts's, tested there.
import { describe, expect, it, vi } from "vitest";

vi.mock("../../../../apps/analysis/sizeview.js", () => ({ showSize: vi.fn() }));
vi.mock("../../../../apps/analysis/client.js", () => ({ stopStudy: vi.fn() }));
vi.mock("../../../../apps/analysis/ranking.js", () => ({ currentBase: vi.fn(() => ({ base: true })) }));
const heard: ((d: unknown) => void)[] = [];
vi.mock("../../../../apps/render/state.js", () => ({ onRunApplied: (fn: (d: unknown) => void) => heard.push(fn) }));

const { showSize } = await import("../../../../apps/analysis/sizeview.js");
const { stopStudy } = await import("../../../../apps/analysis/client.js");
const { haveView, leaveAnswer, planView } = await import("../../../../apps/render/shell/startanswer.js");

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
});
