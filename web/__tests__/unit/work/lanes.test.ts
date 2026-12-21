// An experiment as plate lanes (lib/work/lanes.ts): plates that do the same thing travel as one
// line, a line splits where plates go different ways and joins at a step that takes them together,
// and each ends in storage or the trash. Expected positions worked out by hand from MINI
// (col 24, row 15, pad 8, lead 20, tail 16).
import { describe, it, expect } from "vitest";
import { CLASS_NAME, EXAMPLES, copyOf, step, type ListExperiment } from "../../../lib/work/explist.js";
import { MINI, curve, fromDag, laneGroups, layoutLanes, shortName, stopsOf } from "../../../lib/work/lanes.js";

const [viability, timeCourse, samplePrep] = EXAMPLES;

/** A passage: the old flask (plate 0) is washed and counted while three new ones get medium, all
 * four meet at seeding, the old one is discarded and the new ones are read. */
const passage: ListExperiment = { name: "Passage", count: 60, plates: 4, dueHours: 0, trash: [0],
  read: { name: "Image", type: "Imager", minutes: 3 },
  stages: [[step("Wash", "Liquid handler", "ml", 3, [0]), step("Add medium", "Liquid handler", "ml", 3, [1, 2, 3])],
    [step("Count", "Cell counter", "sl", 2, [0])], [step("Seed", "Liquid handler", "ml", 5)]] };

describe("plate lanes", () => {
  it("draws one plate as one line through its steps and its measurement, ending in storage", () => {
    const d = layoutLanes(viability, MINI);
    expect(d.lanes).toEqual([{ plates: [0], y: 8, trash: false }]);
    expect(d.nodes.map((n) => [n.name, n.x, n.y, n.tone])).toEqual([["Dispense", 32, 8, "ml"], ["Incubate", 56, 8, "sl"], ["Read", 80, 8, "ss"]]);
    expect([d.w, d.h, d.startX, d.endX]).toEqual([20 + 3 * 24 + 16, 16, 10, 100]);
  });

  it("keeps plates that do everything together on one line", () => {
    expect(laneGroups(samplePrep)).toEqual([[0, 1]]);
    expect(layoutLanes(samplePrep, MINI).lanes).toHaveLength(1);
  });

  it("splits where plates go different ways and puts a shared step between the lines", () => {
    const d = layoutLanes(timeCourse, MINI);
    expect(d.lanes.map((l) => [l.plates, l.y])).toEqual([[[0], 8], [[1], 23]]);
    expect(d.nodes.map((n) => [n.name, n.y])).toEqual([["Dispense", 15.5], ["Incubate 1 h", 8], ["Incubate 2 h", 23], ["Stain", 15.5], ["Read", 15.5]]);
    expect(d.paths[0]).toBe(curve([[10, 8], [32, 15.5], [56, 8], [80, 15.5], [104, 15.5], [124, 8]]));
  });

  it("ends a discarded plate in the trash, leaves it out of the measurement, and joins it at the step it shares", () => {
    const d = layoutLanes(passage, MINI);
    expect(d.lanes.map((l) => [l.plates, l.trash])).toEqual([[[0], true], [[1, 2, 3], false]]);
    expect(stopsOf(passage).at(-1)).toEqual([{ name: "Image", type: "Imager", tone: "sl", minutes: "3", plates: [1, 2, 3] }]);
    expect(d.nodes.find((n) => n.name === "Seed")?.y).toBe(15.5);
    expect(d.nodes.find((n) => n.name === "Image")?.y).toBe(23);
  });

  it("has no measurement stop when every plate is discarded, and ignores a discarded plate that does not exist", () => {
    const gone = { ...copyOf(viability), trash: [0, 5] };
    expect(stopsOf(gone).map((g) => g[0].name)).toEqual(["Dispense", "Incubate"]);
    expect(layoutLanes(gone, MINI).lanes).toEqual([{ plates: [0], y: 8, trash: true }]);
  });

  it("says each step's minutes as the Work sheet does, nothing for the instrument's own time, and shortens a long name", () => {
    const e = { ...copyOf(viability), read: { ...viability.read, minutes: 0 } };
    e.stages[0][0].minutes = { distribution: "uniform", min: 10, max: 20 };
    expect(layoutLanes(e, MINI).nodes.map((n) => n.minutes)).toEqual(["10–20", "60", ""]);
    expect([shortName("Seed"), shortName("Wash, add TrypLE and wait")]).toEqual(["Seed", "Wash, add Tryp…"]);
  });

  // Two plates: one step on both, then a split (one step each), joined at the measurement; plate 2
  // thrown away. Steps as the engine sends them: retrieve, the three, measure, return.
  it("draws one of the engine's own experiments: its steps by depth, its minutes, its trash", () => {
    const e = fromDag({ samples: 2, rounds: 2, trash: [1], steps: [
      { class: "Storage", samples: [0, 1], deps: [], minutes: 1 },
      { class: "Multi/Short", samples: [0, 1], deps: [0], minutes: 12.4 },
      { class: "Single/Long", samples: [0], deps: [1], minutes: 40 },
      { class: "Multi/Long", samples: [1], deps: [1], minutes: 30 },
      { class: "Single/Long", samples: [0, 1], deps: [2, 3], minutes: 0 },
      { class: "Storage", samples: [0, 1], deps: [4], minutes: 1 },
    ] });
    expect(e.stages.map((g) => g.map((s) => [s.cls, s.minutes, s.plates]))).toEqual([[["ms", 12, [0, 1]]], [["sl", 40, [0]], ["ml", 30, [1]]]]);
    expect([e.plates, e.trash, e.read.minutes, e.read.cls]).toEqual([2, [1], 0, "sl"]);
    expect(layoutLanes(e, MINI).lanes.map((l) => [l.plates, l.trash])).toEqual([[[0], false], [[1], true]]);
  });

  // A sampled Single/Short step (a single-plate reader) is a step of its own class, named as one; a
  // class no step may be (storage between retrieval and measurement) is refused by name.
  it("draws a sampled Single/Short step as one, and refuses a step that is not a processing class", () => {
    const dag = (cls: string) => ({ samples: 1, rounds: 1, steps: [
      { class: "Storage", samples: [0], deps: [], minutes: 1 },
      { class: cls, samples: [0], deps: [0], minutes: 4 },
      { class: "Single/Short", samples: [0], deps: [1], minutes: 2 },
      { class: "Storage", samples: [0], deps: [2], minutes: 1 },
    ] });
    const e = fromDag(dag("Single/Short"));
    expect([e.stages[0][0].cls, CLASS_NAME[e.stages[0][0].cls], e.read.cls]).toEqual(["ss", "Single/Short", "ss"]);
    expect(layoutLanes(e, MINI).nodes.map((n) => n.tone)).toEqual(["ss", "ss"]);
    expect(() => fromDag(dag("Storage"))).toThrow(/"Storage" is not a processing class/);
  });
});
