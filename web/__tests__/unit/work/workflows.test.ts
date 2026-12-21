// The Start view's choices (lib/workflows/): each sets the week up, as experiments or as the random
// week's ranges, and every workflow can be given a lab of its own instruments.
import { describe, it, expect, beforeEach } from "vitest";
import type { Instrument, Lab } from "../../../lib/labmodel.js";
import { getValue, resetStore, setValues } from "../../../lib/settings/store.js";
import { BRANCHES } from "../../../lib/week/start.js";
import { EXAMPLES, readClass, toSubmission } from "../../../lib/work/explist.js";
import { typeLab } from "../../../lib/work/typelab.js";
import type { Choice } from "../../../lib/workflows/choice.js";
import { BLANK, LABS, ONE, addable } from "../../../lib/workflows/index.js";
import { SHAPES } from "../../../lib/workflows/shapes.js";

const of = (id: string) => BRANCHES.find((b) => b.id === id)!.choices;
const lists = [...ONE, ...LABS].map((c) => [c.id, c.setup.kind === "list" ? c.setup.list : []] as const);

/** The page's default random layout, by class (5 benches of 7, `node_type_ratios` 15/30/15/25/15). */
function defaultLab(): Lab {
  const make = (n: number, i: Instrument) => Array.from({ length: n }, (_, k) => ({ ...i, name: `${i.name} ${k + 1}` }));
  const all = [...make(5, { name: "Hotel", capacity: "storage" }), ...make(10, { name: "Long", capacity: "single", duration: "long" }),
    ...make(5, { name: "Centrifuge", capacity: "multi", duration: "short" }), ...make(10, { name: "Robot", capacity: "multi", duration: "long" }), ...make(5, { name: "Waste", capacity: "trash" })];
  return { lab: { name: "Default" }, transit: {}, bench: [0, 1, 2, 3, 4].map((b) => ({ name: `Bench ${b + 1}`, instruments: all.filter((_, i) => i % 5 === b) })) };
}

describe("the choices after what the lab runs", () => {
  it("offers example workflows, then labs of variants, then shapes", () => {
    expect(of("one").map((c) => c.id)).toEqual(["ngs", "culture", "histology", "viability", "timecourse", "sampleprep"]);
    expect(of("few").map((c) => c.id)).toEqual(["ngs", "culture", "histology", "assays"]);
    expect(of("many")).toBe(SHAPES);
    for (const c of of("one")) expect(c.setup.kind === "list" && c.setup.list.length, c.id).toBe(1);
    for (const c of of("few")) expect(c.setup.kind === "list" && c.setup.list.length, c.id).toBeGreaterThanOrEqual(3);
  });

  it("names a type for every step and every reading, and states every minute", () => {
    for (const [id, list] of lists) for (const e of list) {
      for (const s of e.stages.flat()) expect([s.type.length > 0, s.minutes > 0], `${id}: ${e.name} ${s.name}`).toEqual([true, true]);
      expect([e.read.type.length > 0, e.read.minutes > 0, e.count > 0], `${id}: ${e.name}`).toEqual([true, true, true]);
      expect(JSON.parse(toSubmission([e])).experiments).toHaveLength(1);
    }
  });

  it("gives each lab's variants names of their own", () => {
    for (const c of LABS) if (c.setup.kind === "list") expect(new Set(c.setup.list.map((e) => e.name)).size, c.id).toBe(c.setup.list.length);
  });

  // The random layout holds no Single/Short instrument (its first slot is storage), so a workflow
  // read on a Single/Short plate reader cannot be given it there, and says so; the Start view gives
  // such work a lab of its own (`labForWork`).
  it("asks of no class more types than the default lab has instruments of it, so the lab can be given them", () => {
    for (const [id, list] of lists) {
      const typed = typeLab(defaultLab(), list);
      if (list.some((e) => readClass(e.read) === "ss")) expect("refused" in typed && typed.refused, id).toMatch(/needs .*Plate reader.*the lab has 0 plate reader instruments/);
      else expect("refused" in typed, id).toBe(false);
    }
  });
});

describe("the shapes of a discovery lab", () => {
  beforeEach(resetStore);
  const apply = (c: Choice) => c.setup.kind === "pattern" && setValues({ ...c.setup.values });
  const range = (k: string) => [getValue(`${k}_min`), getValue(`${k}_max`)];

  it("set the random week's plates and rounds, and how many a week", () => {
    const at = (id: string) => (apply(SHAPES.find((s) => s.id === id)!), { plates: range("samples"), rounds: range("steps"), n: getValue("total_experiments") });
    expect(at("branchy")).toEqual({ plates: [3, 4], rounds: [2, 3], n: 300 });
    expect(at("short")).toEqual({ plates: [1, 1], rounds: [1, 2], n: 1200 });
    expect(at("long")).toEqual({ plates: [1, 1], rounds: [5, 8], n: 400 });
    expect(at("mix")).toEqual({ plates: [1, 4], rounds: [1, 6], n: 400 });
  });

  it("draw across the whole range: a shape set earlier is cleared", () => {
    setValues({ samples_distribution: { type: "constant", params: { value: 2 } } });
    apply(SHAPES[0]);
    expect([getValue("samples_distribution"), getValue("steps_distribution")]).toEqual([null, null]);
  });
});

describe("adding an experiment on the Start check", () => {
  it("offers every experiment the Start view knows, once, but those in the list", () => {
    const names = addable([]).map((e) => e.name);
    expect(new Set(names).size).toBe(names.length);
    for (const [, list] of lists) for (const e of list) expect(names).toContain(e.name);
    for (const e of EXAMPLES) expect(names).toContain(e.name);
    expect(addable([EXAMPLES[0]]).map((e) => e.name)).not.toContain(EXAMPLES[0].name);
  });

  it("writes an empty one as a file the engine is given: one step and a reading", () => {
    const [e] = JSON.parse(toSubmission([BLANK])).experiments;
    expect([e.name, e.steps.length, e.measure_type]).toEqual(["New experiment", 1, "Plate reader"]);
  });
});

