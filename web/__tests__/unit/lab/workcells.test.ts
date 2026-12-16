// Workcells on the page: the Lab sheet's zone edits (lib/labsheet/zones.ts), and a run's copies read
// back off what the engine built and recorded (lib/labsheet/cells.ts).
import { beforeEach, describe, it, expect } from "vitest";
import type { Lab } from "../../../lib/labmodel.js";
import { currentLab, setLab } from "../../../apps/render/editor/store.js";
import { zoneField, zoneRows } from "../../../apps/render/editor/zones.js";
import { setBenchZone, setZoneTable, zonesOf } from "../../../lib/labsheet/zones.js";
import { countIn, cellOf, ranIn, tileGroups } from "../../../lib/labsheet/cells.js";
import type { Graph, NodeTraits, Outcome } from "../../../lib/types.js";

const lab: Lab = {
  lab: {},
  transit: {},
  bench: [
    { name: "A", instruments: [{ name: "Hotel", capacity: "single", duration: "short" }] },
    { name: "B", instruments: [{ name: "Reader", capacity: "single", duration: "long" }] },
    { name: "Bay", instruments: [{ name: "Bin", capacity: "trash" }] },
  ],
};

describe("the Lab sheet's zones", () => {
  it("puts benches in a zone, plain until it has copies or a limit", () => {
    const zoned = setBenchZone(setBenchZone(lab, 0, " cell "), 1, "cell");
    expect(zoned.bench.map((b) => b.zone)).toEqual(["cell", "cell", undefined]);
    expect(zonesOf(zoned)).toEqual([{ name: "cell", copies: 1, batches: null }]);
    expect(zoned.zone).toBeUndefined();
  });

  it("writes a table for copies or a batch limit, and none for a plain zone", () => {
    const zoned = setBenchZone(lab, 0, "cell");
    const three = setZoneTable(zoned, "cell", 3, null);
    expect(three.zone).toEqual([{ name: "cell", copies: 3 }]);
    expect(setZoneTable(three, "cell", 3, 1).zone).toEqual([{ name: "cell", copies: 3, batches: 1 }]);
    expect(zonesOf(setZoneTable(three, "cell", 3, 1))).toEqual([{ name: "cell", copies: 3, batches: 1 }]);
    expect(setZoneTable(three, "cell", 1, null).zone).toBeUndefined();
  });

  it("drops a zone's table with its last bench", () => {
    const three = setZoneTable(setBenchZone(lab, 0, "cell"), "cell", 3, null);
    const out = setBenchZone(three, 0, "");
    expect(out.bench[0].zone).toBeUndefined();
    expect(out.zone).toBeUndefined();
    expect(lab.bench[0].zone).toBeUndefined();
  });
});

// Zone "cell" of benches A and B, built twice: A 1, A 2, B 1, B 2, then the Bay (graph/copies.rs).
const t = { capacity: "singlesample", duration: "shortduration" } as unknown as NodeTraits;
const node = (id: number, bench: number, copy?: number) =>
  ({ id, bench, traits: t, ...(copy ? { ops: { zone: "cell", copy } } : {}) });
const graph: Graph = {
  nodes: [node(0, 0, 1), node(1, 1, 2), node(2, 2, 1), node(3, 3, 2), node(4, 4)],
  edges: [],
  lab: { benches: ["A 1", "A 2", "B 1", "B 2", "Bay"], defaulted: [], zones: [{ name: "cell", copies: 2 }] },
};
const ran = (steps: number[], copy?: number) =>
  ({ path: { dots: [{ steps }] }, ...(copy ? { copy } : {}) }) as unknown as Outcome;

describe("a run's copies", () => {
  it("groups each copy's benches together, a plain bench alone", () => {
    expect(tileGroups(graph, 5)).toEqual([
      { cell: { zone: "cell", copy: 1, of: 2 }, benches: [0, 2] },
      { cell: { zone: "cell", copy: 2, of: 2 }, benches: [1, 3] },
      { cell: null, benches: [4] },
    ]);
    expect(cellOf(graph, 4)).toBeNull();
  });

  it("says which copy an experiment ran in, from the copy the engine recorded", () => {
    expect(ranIn(ran([1, 3, 4], 2), graph)).toBe("cell 2");
    expect(ranIn(ran([4]), graph)).toBeNull();
    const exps = [ran([0, 2, 4], 1), ran([1, 3, 4], 2), ran([0, 4], 1), ran([4])];
    expect(countIn(exps, graph, { zone: "cell", copy: 1, of: 2 })).toBe(2);
  });
});

describe("the zones in Exact", () => {
  beforeEach(() => setLab(structuredClone(lab)));

  it("puts a bench in a zone from its head, then offers the zone's copies and batches", () => {
    expect(zoneRows(currentLab()!)).toEqual([]);
    const field = zoneField(currentLab()!, 0);
    field.value = "cell";
    field.dispatchEvent(new Event("change"));
    expect(currentLab()!.bench[0].zone).toBe("cell");
    const [box] = zoneRows(currentLab()!);
    const [copies, batches] = [...box.querySelectorAll<HTMLInputElement>("input.zone-num")];
    expect([copies.value, batches.value, batches.placeholder]).toEqual(["1", "", "any"]);
    copies.value = "4";
    copies.dispatchEvent(new Event("change"));
    expect(currentLab()!.zone).toEqual([{ name: "cell", copies: 4 }]);
  });

  it("keeps what a copy and a batch are behind a click", () => {
    const [box] = zoneRows(setBenchZone(lab, 0, "cell"));
    document.body.appendChild(box);
    const panel = box.querySelector<HTMLElement>(".pop-panel")!;
    expect(panel.hidden).toBe(true);
    box.querySelector<HTMLButtonElement>(".info-btn")!.click();
    expect(panel.hidden).toBe(false);
    expect(panel.textContent).toContain("Copies:");
    box.remove();
  });
});
