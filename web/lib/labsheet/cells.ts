// A run's workcells as the engine built and used them: which copy of which zone each built bench
// is (`NodeOps.copy`, graph/copies.rs), and which copy each experiment ran in (`Outcome.copy`,
// recorded by the engine at its placement). Read off the run only; nothing here places anything.
import type { Graph, Outcome } from "../types.js";

/** One copy of a zone built more than once. */
export interface Cell {
  zone: string;
  copy: number;
  /** How many copies the zone has. */
  of: number;
}

/** The overview's tiles, grouped: a bench alone, or the benches of one copy of a zone together. */
export interface TileGroup {
  cell: Cell | null;
  benches: number[];
}

/** The copy built bench `bench` is, if it is one. */
export function cellOf(graph: Graph, bench: number): Cell | null {
  const ops = graph.nodes.find((n) => n.bench === bench)?.ops;
  if (!ops?.zone || ops.copy === undefined) return null;
  const of = graph.lab?.zones?.find((z) => z.name === ops.zone)?.copies ?? ops.copy;
  return { zone: ops.zone, copy: ops.copy, of };
}

/** Built benches `0..count` in groups, each where its first bench is: a zone's benches of copy k
 * are built apart (A 1, A 2, B 1, B 2), and shown together as copy k. */
export function tileGroups(graph: Graph, count: number): TileGroup[] {
  const groups: TileGroup[] = [];
  const byCell = new Map<string, TileGroup>();
  for (let b = 0; b < count; b++) {
    const cell = cellOf(graph, b);
    const key = cell && `${cell.zone}\u0000${cell.copy}`;
    const had = key ? byCell.get(key) : undefined;
    if (had) had.benches.push(b);
    else groups.push({ cell, benches: [b] });
    if (key && !had) byCell.set(key, groups[groups.length - 1]);
  }
  return groups;
}

/** "cell 2": the zone and copy an experiment ran in, or null when it ran in none. */
export function ranIn(o: Outcome, graph: Graph): string | null {
  if (o.copy === undefined) return null;
  const on = o.path.dots.flatMap((d) => d.steps).map((id) => graph.nodes[id]?.ops).find((ops) => ops?.copy === o.copy && ops.zone);
  return on ? `${on.zone} ${o.copy}` : null;
}

/** How many of `exps` ran in `cell`. */
export function countIn(exps: readonly Outcome[], graph: Graph, cell: Cell): number {
  const name = `${cell.zone} ${cell.copy}`;
  return exps.filter((o) => o.copy === cell.copy && ranIn(o, graph) === name).length;
}
