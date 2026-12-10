// The "Import a lab" sheet, as text: the snippet it shows, how an example file is
// described, and the preview a parsed file gets before it replaces the lab on screen.
import type { Lab } from "../labmodel.js";
import { instrumentCount } from "./exact.js";

/** One bench, the way a lab file writes it — each instrument on ONE line, because the
 * manifest parser (TOML 1.0) refuses a newline inside `{ }` (see lib/help/topics.ts). */
export const LAB_SNIPPET = [
  "[[bench]]",
  'name = "Prep"',
  "instruments = [",
  '  { name = "Plate Hotel", capacity = "single", duration = "short", processing_time = 2 },',
  '  { name = "Waste", capacity = "trash" },',
  "]",
].join("\n");

/** How many benches a lab file declares, without parsing it: its `[[bench]]` headers. */
export function benchCount(text: string): number {
  return (text.match(/^\s*\[\[bench\]\]/gm) ?? []).length;
}

/** "3 benches", for an example file's line and the preview. */
export function benchesText(n: number): string {
  return `${n} bench${n === 1 ? "" : "es"}`;
}

/** "Prep, Incubation and Readout"; past `most` names, "A, B, C and 9 more". */
function nameList(names: readonly string[], most = 4): string {
  const shown = names.length > most ? [...names.slice(0, most - 1), `${names.length - most + 1} more`] : [...names];
  return shown.length < 2 ? shown.join("") : `${shown.slice(0, -1).join(", ")} and ${shown[shown.length - 1]}`;
}

export interface LabPreview {
  title: string;
  text: string;
}

/** What a parsed file holds, said before it replaces anything. */
export function labPreview(lab: Lab): LabPreview {
  const n = lab.bench.reduce((s, b) => s + b.instruments.length, 0);
  const names = nameList(lab.bench.map((b) => b.name));
  const text = `${benchesText(lab.bench.length)} and ${instrumentCount(n)}: ${names}. Replaces your lab.`;
  return { title: lab.lab.name || "Unnamed lab", text };
}
