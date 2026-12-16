// The Lab sheet's workcells: which zone each bench is in, and each zone's `[[zone]]` table, its
// copies and its batch limit (crates/lab-manifest/src/zone.rs). Pure edits on the page's lab, the
// manifest's own JSON: the crate writes and reads the TOML (`lab_to_toml`/`lab_from_toml`) and
// the engine builds the copies (`graph/copies.rs`); nothing here does either.
import { dropEmpty, type Lab } from "../labmodel.js";

export interface ZoneRow {
  name: string;
  copies: number;
  /** Experiments in progress in one copy at once; null: any. */
  batches: number | null;
}

/** Every zone a bench is in, in file order, with its table's copies and batches. */
export function zonesOf(lab: Lab): ZoneRow[] {
  const names = [...new Set(lab.bench.flatMap((b) => (b.zone ? [b.zone] : [])))];
  return names.map((name) => {
    const t = lab.zone?.find((z) => z.name === name);
    return { name, copies: t?.copies ?? 1, batches: t?.batches ?? null };
  });
}

/** Bench `b` in `zone`; a blank name takes it out of any. A table no bench is in goes with it. */
export function setBenchZone(lab: Lab, b: number, zone: string): Lab {
  const next = structuredClone(lab);
  const name = zone.trim();
  if (name) next.bench[b].zone = name;
  else delete next.bench[b].zone;
  return dropEmpty(next);
}

/** `name`'s copies and batch limit. One copy and no limit is a plain zone, which needs no table. */
export function setZoneTable(lab: Lab, name: string, copies: number, batches: number | null): Lab {
  const tables = lab.zone ?? [];
  const table = { name, copies, ...(batches === null ? {} : { batches }) };
  const at = tables.findIndex((z) => z.name === name);
  const kept = tables.filter((z) => z.name !== name);
  const zone = copies === 1 && batches === null ? kept : at < 0 ? [...tables, table] : tables.map((z, i) => (i === at ? table : z));
  const { zone: _, ...without } = lab;
  return zone.length ? { ...without, zone } : without;
}
