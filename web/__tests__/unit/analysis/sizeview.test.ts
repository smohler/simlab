// Compare's size views (issue #53): the charts and columns come in the order the engine names for
// the week, and nothing on the page pretends to choose what is measured by only reordering them.
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Figures, Goal, StudyRow } from "../../../lib/analysis/sizing.js";
import { base } from "./fixtures.js";

const heard: { row?: (r: StudyRow) => void } = {};
vi.mock("../../../apps/analysis/client.js", () => ({
  runStudy: (_s: unknown, h: { row: (r: StudyRow) => void }) => void (heard.row = h.row),
}));
const { showSize } = await import("../../../apps/analysis/sizeview.js");

const figures = (experiments: number): Figures => ({
  experiments, execution_efficiency: 60, utilization: 40, system_efficiency: 49, finish: 1, avg_result_time: 90, p90_result_time: 300, waiting: 10,
  deadlines: { with: 0, met: 0, missed: 0, max_lateness: 0 },
});
const point = (goal: Goal, multiple: number): StudyRow => ({ goal, row: { point: { multiple, figures: figures(600 * multiple), busiest: null, short: [] }, of: 600, window: "a week", timed: null } });

const titles = (host: HTMLElement): string[] => [...host.querySelectorAll(".size-chart-title")].map((h) => h.textContent ?? "");

function measure(goal: Goal): HTMLElement {
  const host = document.createElement("div");
  showSize("load", base(), host, () => {}, () => {});
  heard.row!(point(goal, 1));
  heard.row!(point(goal, 2));
  return host;
}

describe("the size views", () => {
  beforeEach(() => void (heard.row = undefined));

  it("offer no switch that only swaps the two charts", () => {
    const host = measure("time_to_result");
    expect(host.querySelector(".seg-group")).toBeNull();
    expect([...host.querySelectorAll("button")].map((b) => b.textContent)).not.toContain("Throughput");
  });

  it("put the charts in the order the engine names for the week", () => {
    expect(titles(measure("throughput"))).toEqual(["System curve", "Time to result, hours (log scale)"]);
    expect(titles(measure("time_to_result"))).toEqual(["Time to result, hours (log scale)", "System curve"]);
  });
});
