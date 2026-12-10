// The chart under the lab: each hour's own busy share per class, so an idle night reads as nothing.
import { describe, it, expect } from "vitest";
import { closedSpells, hourChart, pool } from "../../lib/week/hours.js";
import { cursorX, rowRects } from "../../apps/render/stage/hourchart.js";
import { busyRows } from "../../lib/week/typerows.js";
import type { Results, TypeUse } from "../../lib/types.js";

const run = (over: Partial<Results> = {}): Results => ({
  timeline: [{ t: 60, utilization: 50, classes: [100, 0] }, { t: 120, utilization: 0, classes: [0, 0] }, { t: 170, utilization: 30, classes: [20, 40] }],
  class_use: [{ class: "Single/Long", instruments: 1, busy_pct: 40 }, { class: "Trash/Short", instruments: 1, busy_pct: 12 }],
  experiments: [{ requested: 5 }, { requested: 50 }, { requested: 130 }],
  ...over,
}) as Results;

describe("the run hour by hour", () => {
  it("shows each class's own hours, an idle one as zero, beside what arrived", () => {
    expect(hourChart(run(), 100)).toEqual({
      span: 170,
      closed: [],
      arrivals: [1, 0, 0.5],
      rows: [{ id: "sl", name: "", busy: [1, 0, 0.2] }, { id: "tr", name: "", busy: [0, 0, 0.4] }],
    });
  });

  const type = (cls: string, name: string | null, instruments: number, busy_pct: number): TypeUse => ({ class: cls, type: name, instruments, busy_pct });

  it("gives each type of a class its own row and hours", () => {
    const r = run({
      type_use: [type("Single/Long", "Incubator", 8, 20), type("Single/Long", "Plate reader", 2, 90), type("Trash/Short", null, 1, 12)],
      timeline: [{ t: 60, utilization: 30, classes: [34, 12], types: [20, 90, 12] }],
    });
    expect(hourChart(r, 100)!.rows).toEqual([
      { id: "sl", name: "Incubator", busy: [0.2] }, { id: "sl", name: "Plate reader", busy: [0.9] }, { id: "tr", name: "", busy: [0.12] },
    ]);
  });

  it("keeps the busiest types when they do not all fit, and folds the rest by their instruments", () => {
    const r = run({
      type_use: [type("Single/Long", "A", 1, 10), type("Single/Long", "B", 1, 95), type("Single/Long", "C", 3, 30), type("Single/Long", null, 1, 99), type("Trash/Short", null, 1, 12)],
      timeline: [{ t: 60, utilization: 0, classes: [0, 12], types: [10, 95, 30, 60, 12] }],
    });
    const rows = busyRows(r, 3);
    expect(rows.map((x) => x.name)).toEqual(["B", "Other", ""]);
    expect(rows[1].of!.map((p) => p.at)).toEqual([0, 2, 3]);
    expect(busyRows(r, 2).map((x) => x.name)).toEqual(["", ""]);
    expect(busyRows(r, 5).map((x) => x.name)).toEqual(["A", "B", "C", "Other", ""]);
    const folded = hourChart(run({ ...r, type_use: [...r.type_use!, ...["D", "E", "F", "G"].map((n) => type("Single/Long", n, 1, 0))],
      timeline: [{ t: 60, utilization: 0, classes: [0, 12], types: [10, 95, 30, 60, 12, 0, 0, 0, 0] }] }), 10)!;
    expect(folded.rows.map((x) => x.name)).toEqual(["A", "B", "C", "D", "E", "Other", ""]);
    expect(folded.rows[5].busy[0]).toBeCloseTo(0.2); // one at 60%, F and G idle
  });

  it("marks the hours the lab was closed, over midnight too", () => {
    const closed = (open: number, close: number) => closedSpells({ open: open * 60, close: close * 60 }, 2000);
    expect(closed(8, 18)).toEqual([[0, 480], [1080, 1920]]);
    expect(closed(22, 6)).toEqual([[360, 1320], [1800, 2000]]);
    expect([closed(0, 24), closed(9, 9), closedSpells(undefined, 2000)]).toEqual([[], [], []]);
  });

  it("pools hours into the columns that fit, and shows nothing without a run", () => {
    expect(pool([1, 3, 5, 7, 9], 3)).toEqual([2, 6, 9]);
    expect(hourChart(run(), 2)!.rows[0].busy).toEqual([0.5, 0.2]);
    expect(hourChart(run({ timeline: [] }), 100)).toBeNull();
  });

  it("stacks the rows under the arrivals, inside the band, and clamps the cursor", () => {
    const rects = rowRects({ x: 10, y: 0, w: 100, h: 96 }, 5);
    expect(rects[0].y).toBeGreaterThan(20);
    expect(rects[4].y + rects[4].h).toBeLessThanOrEqual(96);
    expect([cursorX(200, 100, 10, 100), cursorX(-5, 100, 10, 100), cursorX(50, 0, 10, 100)]).toEqual([110, 10, 10]);
  });
});
