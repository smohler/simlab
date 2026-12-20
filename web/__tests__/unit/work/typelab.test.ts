// A lab given the instruments its experiments name.
import { describe, it, expect } from "vitest";
import type { Instrument, Lab } from "../../../lib/labmodel.js";
import { EXAMPLES, copyOf, step } from "../../../lib/work/explist.js";
import { asked, mismatch, share, typeLab } from "../../../lib/work/typelab.js";

const sl = (n: number): Instrument[] => Array.from({ length: n }, (_, i) => ({ name: `L${i}`, capacity: "single", duration: "long" }));
const ms: Instrument = { name: "M", capacity: "multi", duration: "long" };
const lab = (benches: Instrument[][]): Lab => ({ lab: {}, transit: {}, bench: benches.map((instruments, i) => ({ name: `B${i}`, instruments })) });
const one = () => [copyOf(EXAMPLES[0])];
/** The example read on a Single/Long reader, so two types share one class (incubators and readers). */
const shared = () => one().map((e) => ({ ...e, read: { ...e.read, cls: "sl" as const } }));
const done = (l: ReturnType<typeof typeLab>): Lab => { if ("refused" in l) throw new Error(l.refused); return l; };

describe("a lab given its experiments' instruments", () => {
  it("adds up what each type is asked for, however it is spelled", () => {
    const list = [...one(), { ...one()[0], count: 100, plates: 2, read: { name: "Read", type: " plate READER", minutes: 10, cls: "ss" as const } }];
    expect([...asked(list)]).toEqual([
      ["ml", [{ type: "Liquid handler", minutes: 400 * 15 + 100 * 15 }]],
      ["sl", [{ type: "Incubator", minutes: 400 * 60 + 100 * 60 * 2 }]],
      ["ss", [{ type: "Plate reader", minutes: 400 * 10 + 100 * 10 * 2 }]],
    ]);
    const stacked = [{ ...one()[0], count: 100, plates: 3, read: { name: "Read", type: "Stacker reader", minutes: 20, cls: "ml" as const } }];
    expect(asked(stacked).get("ml")).toContainEqual({ type: "Stacker reader", minutes: 100 * 20 });
  });

  // A single-plate instrument takes a step's plates one at a time, whichever its duration: a
  // Single/Short step on two plates is asked for twice its minutes, as a Single/Long one is.
  it("counts a single-plate step's minutes per plate, Single/Short as Single/Long", () => {
    const e = { ...copyOf(EXAMPLES[0]), count: 10, plates: 2 };
    e.stages = [[step("Scan", "Barcode reader", "ss", 3)], [step("Hold", "Incubator", "sl", 3)], [step("Spin", "Centrifuge", "ms", 3)]];
    const per = (cls: string) => asked([e]).get(cls as never)?.find((a) => a.type !== "Plate reader")?.minutes;
    expect(["ss", "sl", "ms"].map(per)).toEqual([10 * 3 * 2, 10 * 3 * 2, 10 * 3]);
  });

  it("shares a class out by the minutes asked, one each at least, all of it given", () => {
    expect(share([{ type: "A", minutes: 60 }, { type: "B", minutes: 10 }], 7)).toEqual([6, 1]);
    expect(share([{ type: "A", minutes: 1 }, { type: "B", minutes: 1 }], 5).reduce((a, b) => a + b)).toBe(5);
  });

  it("types and names them across the benches, and leaves the rest alone", () => {
    const l = done(typeLab(lab([[...sl(4), ms], sl(3)]), shared()));
    const all = l.bench.flatMap((b) => b.instruments);
    expect(all.filter((i) => i.type === "Incubator")).toHaveLength(6);
    expect(all.filter((i) => i.type === "Plate reader").map((i) => i.name)).toEqual(["Plate reader 1"]);
    expect(all.find((i) => i.capacity === "multi")).toMatchObject({ name: "Liquid handler 1", type: "Liquid handler" });
    const trash: Instrument = { name: "Bin", capacity: "trash" };
    expect(done(typeLab(lab([[...sl(2), ms, trash]]), shared())).bench[0].instruments[3]).toEqual(trash);
  });

  it("says when a class has too few to tell its types apart", () => {
    expect(typeLab(lab([[...sl(1), ms]]), shared())).toEqual({ refused: "needs Incubator, Plate reader, and the lab has 1 incubator instrument for them" });
  });

  it("says what keeps the lab from being theirs: types it cannot tell apart, or one it lacks", () => {
    const plain = lab([[...sl(4), ms]]);
    const typed = done(typeLab(plain, shared()));
    expect(mismatch(plain, shared())).toMatch(/can't tell these instruments apart/);
    expect(mismatch(typed, shared())).toBe("");
    const other = shared().map((e) => ({ ...e, read: { ...e.read, type: "Centrifuge" } }));
    expect(mismatch(typed, other)).toBe("Your lab has no Centrifuge.");
    expect(mismatch(done(typeLab(typed, other)), other)).toBe("");
    const same = shared().map((e) => ({ ...e, read: { ...e.read, type: "incubator " } }));
    expect(mismatch(plain, same)).toBe("");
  });
});
