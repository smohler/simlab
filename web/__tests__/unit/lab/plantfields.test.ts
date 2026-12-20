// Issue #42: the lab model keeps the fields the page has no control for (hours, failures,
// setup, batches, operators, zones, storage capacity) through every edit and the export bake,
// and drops one an instrument's new class cannot have, which the engine would refuse.
import { describe, it, expect } from "vitest";
import { addBench, duplicate, move, remove, renameBench, update, type Edit, type Lab } from "../../../lib/labmodel.js";
import { bake } from "../../../lib/labtiming.js";

const ok = (e: Edit) => {
  if ("refused" in e) throw new Error(e.refused);
  return e.lab;
};

const lab = (): Lab => ({
  lab: { name: "Plant" },
  transit: {},
  operators: { count: 2, hours: "06:00-24:00" },
  bench: [
    {
      name: "Pod A", zone: "A",
      instruments: [
        { name: "Incubator", capacity: "storage", processing_time: 1, holds: 60 },
        { name: "Imager", capacity: "single", duration: "long", processing_time: 35, hours: "00:00-24:00", finish_in_hours: true, mtbf: 43200, repair: 1440 },
      ],
    },
    {
      name: "Bay",
      instruments: [
        { name: "Feeder", capacity: "multi", duration: "short", processing_time: 45, setup: { minutes: 40, items: 10, until_close: true }, load: 1, unload: 1, fail_rate: 0 },
        { name: "Analyzer", capacity: "multi", duration: "long", processing_time: 180, batch: 2, batch_wait: 30 },
        { name: "Bin", capacity: "trash" },
      ],
    },
  ],
});

describe("the plant fields survive the page's edits", () => {
  it("through a rename, a duplicate, a move, a new bench, a renamed bench and a removal, then the bake", () => {
    let l = ok(update(lab(), { bench: 0, index: 1 }, { name: "Imager 1" }));
    l = ok(duplicate(l, { bench: 0, index: 1 }));
    l = ok(move(l, { bench: 1, index: 0 }, 0));
    l = ok(addBench(l));
    l = renameBench(l, 0, "Pod A1");
    l = ok(remove(l, { bench: 2, index: 0 }));
    const out = bake(l, { classes: {}, i2i: 0.5, b2b: 2 } as never);
    expect(out.operators).toEqual({ count: 2, hours: "06:00-24:00" });
    expect(out.bench[0].zone).toBe("A");
    const by = (name: string) => out.bench.flatMap((b) => b.instruments).find((i) => i.name === name)!;
    expect(by("Incubator").holds).toBe(60);
    for (const n of ["Imager 1", "Imager 1 copy"]) expect([by(n).hours, by(n).finish_in_hours, by(n).mtbf, by(n).repair]).toEqual(["00:00-24:00", true, 43200, 1440]);
    expect([by("Feeder").setup, by("Feeder").load, by("Feeder").fail_rate]).toEqual([{ minutes: 40, items: 10, until_close: true }, 1, 0]);
    expect([by("Analyzer").batch, by("Analyzer").batch_wait]).toEqual([2, 30]);
  });

  it("drops what a new class cannot have", () => {
    const single = ok(update(lab(), { bench: 1, index: 1 }, { capacity: "single" }));
    expect(single.bench[1].instruments[1]).not.toHaveProperty("batch");
    expect(single.bench[1].instruments[1]).not.toHaveProperty("batch_wait");
    // A copy of the incubator made Single/Short, a processing class: the lab keeps its storage, the
    // copy loses its holds (storage's alone) and takes a duration.
    const reader = ok(update(ok(duplicate(lab(), { bench: 0, index: 0 })), { bench: 0, index: 1 }, { capacity: "single" }));
    expect(reader.bench[0].instruments[0].holds).toBe(60);
    expect(reader.bench[0].instruments[1]).not.toHaveProperty("holds");
    expect(reader.bench[0].instruments[1].duration).toBe("short");
  });
});
