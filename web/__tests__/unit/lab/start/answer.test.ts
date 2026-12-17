// The Start view's answers as numbers (lib/week/answer.ts): each finished experiment's time to
// result, its spread, each kind's busy share, busiest first; and the labs of every size as the
// planning curve names them. Expected values worked out by hand.
import { describe, it, expect } from "vitest";
import type { Results } from "../../../../lib/types.js";
import type { Rung } from "../../../../lib/analysis/sizing.js";
import { binned, busiest, busiestKind, holdsText, statesDue, minutesText, niceWidth, pointAt, resultTimes, rungMarks, rungOf, shareIn, spread } from "../../../../lib/week/answer.js";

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

  it("reads a second week on the first's bins, so the two can be drawn over each other", () => {
    expect(binned([5, 15, 25, 31], 10)).toEqual([1, 1, 1, 1]);
    const s = spread([10, 20], 12, 50)!;
    expect([s.width, s.bins]).toEqual([50, [2]]);
  });

  it("reads the busy shares of a batch's summary as of a run's results", () => {
    expect(busiest({ type_use: [{ class: "Single/Long", type: "Incubator", instruments: 2, busy_pct: 30 }] }).map((b) => [b.id, b.name])).toEqual([["sl", "Incubator"]]);
  });
});

const rung = (instruments: number, kinds: [string, number, number][], next: number | null, avg = 60): Rung => ({
  instruments, next, lab: {} as never, kinds: kinds.map(([name, n, busy_pct]) => ({ name, instruments: n, busy_pct })),
  figures: { avg_result_time: avg } as never,
});

describe("the labs of every size, as the planning answer names them", () => {
  const rungs = [rung(2, [["Incubator", 1, 90], ["Imager", 1, 40]], 0), rung(3, [["Incubator", 2, 50], ["Imager", 1, 45]], 1), rung(4, [["Incubator", 2, 50], ["Imager", 2, 22]], null)];

  it("names the first lab one of each, the picked one by what it added, and the last by why the list ends", () => {
    expect([...rungMarks(rungs, 1, "nothing_short")].sort()).toEqual([[0, "1 of each"], [1, "+ incubator"], [2, "short of nothing"]]);
    expect([...rungMarks(rungs, 2, null)].sort()).toEqual([[0, "1 of each"], [2, "+ imager"]]);
    expect([...rungMarks(rungs, 2, "limit")].sort()).toEqual([[0, "1 of each"], [2, "your limit"]]);
    expect([...rungMarks(rungs, 0, null)]).toEqual([[0, "1 of each"]]);
    expect(rungMarks(rungs, 0, "on_time").get(2)).toBe("every due time met");
    expect(rungMarks([], 0, null).size).toBe(0);
  });

  it("says what a lab holds and its busiest kind, and finds a lab by its size in a what-if's list", () => {
    expect(holdsText(rungs[1])).toBe("2 incubators, 1 imager");
    expect(busiestKind(rungs[2])?.name).toBe("Incubator");
    expect([shareIn(rungs[1], "Imager"), shareIn(undefined, "Imager"), shareIn(rungs[1], "Centrifuge")]).toEqual(["45%", null, null]);
    expect([rungOf(rungs, 3), rungOf(rungs, 9)]).toEqual([rungs[1], undefined]);
    const points = [{ multiple: 1 }, { multiple: 2 }] as never[];
    expect([pointAt(points, 2), pointAt(points, 3)]).toEqual([points[1], undefined]);
  });

  it("knows whether work says when it is due", () => {
    const file = (e: object) => JSON.stringify({ experiments: [{ count: 1, steps: [] }, e] });
    expect([statesDue(file({ due_in: 60 })), statesDue(file({ deadline: 900 })), statesDue(file({ due_in: 0 })), statesDue(null)]).toEqual([true, true, false, false]);
  });
});
