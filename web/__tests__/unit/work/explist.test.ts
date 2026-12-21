// The week as a list of experiments with counts: it becomes the file `--experiments` runs.
import { describe, it, expect } from "vitest";
import { CLASS_NAME, EXAMPLES, STEP_CLASSES, addBeside, chained, copyOf, listSummary, nextExample, platesText, readPlates, removeStep, step, toSubmission } from "../../../lib/work/explist.js";
import { stages } from "../../../apps/render/work/stages.js";

// happy-dom has no `Option` constructor; the class picker builds its choices with one (as stepmins.test.ts).
(globalThis as { Option?: unknown }).Option ??= function (text: string, value: string, _d: boolean, selected: boolean) {
  return Object.assign(document.createElement("option"), { text, value, selected });
};
import { activeExperimentFile, listInForce, onWorkChange, resetWorkFile, setListFile, setWorkSource } from "../../../lib/work/expfile.js";

const one = () => ({ ...copyOf(EXAMPLES[0]), count: 800, plates: 2 });

describe("a list of experiments", () => {
  it("is a file of counted chains, every plate together, with its names and its due time", () => {
    const [e] = JSON.parse(toSubmission([one()])).experiments;
    expect(e).toEqual({
      name: "Viability assay", count: 800, samples: 2, due_in: 480, measure_min: 10, measure_type: "Plate reader", measure_kind: "Single/Short",
      steps: [
        { name: "Dispense", type: "Liquid handler", kind: "Multi/Long", samples: [0, 1], deps: [], duration: 15 },
        { name: "Incubate", type: "Incubator", kind: "Single/Long", samples: [0, 1], deps: [0], duration: 60 },
      ],
    });
    expect(JSON.parse(toSubmission([{ ...one(), dueHours: 0 }])).experiments[0]).not.toHaveProperty("due_in");
  });

  // The engine measures at Single/Long unless the file says otherwise (`measure_kind`), so a read of
  // that class, or one that states none, writes the file exactly as before the field existed.
  it("names the measurement's class only when it is not Single/Long", () => {
    const at = (cls?: "ss" | "sl" | "ml") => JSON.parse(toSubmission([{ ...one(), read: { name: "Read", type: "Reader", minutes: 5, ...(cls ? { cls } : {}) } }])).experiments[0];
    expect([at(), at("sl")].map((e) => "measure_kind" in e)).toEqual([false, false]);
    expect([at("ss").measure_kind, at("ml").measure_kind]).toEqual(["Single/Short", "Multi/Long"]);
  });

  // A step may be on any of the four processing classes, a single-plate reader's (Single/Short) too:
  // the file names each in a word the engine reads as that class, and the editor's picker offers all four.
  it("makes a step of each of the four processing classes, and offers all four in the picker", () => {
    const e = copyOf(EXAMPLES[0]);
    e.stages = STEP_CLASSES.map((c) => [step(CLASS_NAME[c], "", c, 5)]);
    const kinds = JSON.parse(toSubmission([e])).experiments[0].steps.map((s: { kind: string }) => s.kind);
    expect([kinds.length, new Set(kinds).size, kinds[0]]).toEqual([4, 4, "Single/Short"]);
    expect(STEP_CLASSES.map((c) => CLASS_NAME[c])).toEqual(["Single/Short", "Single/Long", "Multi/Short", "Multi/Long"]);
    const [row] = stages(e, { value: () => {}, shape: (act) => act() });
    const pick = row.querySelector<HTMLSelectElement>('select[aria-label="Single/Short: class"]')!;
    expect([...pick.options].map((o) => o.text)).toEqual(["Single/Short", "Single/Long", "Multi/Short", "Multi/Long"]);
    pick.value = "ms";
    pick.dispatchEvent(new Event("change"));
    expect(e.stages[0][0].cls).toBe("ms");
  });

  // A passage discards its old flask after seeding: the file names that plate in `trash`, which the
  // engine sends to a trash instrument instead of measuring and returning it (protocol/format.rs).
  it("names the plates it discards, only real ones, and says nothing when it keeps them all", () => {
    const e = { ...copyOf(EXAMPLES[1]), trash: [1, 7] };
    expect(JSON.parse(toSubmission([e])).experiments[0].trash).toEqual([1]);
    expect(JSON.parse(toSubmission([{ ...e, trash: [] }])).experiments[0]).not.toHaveProperty("trash");
    expect(JSON.parse(toSubmission([copyOf(EXAMPLES[1])])).experiments[0]).not.toHaveProperty("trash");
    const mine = copyOf(e);
    mine.trash!.push(0);
    expect(e.trash).toEqual([1, 7]);
  });

  // The Start view's check switches an experiment off without losing it: it stays in the list,
  // and the week (the file, its one-line summary) is the ones still on.
  it("leaves an experiment switched off out of the week, and keeps it in the list", () => {
    const list = [one(), { ...copyOf(EXAMPLES[1]), off: true }, copyOf(EXAMPLES[2])];
    expect(JSON.parse(toSubmission(list)).experiments.map((e: { name: string }) => e.name)).toEqual(["Viability assay", "Sample prep"]);
    expect(listSummary(list)).toBe("Viability assay × 800 and 1 more");
    expect(listSummary([{ ...one(), off: true }, copyOf(EXAMPLES[2])])).toBe("Sample prep × 100");
    expect(list).toHaveLength(3);
  });

  it("reads in one line, and adds each example before repeating one", () => {
    expect(listSummary([one()])).toBe("Viability assay × 800");
    expect(listSummary([one(), copyOf(EXAMPLES[1]), copyOf(EXAMPLES[2])])).toBe("Viability assay × 800 and 2 more");
    expect(nextExample([one()]).name).toBe("Time course");
    expect(nextExample(EXAMPLES).name).toBe("Viability assay");
  });

  it("hands out copies, so editing one leaves the example alone", () => {
    const mine = copyOf(EXAMPLES[0]);
    mine.stages[0][0].minutes = 999;
    expect(EXAMPLES[0].stages[0][0].minutes).toBe(15);
  });

  it("splits a stage over its plates and brings them back together", () => {
    const e = copyOf(EXAMPLES[1]);
    expect(chained(e).map((c) => [c.step.name, c.samples, c.deps])).toEqual([
      ["Dispense", [0, 1], []], ["Incubate 1 h", [0], [0]], ["Incubate 2 h", [1], [0]], ["Stain", [0, 1], [1, 2]],
    ]);
  });

  it("deals the plates out when a step is added beside another, and gives them back", () => {
    const e = copyOf(EXAMPLES[0]);
    addBeside(e, 1);
    addBeside(e, 1);
    expect([e.plates, e.stages[1].map((s) => s.plates)]).toEqual([3, [[0], [1], [2]]]);
    removeStep(e, 1, 0);
    expect(e.stages[1]).toHaveLength(2);
    removeStep(e, 1, 0);
    expect(e.stages[1].map((s) => s.plates)).toEqual([null]);
    removeStep(e, 1, 0);
    expect(e.stages.map((g) => g[0].name)).toEqual(["Dispense"]);
  });

  it("never runs two steps on one plate at once, whatever a stage says", () => {
    const e = copyOf(EXAMPLES[1]);
    e.stages[1].forEach((s) => (s.plates = null));
    expect(chained(e).map((c) => c.deps)).toEqual([[], [0], [1], [2]]);
  });

  it("reads and writes plates as people count them", () => {
    const s = { ...EXAMPLES[0].stages[0][0], plates: [0, 1, 2, 4] };
    expect(platesText(s, 6)).toBe("1-3, 5");
    expect(platesText(s, 1)).toBe("all");
    expect(["all", "", "1-3, 5", "2", "1-9", "9", "x", "1-6", "1-999999999"].map((t) => readPlates(t, 6))).toEqual([null, null, [0, 1, 2, 4], [1], null, undefined, undefined, null, null]);
  });

  it("is the week only while it is chosen, and tells listeners once per change", () => {
    resetWorkFile();
    let heard = 0;
    onWorkChange(() => heard++);
    const file = (text: string) => ({ name: "experiments.json", text, described: { experiments: 1, samples: [1, 1], steps: [1, 1], last_arrival: 0 } }) as never;
    setListFile(file("a"), "A × 1");
    expect([activeExperimentFile(), listInForce(), heard]).toEqual([null, "", 0]);
    setWorkSource("list");
    expect([activeExperimentFile()?.text, listInForce(), heard]).toEqual(["a", "A × 1", 1]);
    setListFile(file("a"), "A × 1");
    expect(heard).toBe(1);
    setListFile(file("b"), "B × 2");
    expect([activeExperimentFile()?.text, heard]).toEqual(["b", 2]);
    setWorkSource("pattern");
    expect(activeExperimentFile()).toBeNull();
  });
});
