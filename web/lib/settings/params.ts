// The store, projected into what leaves the page: the params blob a run posts (the shape
// `collectParams` has always returned, pinned by __tests__/unit/paramscontract.test.ts and by
// tests/fixtures/allparams.json on the Rust side), a params.json file, and the command line
// that runs the same thing.
import { PARAM_KEYS, setting } from "./registry.js";
import { readParamsFile } from "./paramsfile.js";
import { allValues, getValue, isChanged, lockReason, setValues } from "./store.js";
import type { Value } from "./types.js";

/** The params a run posts: every Parameters field except the two only `--simple` reads. */
export function runParams(): Record<string, Value> {
  const keys = PARAM_KEYS.filter((k) => !setting(k)!.simpleOnly);
  return Object.fromEntries(keys.map((k) => [k, getValue(k)]));
}

/** params.json as `simlab -p` reads it: every Parameters field, absent distributions omitted. */
export function paramsFile(): string {
  const all = allValues();
  const out = Object.fromEntries(PARAM_KEYS.filter((k) => all[k] !== null).map((k) => [k, all[k]]));
  return JSON.stringify(out, null, 2);
}

export interface ParamsLoaded {
  applied: string[];
  /** Keys that are not settings of a run (`burst_size`, `seed`, a typo). */
  ignored: string[];
  /** Keys held by a lock (a declared lab, a deployed fleet), left as they are. */
  kept: string[];
  /** Old rule names read under their new ones (`readParamsFile`'s `renamed`). */
  renamed: string[];
}

/**
 * Read a params.json into the store: all of it or, on the first bad value, none of it (the
 * returned string says what was wrong). A key that is locked now keeps its value — a declared
 * lab or a running fleet owns it — and is reported as kept.
 */
export function loadParamsFile(text: string): ParamsLoaded | string {
  const read = readParamsFile(text);
  if ("error" in read) return read.error;
  const keys = Object.keys(read.patch);
  const kept = keys.filter((k) => lockReason(k) !== null);
  const applied = keys.filter((k) => !kept.includes(k));
  setValues(Object.fromEntries(applied.map((k) => [k, read.patch[k]])));
  return { applied, ignored: read.ignored, kept, renamed: read.renamed };
}

/** A line for the person: what happened, and whether it was a refusal. */
export interface Said {
  text: string;
  error: boolean;
}

const plural = (n: number, one: string): string => `${n} ${one}${n === 1 ? "" : "s"}`;

/** An import's outcome as the one line All settings shows under its heading. */
export function importMessage(out: ParamsLoaded | string): Said {
  if (typeof out === "string") return { text: `Nothing was imported: ${out}.`, error: true };
  const parts = [`Imported ${plural(out.applied.length, "setting")}`];
  if (out.kept.length) parts.push(`kept ${out.kept.join(", ")}, which the lab or a deployed fleet sets`);
  if (out.ignored.length) parts.push(`ignored ${out.ignored.join(", ")}, which a run does not read from params.json`);
  if (out.renamed.length) parts.push(`read ${out.renamed.join(", ")}, its new name`);
  return { text: `${parts.join("; ")}.`, error: false };
}

type Get = (key: string) => Value;

// A value as one shell word: a file name with a space in it would otherwise split in two.
function word(v: Value): string {
  const s = String(v);
  return /^[\w./:-]+$/.test(s) ? s : `'${s.replace(/'/g, `'\\''`)}'`;
}

function flag(cli: string, v: Value): string {
  return `${cli} ${word(v)}`;
}

/**
 * The same run from a terminal. The seed is always stated — it is what makes a week
 * repeatable; a lab file, an experiment file and the cloud are stated when in force; and the
 * cloud's clock flags only under `--fidelity cloud`, since a local run ignores them (and
 * `cli/inert.rs` warns that it did).
 */
export function buildCommand(get: Get, changed: (key: string) => boolean): string {
  const parts = ["simlab -p params.json", flag("--seed", get("seed"))];
  for (const key of ["lab", "experiments"]) if (get(key) !== null) parts.push(flag(setting(key)!.cli, get(key)));
  if (get("fidelity") !== "cloud") return parts.join(" ");
  parts.push(flag("--fidelity", "cloud"));
  for (const key of ["time_factor", "time_budget"]) if (changed(key)) parts.push(flag(setting(key)!.cli, get(key)));
  return parts.join(" ");
}

/** `buildCommand` over the page's store. */
export function commandLine(): string {
  return buildCommand(getValue, isChanged);
}
