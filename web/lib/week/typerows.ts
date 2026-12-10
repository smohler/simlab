// Which instruments share a row where busy figures are drawn (lib/week/hours.ts): a row per type
// where the lab types its instruments, and a row per class everywhere else. The band is short, so
// past `most` rows the busiest types keep rows of their own, and what is left of their class is one
// row, weighted by its instruments: the bottleneck is never the thing folded away.
import type { ClassUse, Results, TypeUse } from "../types.js";

export interface BusyRow {
  class: string;
  /** What to call it; "" when the class's icon says it all. */
  name: string;
  /** Where its types stand in `type_use`, and how many instruments each has; null = the class's own. */
  of: { at: number; instruments: number }[] | null;
}

/** The types given rows of their own, busiest first, while the rows fit. Every class has one
 * already, and the last of a class's types takes over the class's row. */
function split(classes: readonly ClassUse[], types: readonly TypeUse[], most: number): Set<TypeUse> {
  const own = new Set<TypeUse>();
  let rows = classes.length;
  for (const t of [...types].filter((x) => x.type !== null).sort((a, b) => b.busy_pct - a.busy_pct)) {
    const left = types.filter((x) => x.class === t.class && !own.has(x));
    if (left.length > 1 && rows >= most) continue;
    if (left.length > 1) rows++;
    own.add(t);
  }
  return own;
}

/** A class's rows: its own types, then whatever is left of it. */
function rowsOf(cls: string, types: readonly TypeUse[], own: ReadonlySet<TypeUse>): BusyRow[] {
  const part = (t: TypeUse) => ({ at: types.indexOf(t), instruments: t.instruments });
  const held = types.filter((t) => t.class === cls);
  const named = held.filter((t) => own.has(t)).map((t) => ({ class: cls, name: t.type ?? "", of: [part(t)] }));
  const rest = held.filter((t) => !own.has(t));
  if (!named.length) return [{ class: cls, name: "", of: null }];
  if (!rest.length) return named;
  return [...named, { class: cls, name: "Other", of: rest.map(part) }];
}

/** The rows to draw, at most `most` unless the lab holds more classes than that. */
export function busyRows(r: Results, most: number): BusyRow[] {
  const classes = r.class_use ?? [];
  const types = r.type_use ?? [];
  const own = split(classes, types, most);
  return classes.flatMap((c) => rowsOf(c.class, types, own));
}
