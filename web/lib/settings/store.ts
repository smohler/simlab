// The page's params store: the ONE place the current value of every setting lives. Every
// control on every view reads from it and writes to it; nothing reads a value back out of
// the DOM. `collectParams` (apps/render/state.ts) is a projection of it (params.ts).
//
// It starts at the PAGE defaults, which differ from the command line's on purpose: a small
// lab that copes with its week and has room to grow (user, 2026-11-30). Five benches, because
// specialized benches need one per class or Compare's arrangement has no trash; seven instruments
// each, with a second Single/Long and Multi/Long where the work is; routine work, 800 a week:
// about 13% waiting and 80% on time, worsening steadily as any of it grows. The old 5 x 5 at 900
// screens offered Single/Long three times what it could do (0% on time).
// __tests__/integration/api.test.ts holds the defaults to that. "Changed" in All settings is
// measured against the registry's command-line default, not these.
//
// Locks are per SOURCE (a deployed fleet, a declared lab), because two of them can hold the
// same key and freeing one must not free the other.
import { SETTINGS, setting } from "./registry.js";
import type { Value } from "./types.js";

export const PAGE_DEFAULTS: Readonly<Record<string, Value>> = {
  bpa_num: 5, ipb_num: 7, node_type_ratios: [0.15, 0.3, 0.15, 0.25, 0.15, 0],
  total_experiments: 800, samples_min: 1, samples_max: 2, steps_min: 2, steps_max: 3,
};

/** Who caused a change; a control passes itself so it can skip repainting its own edit. */
export type Origin = unknown;
export type Listener = (keys: string[], origin: Origin) => void;

const values = new Map<string, Value>();
const locks = new Map<string, Map<string, string>>();
const listeners = new Set<Listener>();

function clone(v: Value): Value {
  if (v === null || typeof v !== "object") return v;
  return Array.isArray(v) ? [...v] : { type: v.type, params: { ...v.params } };
}

function pageDefault(key: string): Value {
  return key in PAGE_DEFAULTS ? PAGE_DEFAULTS[key] : setting(key)!.def;
}

function emit(keys: string[], origin: Origin): void {
  for (const fn of [...listeners]) fn(keys, origin);
}

/** Test seam, like `resetFidelityMode`: back to the page defaults, with no locks and no
 * listeners. The module is page-global state, so a test that changes it must put it back. */
export function resetStore(): void {
  values.clear();
  locks.clear();
  listeners.clear();
  for (const s of SETTINGS) values.set(s.key, clone(pageDefault(s.key)));
}

export function getValue(key: string): Value {
  if (!values.has(key)) throw new Error(`no setting named ${key}`);
  return clone(values.get(key)!);
}

/** A number-valued setting. */
export function num(key: string): number {
  return getValue(key) as number;
}

function same(a: Value, b: Value): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

/**
 * Write several values at once; listeners hear one change naming every key that moved.
 *
 * A key held by a lock is REFUSED, whoever asks, and returned. A control disables itself while
 * locked, but the one-click actions (This week's "Use <rule>", a row of the Rules ranking, a
 * Compare closing) write here directly, and a deployed fleet's baked value must not drift from
 * the fleet under them (S-180).
 */
export function setValues(patch: Record<string, Value>, origin?: Origin): string[] {
  const refused = Object.keys(patch).filter((k) => lockReason(k) !== null);
  const moved = Object.keys(patch).filter((k) => {
    if (!values.has(k)) throw new Error(`no setting named ${k}`);
    return !refused.includes(k) && !same(values.get(k)!, patch[k]);
  });
  for (const k of moved) values.set(k, clone(patch[k]));
  if (moved.length) emit(moved, origin);
  return refused;
}

export function setValue(key: string, value: Value, origin?: Origin): string[] {
  return setValues({ [key]: value }, origin);
}

/** Every value, for a snapshot or an export. */
export function allValues(): Record<string, Value> {
  return Object.fromEntries([...values.keys()].map((k) => [k, getValue(k)]));
}

/** Subscribe to changes; returns the unsubscribe. */
export function onStoreChange(fn: Listener): () => void {
  listeners.add(fn);
  return () => listeners.delete(fn);
}

/** Lock (`reason` given) or free (`null`) `keys` on behalf of `source`. */
export function setLock(source: string, keys: readonly string[], reason: string | null): void {
  const changed: string[] = [];
  for (const k of keys) {
    const held = locks.get(k) ?? new Map<string, string>();
    const before = held.get(source) ?? null;
    if (reason === null) held.delete(source);
    else held.set(source, reason);
    locks.set(k, held);
    if (before !== reason) changed.push(k);
  }
  if (changed.length) emit(changed, undefined);
}

/** Why `key` cannot be edited now, or `null` when it can. */
export function lockReason(key: string): string | null {
  const held = locks.get(key);
  return held && held.size ? [...held.values()][0] : null;
}

/** Why any of `keys` cannot be edited now (the first lock found), or `null` when none is held. */
export function lockOf(keys: readonly string[]): string | null {
  for (const k of keys) {
    const why = lockReason(k);
    if (why) return why;
  }
  return null;
}

/** Whether the value differs from the command-line default. */
export function isChanged(key: string): boolean {
  return !same(getValue(key), setting(key)!.def);
}

resetStore();
