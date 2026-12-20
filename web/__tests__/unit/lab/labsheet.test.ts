import { describe, it, expect } from "vitest";
import { readFileSync } from "fs";
import { resolve } from "path";
import { addInstrument, walkable, type Lab, type Timing } from "../../../lib/labmodel.js";
import { CLASS_ROWS, classShares } from "../../../lib/labsheet/classes.js";
import { instrumentCount, tableShape, timeFace } from "../../../lib/labsheet/exact.js";
import { LAB_SNIPPET, benchCount, labPreview } from "../../../lib/labsheet/importlab.js";

const lab: Lab = {
  lab: { name: "Small Screening Lab" },
  transit: {},
  bench: [
    { name: "Prep", instruments: [
      { name: "Plate Hotel 1", capacity: "storage", processing_time: 2 },
      { name: "96-Channel Handler", capacity: "multi", duration: "short", processing_time: { distribution: "normal", mean: 12, std_dev: 1.5 } },
    ] },
    { name: "Incubation", instruments: [{ name: "CO2 Incubator A", capacity: "single", duration: "long" }] },
    { name: "Readout", instruments: [{ name: "Waste", capacity: "trash" }] },
  ],
};

const mean = (k: string) => ({ ss: 5, sl: 30, ms: 15, ml: 45 })[k]!;

describe("approximate, by class", () => {
  it("lists storage and the classes as capacity x duration, Single/Short sharing storage's time", () => {
    expect(CLASS_ROWS.map((c) => c.name)).toEqual(["Storage", "Single/Short", "Single/Long", "Multi/Short", "Multi/Long", "Trash"]);
    expect(CLASS_ROWS.map((c) => c.timeKey)).toEqual(["single_short_time", "single_short_time", "single_long_time", "multi_short_time", "multi_long_time", null]);
  });

  it("shows the instrument mix on the random layout and the counted lab once one is declared", () => {
    expect(classShares([0.2, 0.2, 0.2, 0.2, 0.2], null)).toEqual(["20%", "0%", "20%", "20%", "20%", "20%"]);
    expect(classShares([0.2, 0.2, 0.2, 0.2, 0.2], lab)).toEqual(["25%", "0%", "25%", "25%", "0%", "25%"]);
    const reader = { name: "Reader", capacity: "single", duration: "short" } as const;
    const read = { ...lab, bench: [{ name: "R", instruments: [reader] }, ...lab.bench] };
    expect(classShares([0.2, 0.2, 0.2, 0.2, 0.2], read)).toEqual(["20%", "20%", "20%", "20%", "0%", "20%"]);
  });
});

describe("exact, every instrument", () => {
  it("says each time the way the approved sheet does", () => {
    const own = (processing_time: Timing) => timeFace({ name: "x", capacity: "multi", duration: "long", processing_time }, mean).text;
    expect(own(2)).toBe("2 min");
    expect(own({ distribution: "normal", mean: 12, std_dev: 1.5 })).toBe("Normal, 12 ± 1.5 min");
    expect(own({ distribution: "uniform", min: 35, max: 50 })).toBe("Uniform, 35 to 50 min");
    expect(own({ distribution: "gamma", shape: 4, scale: 9 })).toBe("Gamma, about 36 min");
  });

  it("falls back to the class default, and Trash to its fixed minute", () => {
    expect(timeFace(lab.bench[0].instruments[0], mean)).toEqual({ text: "2 min", own: true });
    expect(timeFace(lab.bench[1].instruments[0], mean)).toEqual({ text: "30 min", own: false });
    expect(timeFace(lab.bench[2].instruments[0], mean)).toEqual({ text: "1 min", own: false });
  });

  it("rebuilds for a class, a time or a selection, never for a name", () => {
    const shape = tableShape(lab, null, mean);
    const renamed = structuredClone(lab);
    renamed.bench[0].instruments[0].name = "Hotel";
    renamed.bench[0].name = "Prep bench";
    expect(tableShape(renamed, null, mean)).toBe(shape);
    expect(tableShape(lab, { bench: 0, index: 1 }, mean)).not.toBe(shape);
    expect(tableShape(lab, null, (k) => mean(k) + 1)).not.toBe(shape);
  });

  it("adds an instrument at the end of a bench, selected, never refused", () => {
    const out = addInstrument(lab, 1);
    if ("refused" in out) throw new Error(out.refused);
    expect(out.ref).toEqual({ bench: 1, index: 1 });
    expect(out.lab.bench[1].instruments[1]).toEqual({ name: "Incubation instrument 2", capacity: "storage" });
    expect(walkable(out.lab)).toBeNull();
    expect(lab.bench[1].instruments).toHaveLength(1);
    expect(instrumentCount(1)).toBe("1 instrument");
  });
});

describe("import a lab file", () => {
  const labFile = (name: string): string => readFileSync(resolve(__dirname, "../../../../labs", name), "utf8");
  const small = labFile("small.toml");
  const large = labFile("large.toml");

  it("counts the example files' benches from their headers", () => {
    expect(benchCount(small)).toBe(3);
    expect(benchCount(large)).toBe(12);
    expect(benchCount(LAB_SNIPPET)).toBe(1);
  });

  it("previews a parsed lab before it replaces anything", () => {
    expect(labPreview(lab)).toEqual({
      title: "Small Screening Lab",
      text: "3 benches and 4 instruments: Prep, Incubation and Readout. Replaces your lab.",
    });
    expect(labPreview({ ...lab, lab: {} }).title).toBe("Unnamed lab");
  });

  it("names a long bench list briefly", () => {
    const named = (...names: string[]) => labPreview({ ...lab, bench: names.map((name) => ({ name, instruments: [] })) }).text;
    expect(named("A")).toContain(": A. ");
    expect(named("A", "B")).toContain(": A and B. ");
    expect(named("A", "B", "C", "D", "E", "F")).toContain(": A, B, C and 3 more. ");
  });

  it("keeps every snippet instrument on one line, as the parser needs", () => {
    for (const line of LAB_SNIPPET.split("\n").filter((l) => l.includes("{"))) expect(line).toMatch(/\{.*\}/);
  });
});
