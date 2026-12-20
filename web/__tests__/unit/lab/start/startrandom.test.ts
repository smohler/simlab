// Moved from __tests__/unit/lab/ into lab/start/ when that folder passed 16 files; behaviour-preserving.
// The Start view's check for "Something different every time" (apps/render/shell/startrandom.ts):
// three of the engine's own experiments as plate lanes, the next three on "Draw three more", and
// a row per shape they are drawn from, each edited with All settings' control for it.
import { beforeEach, describe, expect, it, vi } from "vitest";
import { sample_dags } from "../../../../pkg/simlab_wasm.js";
import { resetStore } from "../../../../lib/settings/store.js";
import type { DagJson } from "../../../../lib/work/daglayout.js";
import { randomView } from "../../../../apps/render/shell/startrandom.js";

/** An experiment of `plates` plates and one Multi/Short step, as the engine sends it; from the
 * fourth on, its first plate is thrown away, so the second three are told from the first. */
const dag = (plates: number): DagJson => {
  const all = Array.from({ length: plates }, (_, p) => p);
  return { samples: plates, rounds: 1, trash: plates > 3 ? [0] : [], steps: [
    { class: "Single/Short", samples: all, deps: [], minutes: 1 }, { class: "Multi/Short", samples: all, deps: [0], minutes: 9 },
    { class: "Single/Long", samples: all, deps: [1], minutes: 0 }, { class: "Single/Short", samples: all, deps: [2], minutes: 1 }] };
};

beforeEach(() => {
  resetStore();
  vi.mocked(sample_dags).mockImplementation((_p, _l, _s, n) => JSON.stringify({ dags: Array.from({ length: n }, (_, i) => dag(i + 1)) }));
});

const trashed = (view: HTMLElement) => [...view.querySelectorAll(".random-draw svg")].map((s) => s.querySelectorAll(".icon-tr").length);

describe("the Start check for a random week", () => {
  it("draws the engine's first three experiments, then the next three", () => {
    const view = randomView(() => {});
    expect(trashed(view)).toEqual([0, 0, 0]);
    expect(vi.mocked(sample_dags).mock.calls.at(-1)?.[3]).toBe(3);
    [...view.querySelectorAll<HTMLButtonElement>("button")].find((b) => b.textContent === "Draw three more")!.click();
    expect(vi.mocked(sample_dags).mock.calls.at(-1)?.[3]).toBe(6);
    expect(trashed(view)).toEqual([1, 1, 1]);
  });

  it("says why when the engine cannot draw them", () => {
    vi.mocked(sample_dags).mockReturnValue(JSON.stringify({ error: "no layout fits" }));
    const view = randomView(() => {});
    expect([view.querySelectorAll(".random-draw").length, view.querySelector(".sheet-notice")?.textContent]).toEqual([0, "no layout fits"]);
  });

  it("gives every shape its row, with the control All settings has for it", () => {
    const view = randomView(() => {});
    expect([...view.querySelectorAll(".random-label")].map((l) => l.textContent)).toEqual(["Plates a run", "Steps a run", "Instruments a step needs", "Minutes a step", "Plates thrown away", "Runs a week"]);
    const counts = [...view.querySelectorAll(".random-ctl")].map((c) => c.childElementCount);
    expect(counts).toEqual([3, 3, 1, 6, 1, 1]);
    // The step mix's weights each follow their class's icon, in the engine's order.
    const mix = view.querySelectorAll(".random-ctl")[2];
    expect([...mix.querySelectorAll("svg, input")].map((e) => e.tagName === "INPUT" ? "box" : e.getAttribute("class")?.split(" ")[1])).toEqual(["icon-sl", "box", "icon-ms", "box", "icon-ml", "box", "icon-ss", "box"]);
  });

  it("goes on when the work is close enough", () => {
    let done = 0;
    const view = randomView(() => done++);
    [...view.querySelectorAll<HTMLButtonElement>("button")].find((b) => b.textContent === "Close enough")!.click();
    expect(done).toBe(1);
  });
});
