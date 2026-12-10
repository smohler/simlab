// In vivo tissue processing (histology), as experiments: one rack of 30 slides from 30 blocks is a
// plate. Minutes are from vendor specifications and core-lab protocols (sources in the PR that
// added this file): an overnight processor program (Leica's survey mean, 620 min), automated
// embedding at 0.5 min a cassette, sectioning at about 1.5 min a block, 30 min at 60 °C, an
// automated H&E (about 45 min), 30 IHC slides in 2.5 h (BOND-III), coverslipping about 10 s a
// slide, whole-slide scans about 2 min a slide. Frozen sections: cut at the cryostat and a rapid
// H&E, the whole inside the 20-minute target.
//
// Classes: a processor and a stainer hold a whole rack at once for long (Multi/Long); embedding,
// baking and coverslipping take the rack briefly (Multi/Short); a microtome, a cryostat and a
// scanner take one block or slide at a time for long (Single/Long, the scanner as the reading).
import { step, type ListExperiment } from "../work/explist.js";

const scan = (slides: number): ListExperiment["read"] => ({ name: "Scan", type: "Slide scanner", minutes: 2 * slides });
const process = step("Process overnight", "Tissue processor", "ml", 620);
const embed = step("Embed", "Embedding center", "ms", 15);
const section = step("Section", "Microtome", "sl", 45);
const bake = step("Bake", "Slide oven", "ms", 30);
const coverslip = step("Coverslip", "Coverslipper", "ms", 5);

/** Routine FFPE with H&E: the next day's slides. */
export const HE: ListExperiment = { name: "FFPE, H&E", count: 60, plates: 1, dueHours: 24, read: scan(30),
  stages: [[process], [embed], [section], [bake], [step("Stain H&E", "Slide stainer", "ml", 45)], [coverslip]] };

/** The same blocks stained by IHC on an autostainer instead. */
export const IHC: ListExperiment = { name: "FFPE, IHC", count: 20, plates: 1, dueHours: 48, read: scan(30),
  stages: [[process], [embed], [section], [bake], [step("Stain IHC", "IHC stainer", "ml", 150)], [coverslip]] };

/** A frozen section while the patient waits: a few slides, cut and stained at once. */
export const FROZEN: ListExperiment = { name: "Frozen section", count: 40, plates: 1, dueHours: 0.5, read: scan(3),
  stages: [[step("Freeze and cut", "Cryostat", "sl", 10)], [step("Rapid H&E", "Slide stainer", "ml", 5)], [step("Coverslip", "Coverslipper", "ms", 1)]] };
