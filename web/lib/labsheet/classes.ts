// The Lab sheet's "Approximate" table: the five instrument classes, each stated as
// capacity x duration, with what people would call one, its share of the lab and the setting that times it.
//
// A share is the instrument mix (`node_type_ratios`) on the random layout, and the instruments
// actually counted once a lab is declared — then the mix no longer describes the lab running.
import { classIdOf } from "../icons.js";
import { classKey, type ClassKey, type Lab } from "../labmodel.js";
import type { Graph } from "../types.js";

export type ClassId = ClassKey | "tr";

export interface ClassRow {
  id: ClassId;
  name: string;
  /** What people would call an instrument of it. A name for the whole class, never for part of it:
   * the engine serves every step of a class at any instrument of it, so an "Incubator" and a "Plate
   * reader" named apart would be seen doing each other's work. */
  example: string;
  /** The params store's class time; `null` for Trash, which takes a fixed minute. */
  timeKey: string | null;
}

/** In `node_type_ratios` order (lib/settings/ratios.ts). */
export const CLASS_ROWS: readonly ClassRow[] = [
  { id: "ss", name: "Single/Short", example: "Plate hotel", timeKey: "single_short_time" },
  { id: "sl", name: "Single/Long", example: "Incubator / reader", timeKey: "single_long_time" },
  { id: "ms", name: "Multi/Short", example: "Liquid handler", timeKey: "multi_short_time" },
  { id: "ml", name: "Multi/Long", example: "Extraction robot", timeKey: "multi_long_time" },
  { id: "tr", name: "Trash", example: "Waste", timeKey: null },
];

/** Trash's time: fixed in the engine (`NodeTraits` bins, crates/model/src/graph/traits.rs). */
export const TRASH_MINUTES = 1;

const ORDER: ClassId[] = CLASS_ROWS.map((r) => r.id);

/** How many instruments of each class a lab holds, in table order. */
function classCounts(lab: Lab): number[] {
  const counts = ORDER.map(() => 0);
  for (const i of lab.bench.flatMap((b) => b.instruments)) counts[ORDER.indexOf(classKey(i) ?? "tr")]++;
  return counts;
}

/** Each class's share as the table prints it ("20%"): counted for a declared lab, else the mix. */
export function classShares(ratios: readonly number[], declared: Lab | null): string[] {
  const raw = declared ? classCounts(declared) : [...ratios];
  const sum = raw.reduce((a, b) => a + b, 0);
  return raw.map((x) => `${sum > 0 ? Math.round((100 * x) / sum) : 0}%`);
}

/** What people would call an instrument of class `id`. */
export function exampleName(id: ClassId): string {
  return CLASS_ROWS.find((r) => r.id === id)!.example;
}

/** Every instrument's name: its own on a declared lab, else its class's example, numbered across
 * the lab ("Liquid handler 2"). */
export function instrumentNames(graph: Graph): Map<number, string> {
  const counts = new Map<ClassId, number>();
  return new Map(graph.nodes.map((node) => {
    const id = classIdOf(node.traits);
    const n = (counts.get(id) ?? 0) + 1;
    counts.set(id, n);
    return [node.id, node.name ?? `${exampleName(id)} ${n}`];
  }));
}
