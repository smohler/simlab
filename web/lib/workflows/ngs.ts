// NGS library preparation, as experiments: one 96-well plate of libraries is a plate. Minutes are
// from the Illumina DNA Prep reference guide, the NEBNext Ultra II and KAPA HyperPrep manuals, the
// Illumina 16S guide, BlueCatBio and Cytena washer notes and the PicoGreen manual (sources in the PR
// that added this file): a thermal cycler's minutes are its holds plus a few of ramping, a liquid
// handler's the stated bind, magnet and dry times plus pipetting. Washer minutes are estimates: no
// note states a per-plate total.
//
// Classes say how an instrument takes plates: a liquid handler works a deck of several plates through
// a protocol (Multi/Long); a plate washer washes one plate at a time (Single/Long); a centrifuge spins
// several plates briefly (Multi/Short); a thermal cycler holds one plate through its program
// (Single/Long); a plate reader quantifies one plate in minutes (Single/Short).
import { step, type ListExperiment, type ListStep } from "../work/explist.js";

const handler = (name: string, minutes: number): ListStep => step(name, "Liquid handler", "ml", minutes);
const cycler = (name: string, minutes: number): ListStep => step(name, "Thermal cycler", "sl", minutes);
const quant: ListExperiment["read"] = { name: "Quantify", type: "Plate reader", minutes: 5, cls: "ss" };
const prep = (name: string, count: number, stages: ListStep[]): ListExperiment =>
  ({ name, count, plates: 1, dueHours: 8, read: quant, stages: [...stages, handler("Set up quant", 5)].map((s) => [s]) });

const tagmented = [handler("Set up tagmentation", 5), cycler("Tagment", 15), handler("Add stop buffer", 2), cycler("Stop", 15),
  handler("Wash beads", 15), handler("Set up PCR", 5), cycler("Amplify", 25)];

/** Illumina DNA Prep: tagmentation, 5 PCR cycles, a double-sided SPRI size selection. */
export const TAGMENT = prep("DNA Prep, cleanup on handler", 100, [...tagmented, handler("SPRI size select", 40)]);

/** The same, with the SPRI washes on a magnetic plate washer: beads bound and libraries eluted at the handler. */
export const WASHER = prep("DNA Prep, cleanup on washer", 100, [...tagmented, handler("Bind beads", 15), step("Wash beads", "Plate washer", "sl", 10), handler("Elute", 5)]);

const ligated = [handler("Set up end repair", 5), cycler("End repair, A-tail", 60), handler("Add ligation mix", 5), cycler("Ligate adapters", 15), handler("SPRI cleanup", 25)];

/** KAPA HyperPrep / NEBNext Ultra II: ligation, 8 PCR cycles, a cleanup after each. */
export const LIGATION = prep("Ligation prep, with PCR", 50, [...ligated, handler("Set up PCR", 5), cycler("Amplify", 15), handler("SPRI cleanup", 25)]);

/** The same with no PCR: a second post-ligation cleanup in its place. */
export const PCR_FREE = prep("Ligation prep, PCR-free", 50, [...ligated, handler("Second SPRI cleanup", 25)]);

/** Illumina 16S: a 25-cycle amplicon PCR, then an 8-cycle index PCR, each cleaned up. */
export const AMPLICON = prep("Amplicon panel", 50, [handler("Set up PCR", 5), cycler("Amplicon PCR", 50), handler("SPRI cleanup", 25),
  handler("Add index primers", 5), step("Spin down", "Centrifuge", "ms", 1), cycler("Index PCR", 25), handler("SPRI cleanup", 25)]);
