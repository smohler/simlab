import { describe, it, expect } from "vitest";
import type { Graph, NodeTraits } from "../../../lib/types.js";
import {
  addBench, classKey, className, duplicate, fromGraph, instrumentAt, move, nodeIdOf, refOf,
  remove, renameBench, update, walkable, type Edit, type Lab,
} from "../../../lib/labmodel.js";

const T = (capacity: string, duration: string) => ({ capacity, duration }) as unknown as NodeTraits;
const SS = T("storage", "shortduration");
const SL = T("singlesample", "longduration");
const MS = T("multisample", "shortduration");
const TR = T("trash", "shortduration");

// Two benches: [SS, MS] and [SL, TR, SS] — node ids 0..4, bench-major.
const graph: Graph = {
  nodes: [SS, MS, SL, TR, SS].map((traits, id) => ({ id, bench: id < 2 ? 0 : 1, traits })),
  edges: [],
};

const ok = (e: Edit) => {
  if ("refused" in e) throw new Error(e.refused);
  return e;
};

describe("a random facility becomes an editable lab", () => {
  const lab = fromGraph(graph);

  it("keeps every bench and instrument, named by class and numbered", () => {
    expect(lab.bench.map((b) => b.instruments.map((i) => i.name))).toEqual([
      ["Plate hotel 1", "Liquid handler 1"],
      ["Incubator / reader 1", "Waste 1", "Plate hotel 2"],
    ]);
    expect(lab.bench[1].instruments[1]).toEqual({ name: "Waste 1", capacity: "trash" });
    expect(lab.bench.flatMap((b) => b.instruments).every((i) => i.processing_time === undefined)).toBe(true);
  });

  it("numbers nodes bench by bench, as Graph::from_lab does", () => {
    for (let id = 0; id < 5; id++) expect(nodeIdOf(lab, refOf(lab, id)!)).toBe(id);
    expect(refOf(lab, 3)).toEqual({ bench: 1, index: 1 });
    expect(refOf(lab, 5)).toBeNull();
  });

  it("numbers each copy of a zone's bench, as Graph::from_lab builds them, back to the one instrument", () => {
    const cells: Lab = { ...lab, zone: [{ name: "cell", copies: 3 }], bench: [{ ...lab.bench[0], zone: "cell" }, lab.bench[1]] };
    // Bench 0 built three times (nodes 0-5), then bench 1 (nodes 6-8).
    expect([0, 1, 2, 3, 4, 5, 6, 8].map((id) => refOf(cells, id))).toEqual([
      { bench: 0, index: 0 }, { bench: 0, index: 1 }, { bench: 0, index: 0 }, { bench: 0, index: 1 },
      { bench: 0, index: 0 }, { bench: 0, index: 1 }, { bench: 1, index: 0 }, { bench: 1, index: 2 },
    ]);
    expect(refOf(cells, 9)).toBeNull();
    expect(nodeIdOf(cells, { bench: 1, index: 1 })).toBe(7);
  });

  it("names a class the way the legend does, and keys it the way the Timing tab does", () => {
    expect(className({ capacity: "multi", duration: "long" })).toBe("Multi/Long");
    expect(classKey(lab.bench[0].instruments[1])).toBe("ms");
    expect(classKey(lab.bench[1].instruments[1])).toBeNull();
  });
});

