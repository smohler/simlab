// "Your lab, this week" as numbers (lib/week/answer.ts): each finished experiment's time to result,
// its spread, and each kind's busy share, busiest first. Expected values worked out by hand.
import { describe, it, expect } from "vitest";
import type { Results } from "../../../../lib/types.js";
import { busiest, minutesText, niceWidth, resultTimes, spread } from "../../../../lib/week/answer.js";

const outcome = (requested: number, finish: number) => ({ requested, finish }) as never;

describe("the Start view's answer for a lab", () => {
  it("times each finished experiment from submission to result, and leaves out one that did not finish", () => {
    const r = { experiments: [outcome(0, 30), outcome(100, 160), outcome(50, Number.NaN)] } as unknown as Results;
    expect(resultTimes(r)).toEqual([30, 60]);
  });

  it("says the spread: the average, nine in ten, and a bin width people read", () => {
    const s = spread([10, 20, 30, 40, 50, 60, 70, 80, 90, 200])!;
    expect([s.avg, s.p90, s.width]).toEqual([65, 90, 20]);
    expect(s.bins).toEqual([1, 2, 2, 2, 2, 0, 0, 0, 0, 0, 1]);
    expect(spread([])).toBeNull();
    expect([niceWidth(200, 12), niceWidth(7, 12), niceWidth(3000, 12)]).toEqual([20, 1, 500]);
  });

  it("names each kind's busy share, busiest first, by type when the lab types its instruments", () => {
    const typed = { type_use: [{ class: "Multi/Short", type: "Liquid handler", instruments: 2, busy_pct: 40 }, { class: "Single/Long", type: null, instruments: 3, busy_pct: 70 }] } as unknown as Results;
    expect(busiest(typed).map((b) => [b.id, b.name, b.pct])).toEqual([["sl", "Incubator / reader", 70], ["ms", "Liquid handler", 40]]);
    const classes = { type_use: [], class_use: [{ class: "Multi/Long", instruments: 1, busy_pct: 12 }, { class: "Trash/Short", instruments: 1, busy_pct: 1 }] } as unknown as Results;
    expect(busiest(classes).map((b) => [b.id, b.name])).toEqual([["ml", "Extraction robot"], ["tr", "Waste"]]);
  });

  it("writes minutes as people read them", () => {
    expect([minutesText(35.4), minutesText(90), minutesText(150)]).toEqual(["35 min", "1.5 h", "2.5 h"]);
  });
});
