// A lab as counts of kinds (lib/labsheet/kinds.ts): read off a lab, rebuilt with other counts and
// benches, mixed or specialized, and a lab to start from for the work.
import { describe, it, expect } from "vitest";
import { walkable, type Instrument, type Lab } from "../../../lib/labmodel.js";
import { balanceOf, benchFor, kindsOf, labForWork, withKinds } from "../../../lib/labsheet/kinds.js";
import { EXAMPLES } from "../../../lib/work/explist.js";
import { ADHERENT } from "../../../lib/workflows/culture.js";

const hotel: Instrument = { name: "Hotel", capacity: "single", duration: "short", holds: 40 };
const lh: Instrument = { name: "Star", capacity: "multi", duration: "short", type: "Liquid handler", processing_time: 7 };
const reader: Instrument = { name: "Reader", capacity: "single", duration: "long" };
const bin: Instrument = { name: "Bin", capacity: "trash" };
const lab: Lab = { lab: { name: "Mine" }, transit: { within_bench: 1 }, bench: [
  { name: "A", instruments: [hotel, lh, lh] }, { name: "B", instruments: [reader, bin] }] };

const names = (l: Lab) => l.bench.map((b) => b.instruments.map((i) => i.name));

describe("a lab as kinds", () => {
  it("counts each kind: its type, else its class's everyday name, in the class table's order", () => {
    expect(kindsOf(lab).map((k) => [k.name, k.id, k.n])).toEqual([["Plate hotel", "ss", 1], ["Incubator / reader", "sl", 1], ["Liquid handler", "ms", 2], ["Waste", "tr", 1]]);
  });

  it("rebuilds it with other counts, each a copy of the kind's instrument, keeping the lab's own fields", () => {
    const kinds = kindsOf(lab).map((k) => (k.id === "ms" ? { ...k, n: 3 } : k));
    const next = withKinds(lab, kinds, 2, 0);
    expect(next.bench.flatMap((b) => b.instruments).filter((i) => i.type === "Liquid handler").map((i) => [i.name, i.processing_time]).sort()).toEqual([["Liquid handler 1", 7], ["Liquid handler 2", 7], ["Liquid handler 3", 7]]);
    expect(next.bench.flatMap((b) => b.instruments).find((i) => i.capacity === "single" && i.duration === "short")?.holds).toBe(40);
    expect([next.lab, next.transit, next.bench.map((b) => b.name)]).toEqual([{ name: "Mine" }, { within_bench: 1 }, ["A", "B"]]);
  });

  it("deals instruments in turn when mixed and in runs when specialized", () => {
    expect([0, 1, 2, 3, 4, 5].map((i) => benchFor(i, 6, 3, 0))).toEqual([0, 1, 2, 0, 1, 2]);
    expect([0, 1, 2, 3, 4, 5].map((i) => benchFor(i, 6, 3, 1))).toEqual([0, 0, 1, 1, 2, 2]);
    const kinds = [{ ...kindsOf(lab)[2], n: 3 }, { ...kindsOf(lab)[1], n: 3 }];
    expect(names(withKinds(lab, kinds, 2, 1))).toEqual([["Liquid handler 1", "Liquid handler 2", "Liquid handler 3"], ["Incubator / reader 1", "Incubator / reader 2", "Incubator / reader 3"]]);
    expect(balanceOf(withKinds(lab, kinds, 2, 1))).toBe(1);
    expect(balanceOf(withKinds(lab, kinds, 2, 0))).toBe(0);
  });

  it("drops a bench left empty, and a workcell table with it", () => {
    const zoned: Lab = { ...lab, zone: [{ name: "cell" }], bench: lab.bench.map((b) => ({ ...b, zone: "cell" })) };
    const next = withKinds(zoned, kindsOf(zoned), 5, 1);
    expect(next.bench.length).toBe(5);
    expect(next.zone).toBeUndefined();
    expect(withKinds(lab, [kindsOf(lab)[0]], 3, 0).bench).toHaveLength(1);
  });

  it("starts from a lab for the work: one of each instrument it uses, hotels and a trash, and it runs", () => {
    const start = labForWork([ADHERENT, EXAMPLES[1]]);
    expect(kindsOf(start).map((k) => [k.name, k.n])).toEqual([
      ["Plate hotel", 2], ["Cell counter", 1], ["Imager", 1], ["Incubator", 1], ["Plate reader", 1], ["Centrifuge", 1], ["Liquid handler", 1], ["Waste", 1]]);
    expect(walkable(start)).toBeNull();
    expect(kindsOf(labForWork([{ ...EXAMPLES[1], off: true }, EXAMPLES[0]])).map((k) => k.name)).not.toContain("Imager");
  });
});