describe("edits", () => {
  const lab = (): Lab => fromGraph(graph);

  it("rename, retime and reclass one instrument without touching the input", () => {
    const before = lab();
    const e = ok(update(before, { bench: 0, index: 1 }, { name: "STAR", duration: "long", processing_time: 42 }));
    expect(instrumentAt(e.lab, e.ref)).toEqual({ name: "STAR", capacity: "multi", duration: "long", processing_time: 42 });
    expect(before.bench[0].instruments[1].name).toBe("Liquid handler 1");
  });

  it("trash drops its duration, a sample capacity gets one, and an unset time is removed", () => {
    const toTrash = ok(update(lab(), { bench: 0, index: 1 }, { capacity: "trash" }));
    expect(instrumentAt(toTrash.lab, toTrash.ref)!.duration).toBeUndefined();
    const back = ok(update(toTrash.lab, toTrash.ref, { capacity: "single", processing_time: 3 }));
    expect(instrumentAt(back.lab, back.ref)!.duration).toBe("short");
    const cleared = ok(update(back.lab, back.ref, { processing_time: undefined }));
    expect("processing_time" in instrumentAt(cleared.lab, cleared.ref)!).toBe(false);
  });

  it("refuses to remove the last Storage or Trash, and leaves the Single/Long to the work", () => {
    const reader = { bench: 1, index: 0 };
    expect(walkable(ok(remove(lab(), reader)).lab)).toBeNull();
    expect(walkable(ok(update(lab(), reader, { duration: "short" })).lab)).toBeNull();
    const oneStore = ok(remove(lab(), { bench: 1, index: 2 })).lab;
    expect(remove(oneStore, { bench: 0, index: 0 })).toEqual({ refused: expect.stringContaining("Storage") });
    expect(remove(lab(), { bench: 1, index: 1 })).toEqual({ refused: expect.stringContaining("Trash") });
    expect(walkable(lab())).toBeNull();
  });

  // Storage is its own capacity: a Single/Short instrument is a processing one (a plate reader),
  // so it does not stand in for storage, and a store made one loses its `holds` and gains a duration.
  it("never counts a Single/Short instrument as storage", () => {
    const reader = { name: "Reader", capacity: "single", duration: "short" } as const;
    const readerOnly: Lab = { lab: {}, transit: {}, bench: [{ name: "A", instruments: [reader, { name: "Bin", capacity: "trash" }] }] };
    expect(walkable(readerOnly)).toContain("Storage");
    expect([classKey(reader), className(reader), className({ capacity: "storage" })]).toEqual(["ss", "Single/Short", "Storage"]);
    const twoStores = ok(duplicate(lab(), { bench: 0, index: 0 }));
    const made = ok(update({ ...twoStores.lab, bench: twoStores.lab.bench.map((b, i) => (i ? b : { ...b, instruments: b.instruments.map((x, j) => (j ? x : { ...x, holds: 9 })) })) }, { bench: 0, index: 0 }, { capacity: "single" }));
    expect(instrumentAt(made.lab, made.ref)).toEqual({ name: "Plate hotel 1", capacity: "single", duration: "short" });
  });

  it("moves to the end of another bench, and drops a bench it leaves empty", () => {
    const e = ok(move(lab(), { bench: 0, index: 1 }, 1));
    expect(e.lab.bench[1].instruments.map((i) => i.name).at(-1)).toBe("Liquid handler 1");
    expect(e.ref).toEqual({ bench: 1, index: 3 });
    const emptied = ok(move(e.lab, { bench: 0, index: 0 }, 1));
    expect(emptied.lab.bench).toHaveLength(1);
    expect(instrumentAt(emptied.lab, emptied.ref)!.name).toBe("Plate hotel 1");
  });

  it("duplicates beside the original and adds a visible bench", () => {
    const d = ok(duplicate(lab(), { bench: 1, index: 0 }));
    expect(instrumentAt(d.lab, d.ref)!.name).toBe("Incubator / reader 1 copy");
    const b = ok(addBench(lab()));
    expect(b.lab.bench).toHaveLength(3);
    expect(instrumentAt(b.lab, b.ref)).toEqual({ name: "Bench 3 Hotel", capacity: "storage" });
    expect(renameBench(b.lab, 2, "Overflow").bench[2].name).toBe("Overflow");
  });

  it("removing a bench's last instrument removes the bench", () => {
    const one = ok(move(lab(), { bench: 0, index: 1 }, 1));
    const e = ok(remove(one.lab, { bench: 0, index: 0 }));
    expect(e.lab.bench.map((b) => b.name)).toEqual(["Bench 2"]);
  });
});
