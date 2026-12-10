import { describe, it, expect } from "vitest";
import { leverClosing, leverRows, leverVerdict, delta } from "../../../lib/analysis/leverrows.js";
import { levers, ruleLever } from "../../../lib/analysis/levers.js";
import { base, summary } from "./fixtures.js";

// The approved prototype's lever table, measured by the CLI on its 5x5 lab running screens:
// the lab as it stands, then utilization and balance with each one change.
const NOW = summary({ facility_utilization: 38.2, system_efficiency: 51.1 });
const MEASURED: [number, number][] = [
  [37.7, 50.4], [38.4, 51.5], [38.2, 50.5], [38.5, 50.8], [38.5, 52.1], [38.3, 51.3], [38.4, 51.4], [40.4, 54.5],
];

function approvedRows() {
  const b = base();
  const all = [...levers(b), ruleLever(b, "heft")];
  const outs = MEASURED.map(([u, s]) => summary({ facility_utilization: u, system_efficiency: s }));
  return leverRows(all, outs, NOW);
}

describe("the lever table", () => {
  it("reads each lever against the lab as it stands", () => {
    const rows = approvedRows();
    expect(rows.map((r) => r.name)).toEqual([
      "One more bench", "More experiments", "More storage", "Faster instruments", "Faster transit",
      "Specialized benches", "Fewer failures", "HEFT rule",
    ]);
    expect(rows.map((r) => delta(r.du))).toEqual(["-0.5", "+0.2", "+0.0", "+0.3", "+0.3", "+0.1", "+0.2", "+2.2"]);
    expect(delta(rows[7].ds)).toBe("+3.4");
  });

  it("draws a fall to the left, a rise to the right, against at least three points", () => {
    const rows = approvedRows();
    expect([rows[0].neg, rows[0].pos]).toEqual([17, 0]);
    expect([rows[7].neg, rows[7].pos]).toEqual([0, 73]);
    expect(rows.filter((r) => r.strong).map((r) => r.id)).toEqual(["rule"]);
  });

  it("says the approved verdict and closing line from those numbers", () => {
    const rows = approvedRows();
    expect(leverVerdict(rows)).toBe("No single change adds more than 2.2 points.");
    expect(leverClosing(rows)).toMatchObject({ text: "The scheduling rule is the biggest lever here.", label: "Rank all 29 rules", act: { kind: "rank" } });
  });

  it("names the lever when one raises utilization by three points or more", () => {
    const b = base();
    const rows = leverRows(levers(b), [summary({ facility_utilization: 44 })], NOW);
    expect(leverVerdict(rows)).toBe("One more bench raises utilization the most, by 5.8 points.");
    expect(leverClosing(rows)).toMatchObject({ text: "The number of benches is the biggest lever here.", act: { kind: "settings", group: "Lab" } });
  });

  it("never reads a change that rounds to nothing as a fall", () => {
    expect([delta(-0.04), delta(0.04), delta(-0.06)]).toEqual(["+0.0", "+0.0", "-0.1"]);
  });

  it("says so when nothing moves, and leaves a lever that did not run blank", () => {
    const b = base();
    const rows = leverRows(levers(b), [summary({ facility_utilization: 38.2 }), { error: "refused" }], NOW);
    expect(leverVerdict(rows)).toBe("No single change here raises utilization.");
    expect(leverClosing(rows).text).toBe("None of these moves utilization; the work does.");
    expect(delta(rows[1].du)).toBe("—");
  });
});
