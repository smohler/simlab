// `[lab] measure` kept valid by every edit the page makes (#130). The engine refuses a lab whose
// `measure` names a type no single or multi instrument states, so before this the page could make a
// lab the engine then refused: deleting, retyping or reclassing the last reader, or a count of 0 in
// the Start view's editor; and a type renamed on its last instrument left `measure` naming the old one.
import { describe, it, expect } from "vitest";
import { fromGraph, remove, update, walkable, type Edit, type Instrument, type Lab } from "../../../lib/labmodel.js";
import { kindsOf, labForWork, withKinds } from "../../../lib/labsheet/kinds.js";
import { measurableTypes, measuredAt } from "../../../lib/labsheet/measure.js";
import { EXAMPLES } from "../../../lib/work/explist.js";
import type { Graph, NodeTraits } from "../../../lib/types.js";

const hotel: Instrument = { name: "Hotel", capacity: "storage" };
const inc: Instrument = { name: "Cytomat", capacity: "single", duration: "long", type: "Incubator" };
const reader: Instrument = { name: "Reader 1", capacity: "single", duration: "short", type: "Plate reader" };
const bin: Instrument = { name: "Bin", capacity: "trash" };
const lab = (readers = 1): Lab => ({ lab: { name: "Mine", measure: ["Plate reader"] }, transit: {}, bench: [
  { name: "A", instruments: [hotel, inc, ...Array.from({ length: readers }, (_, i) => ({ ...reader, name: `Reader ${i + 1}` })), bin] }] });
const at = (index: number) => ({ bench: 0, index });
const refused = (e: Edit): string => ("refused" in e ? e.refused : "");
const kept = (e: Edit): Lab => {
  if ("refused" in e) throw new Error(e.refused);
  return e.lab;
};

describe("a lab's measuring types stay types it holds", () => {
  it("refuses deleting, retyping or reclassing the last instrument of a measured type, and says why", () => {
    for (const e of [remove(lab(), at(2)), update(lab(), at(2), { type: "Incubator" }), update(lab(), at(2), { capacity: "storage" }), update(lab(), at(2), { type: "" })]) {
      expect(refused(e)).toContain("measures at Plate reader");
    }
  });

  it("lets one of several go, and a measuring type change class", () => {
    expect(kept(remove(lab(2), at(2))).lab.measure).toEqual(["Plate reader"]);
    expect(kept(update(lab(), at(2), { capacity: "multi", duration: "long" })).lab.measure).toEqual(["Plate reader"]);
  });

  it("renames a type in measure when its last instrument is renamed to a new type", () => {
    expect(kept(update(lab(), at(2), { type: "Absorbance reader" })).lab.measure).toEqual(["Absorbance reader"]);
    expect(kept(update(lab(2), at(2), { type: "Absorbance reader" })).lab.measure).toEqual(["Plate reader"]);
  });

  it("refuses a count of 0 of a measured kind in the Start view's editor", () => {
    const none = withKinds(lab(), kindsOf(lab()).filter((k) => k.name !== "Plate reader"), 1, 0);
    expect(walkable(none)).toContain("measures at Plate reader");
  });

  it("offers every type that can measure, and none ticked is no measure at all", () => {
    expect(measurableTypes(lab())).toEqual(["Incubator", "Plate reader"]);
    expect(measuredAt(lab(), []).lab).toEqual({ name: "Mine" });
  });
});

describe("labs built for the page carry their measure", () => {
  it("a lab for the work measures at the types its readings name", () => {
    const start = labForWork([EXAMPLES[0], EXAMPLES[1]]);
    expect(start.lab.measure).toEqual([EXAMPLES[0].read.type]);
    expect(walkable(start)).toBeNull();
  });

  it("a declared lab's graph keeps its measure", () => {
    const traits = (capacity: string, duration: string) => ({ capacity, duration }) as unknown as NodeTraits;
    const graph: Graph = { nodes: [{ id: 0, bench: 0, traits: traits("storage", "shortduration") }, { id: 1, bench: 0, traits: traits("singlesample", "shortduration"), type: "Plate reader" },
      { id: 2, bench: 0, traits: traits("trash", "shortduration") }], edges: [], lab: { benches: ["A"], defaulted: [], measure: ["Plate reader"] } };
    expect(fromGraph(graph).lab.measure).toEqual(["Plate reader"]);
  });
});
