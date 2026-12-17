// What to ask of a Start answer next (lib/week/whatnext.ts): each what-if is the same week with one
// real thing changed, on the lab's own instruments, and one a lab cannot be asked is not offered.
import { describe, expect, it } from "vitest";
import type { Instrument, Lab } from "../../../../lib/labmodel.js";
import { whatIfJob, whatIfTip, whatIfTitle } from "../../../../lib/week/whatnext.js";
import { base } from "../../analysis/fixtures.js";

const lh = (name: string, fail_rate?: number): Instrument => ({ name, capacity: "multi", duration: "short", processing_time: 9, type: "Liquid handler", ...(fail_rate === undefined ? {} : { fail_rate }) });
const inc: Instrument = { name: "Incubator 1", capacity: "single", duration: "long", processing_time: 60, type: "Incubator" };
const lab: Lab = { lab: { name: "Mine" }, transit: {}, bench: [{ name: "Bench 1", instruments: [lh("Liquid handler 1"), inc] }, { name: "Bench 2", instruments: [lh("Liquid handler 2", 0.01)] }] };
const all = (l: Lab | null): Instrument[] => l!.bench.flatMap((b) => b.instruments);

describe("what to ask of an answer next", () => {
  it("says each what-if in the person's words", () => {
    expect([whatIfTitle({ kind: "double" }), whatIfTitle({ kind: "fail", type: "Liquid handler" }), whatIfTitle({ kind: "fail", type: null }), whatIfTitle({ kind: "more", type: "Incubator" })]).toEqual([
      "What if the work doubles?", "What if the liquid handler fails?", "What if instruments fail?", "What if there were one more incubator?",
    ]);
    expect(whatIfTip({ kind: "fail", type: "Incubator" })).toBe("Ten times its failures.");
  });

  it("doubles the week's experiments, generated or from a file, and cannot double a file that fixes each arrival", () => {
    expect(whatIfJob(base(), { kind: "double" })?.params.total_experiments).toBe(1800);
    const file = (count?: number) => JSON.stringify({ experiments: [{ count, steps: [] }] });
    expect(JSON.parse(whatIfJob(base({ experiments: file(40) }), { kind: "double" })!.experiments!).experiments[0].count).toBe(80);
    expect(whatIfJob(base({ experiments: file() }), { kind: "double" })).toBeNull();
  });

  it("fails one kind ten times as often as each of its instruments does, and leaves the others be", () => {
    const job = whatIfJob(base({ lab }), { kind: "fail", type: "Liquid handler" })!;
    expect(all(job.lab).map((i) => [i.name, i.fail_rate])).toEqual([["Liquid handler 1", 0.2], ["Incubator 1", undefined], ["Liquid handler 2", 0.1]]);
    expect(job.params.fail_rate).toBe(0.02);
    expect(whatIfJob(base(), { kind: "fail", type: null })?.params.fail_rate).toBe(0.2);
  });

  it("adds one more of a kind, a copy of the ones there", () => {
    const job = whatIfJob(base({ lab }), { kind: "more", type: "Incubator" })!;
    const incubators = all(job.lab).filter((i) => i.type === "Incubator");
    expect([incubators.length, incubators[1].processing_time, all(job.lab).length]).toEqual([2, 60, 4]);
  });

  it("changes a kind only on a lab of benches", () => {
    expect(whatIfJob(base(), { kind: "more", type: "Incubator" })).toBeNull();
    expect(whatIfJob(base({ lab: { ...lab, zone: [{ name: "Cell" }] } }), { kind: "fail", type: "Incubator" })).toBeNull();
  });
});
