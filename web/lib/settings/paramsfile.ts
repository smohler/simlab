// Reading a params.json: the file `simlab -p` reads and All settings imports. It is checked
// whole before anything is applied, so a file with one bad value changes nothing — the rule
// the lab file follows too ("nothing is replaced until the whole file reads cleanly").
//
// The checks are the ones the Rust deserializer would make (crates/model/src/parameters/types.rs), no
// stricter, plus one it does not: a scheduler name must be one of the 29, because `from_name`
// falls back to fcfs on anything else without a word. An old name (`greedy`, `critical`) loads as
// the rule it now is (`random`, `heft`) and is reported, as on the command line. A key
// `Parameters` does not have is ignored, as serde ignores it, and reported; `burst_size` is the
// deprecated one.
//
// Pure: no store, no DOM. `lib/settings/params.ts` applies what this returns.
import { VARIANT_FIELDS } from "../distributions/types.js";
import { setting } from "./registry.js";
import { SCHEDULER_ALIASES } from "./schedulers.js";
import { isKnownRule, needsServer } from "./dayplan.js";
import type { DistValue, Setting, Value } from "./types.js";

export interface ParamsRead {
  /** Every recognised key, with its value in the store's own shape. */
  patch: Record<string, Value>;
  /** Keys in the file that are not Parameters fields. */
  ignored: string[];
  /** Old rule names read under their new ones, e.g. `scheduler_type "greedy" as "random"`. */
  renamed: string[];
}

/** What went wrong, worded for the person who wrote the file. */
export type ParamsError = { error: string };

type Check = (s: Setting, v: unknown) => Value | ParamsError;

const isNum = (v: unknown): v is number => typeof v === "number" && Number.isFinite(v);
const fail = (s: Setting, why: string): ParamsError => ({ error: `${s.key} ${why}` });
const isError = (v: Value | ParamsError): v is ParamsError => v !== null && typeof v === "object" && "error" in v;
const shown = (v: unknown): string => JSON.stringify(v) ?? String(v);

function checkNumber(s: Setting, v: unknown): Value | ParamsError {
  if (v === null && s.optional) return null;
  if (!isNum(v)) return fail(s, `is ${shown(v)}, not a number`);
  if (!s.int) return v;
  if (!Number.isInteger(v) || v < 0) return fail(s, `is ${v}, not a whole number of 0 or more`);
  return s.max !== undefined && v > s.max ? fail(s, `is ${v}, more than ${s.max}`) : v;
}

function checkParams(s: Setting, type: string, params: unknown): DistValue | ParamsError {
  const fields = VARIANT_FIELDS[type];
  if (!params || typeof params !== "object") return fail(s, `needs "params" for a ${type} distribution`);
  const given = params as Record<string, unknown>;
  const bad = fields.find((f) => !isNum(given[f]));
  if (bad) return fail(s, `needs a number for "${bad}" in a ${type} distribution (it takes ${fields.join(", ")})`);
  return { type, params: Object.fromEntries(fields.map((f) => [f, given[f] as number])) };
}

// A distribution is minutes (a constant) or `{"type", "params"}`; an optional one may be null.
function checkDist(s: Setting, v: unknown): Value | ParamsError {
  if (v === null && s.optional) return null;
  if (isNum(v)) return { type: "constant", params: { value: v } };
  const d = v as { type?: unknown; params?: unknown } | null;
  if (!d || typeof d !== "object" || Array.isArray(d)) return fail(s, `is ${shown(v)}, not minutes or a distribution`);
  const type = typeof d.type === "string" ? d.type : "";
  if (!(type in VARIANT_FIELDS)) {
    return fail(s, `has distribution type ${shown(d.type)}; it can be ${Object.keys(VARIANT_FIELDS).join(", ")}`);
  }
  return checkParams(s, type, d.params);
}

