// The choices after the Start view's first click (lib/week/start.ts `BRANCHES`): an example
// experiment for "One experiment, many times", a kind of lab and its variants for "A few
// different experiments". "Something different every time" takes a shape instead (shapes.ts).
import { EXAMPLES, step, type ListExperiment } from "../work/explist.js";
import { listed, type Choice } from "./choice.js";
import { ADHERENT, FEED, SUSPENSION } from "./culture.js";
import { FROZEN, HE, IHC } from "./histology.js";
import { AMPLICON, LIGATION, PCR_FREE, TAGMENT, WASHER } from "./ngs.js";

const [viability, timeCourse, samplePrep] = EXAMPLES;

/** One experiment, over and over: the week is it alone. */
export const ONE: readonly Choice[] = [
  listed("ngs", "NGS library prep", "Tagment, PCR and bead cleanups for a plate of libraries.", [TAGMENT]),
  listed("culture", "Cell passaging", "Detach, spin, count and reseed an adherent line.", [ADHERENT]),
  listed("histology", "Tissue to H&E slides", "Process, embed, section, stain and scan a rack of slides.", [HE]),
  listed("viability", viability.name, "Dispense, incubate an hour, read.", [viability]),
  listed("timecourse", timeCourse.name, "Two plates incubated an hour and two hours, then stained.", [timeCourse]),
  listed("sampleprep", samplePrep.name, "Lyse, extract and elute two plates.", [samplePrep]),
];

/** A kind of lab: the variants of its workflow it runs side by side. */
export const LABS: readonly Choice[] = [
  listed("ngs", "NGS", "Bead cleanups on a handler or a washer, ligation with and without PCR, amplicons.", [TAGMENT, WASHER, LIGATION, PCR_FREE, AMPLICON]),
  listed("culture", "Cell culture", "Adherent and suspension passages, and a differentiation's feeds.", [ADHERENT, SUSPENSION, FEED]),
  listed("histology", "Histology", "H&E and IHC on paraffin blocks, and frozen sections.", [HE, IHC, FROZEN]),
  listed("assays", "Assays", "A viability assay, a time course and a sample prep.", EXAMPLES),
];

/** An experiment to write from nothing: one step and a reading, on the Work sheet. */
export const BLANK: ListExperiment = { name: "New experiment", count: 100, plates: 1, dueHours: 0,
  read: { name: "Read", type: "Plate reader", minutes: 10, cls: "ss" }, stages: [[step("New step", "Liquid handler", "ml", 5)]] };

/** What the Start check's "Add an experiment" offers: every experiment the Start view knows, once
 * each by name, but those already in the list. */
export function addable(list: readonly ListExperiment[]): ListExperiment[] {
  const all = [...ONE, ...LABS].flatMap((c) => (c.setup.kind === "list" ? c.setup.list : [])).concat(EXAMPLES);
  const seen = new Set(list.map((e) => e.name));
  return all.filter((e) => !seen.has(e.name) && (seen.add(e.name), true));
}

