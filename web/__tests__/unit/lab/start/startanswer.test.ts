// Moved from __tests__/unit/lab/ into lab/start/ when that folder passed 16 files; behaviour-preserving.
// The Start view's planning answer (apps/render/shell/startanswer.ts): Compare's own lab-size study
// measured in place on the work and lab set up, what to ask next under it, and a study still
// measuring stopped when the answer is left. The study itself is sizeview.ts's, tested there.
import { describe, expect, it, vi } from "vitest";

vi.mock("../../../../apps/analysis/sizeview.js", () => ({ showSize: vi.fn() }));
vi.mock("../../../../apps/analysis/client.js", () => ({ stopStudy: vi.fn() }));
vi.mock("../../../../apps/analysis/ranking.js", () => ({ currentBase: vi.fn(() => ({ base: true })) }));

const { showSize } = await import("../../../../apps/analysis/sizeview.js");
const { stopStudy } = await import("../../../../apps/analysis/client.js");
const { leaveAnswer, planView } = await import("../../../../apps/render/shell/startanswer.js");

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
});