// Six shares (Storage, Single/Long, Multi/Short, Multi/Long, Trash, Single/Short), or the first five
// with Single/Short 0 (`parameters/ratios.rs`), each 0 to 1, adding up to 1 within the CLI's own
// tolerance (serde.rs).
function checkRatios(s: Setting, v: unknown): Value | ParamsError {
  const ok = Array.isArray(v) && (v.length === 5 || v.length === 6) && v.every(isNum);
  if (!ok) return fail(s, "must be five or six numbers: Storage, Single/Long, Multi/Short, Multi/Long, Trash, then Single/Short (0 if left out)");
  if (v.some((r) => r < 0 || r > 1)) return fail(s, "has a share outside 0 to 1");
  const sum = v.reduce((a, b) => a + b, 0);
  return Math.abs(sum - 1) > 0.001 ? fail(s, `must add up to 1, not ${+sum.toFixed(6)}`) : [...v, 0].slice(0, 6);
}

// Four weights (Single/Long, Multi/Short, Multi/Long, Single/Short), or the first three with the fourth
// 0 (`parameters/mix.rs`), none negative, not all zero (`Parameters::validate`).
function checkMix(s: Setting, v: unknown): Value | ParamsError {
  const ok = Array.isArray(v) && (v.length === 3 || v.length === 4) && v.every(isNum);
  if (!ok) return fail(s, "must be three or four numbers: Single/Long, Multi/Short, Multi/Long, then Single/Short (0 if left out)");
  if (v.some((w) => w < 0)) return fail(s, "has a negative weight");
  return v.every((w) => w === 0) ? fail(s, "is all zero") : [...v, 0, 0, 0, 0].slice(0, 4);
}

function checkScheduler(s: Setting, v: unknown): Value | ParamsError {
  const known = typeof v === "string" && isKnownRule(v);
  const cpsat = typeof v === "string" && needsServer(v) ? " (CP-SAT plans only in the desktop app and the command line)" : "";
  return known ? v : fail(s, `is ${shown(v)}, not one of the 34 rule names, planned:<rule>, replanned:<rule>, reinserted:<rule>, planned-nd:<rule> or reinserted-nd:<rule>${cpsat}`);
}

// One of the setting's options (`plan_objective`), as the engine checks it.
function checkEnum(s: Setting, v: unknown): Value | ParamsError {
  const options = s.options ?? [];
  return typeof v === "string" && options.includes(v) ? v : fail(s, `is ${shown(v)}, not one of ${options.join(", ")}`);
}

// An old rule name's new one, or the value as given.
function canonical(s: Setting, raw: unknown): unknown {
  return s.kind === "scheduler" && typeof raw === "string" ? (SCHEDULER_ALIASES[raw] ?? raw) : raw;
}

const CHECKS: Partial<Record<Setting["kind"], Check>> = {
  number: checkNumber,
  distribution: checkDist,
  ratios: checkRatios,
  mix: checkMix,
  scheduler: checkScheduler,
  enum: checkEnum,
};

function parse(text: string): { file: Record<string, unknown> } | ParamsError {
  let parsed: unknown;
  try {
    parsed = JSON.parse(text);
  } catch (e) {
    return { error: `this is not valid JSON (${e instanceof Error ? e.message : String(e)})` };
  }
  if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return { error: "a settings file is one JSON object, { ... }" };
  return { file: parsed as Record<string, unknown> };
}

// An old name read under its new one: say so.
function report(read: ParamsRead, s: Setting, raw: unknown, named: unknown): void {
  if (named !== raw) read.renamed.push(`${s.key} ${shown(raw)} as ${shown(named)}`);
}

/** Check a params.json whole. Either every value it holds, or the first thing wrong with it. */
export function readParamsFile(text: string): ParamsRead | ParamsError {
  const parsed = parse(text);
  if ("error" in parsed) return parsed;
  const read: ParamsRead = { patch: {}, ignored: [], renamed: [] };
  for (const [key, raw] of Object.entries(parsed.file)) {
    const s = setting(key);
    if (!s || s.scope !== "param") {
      read.ignored.push(key);
      continue;
    }
    const named = canonical(s, raw);
    const v = CHECKS[s.kind]!(s, named);
    if (isError(v)) return v;
    report(read, s, raw, named);
    read.patch[key] = v;
  }
  olderStorageTime(read.patch);
  return read;
}

// A file without `storage_time` predates it: storage and Single/Short shared `single_short_time`,
// so storage takes that value, as the engine reads such a file (crates/model/src/parameters/serde.rs).
function olderStorageTime(patch: Record<string, Value>): void {
  const shared = patch.single_short_time;
  if (shared !== undefined && !("storage_time" in patch)) patch.storage_time = structuredClone(shared);
}
