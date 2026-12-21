// `[lab] measure` as the page keeps it (#130): the instrument types a generated experiment is
// measured at. The engine refuses a lab whose `measure` names a type no single or multi instrument
// states (crates/lab-manifest/src/validate.rs), so every edit keeps it valid: a type renamed on its
// last instrument is renamed here too, and an edit that would leave a measured type with no
// instrument is refused with the reason (labmodel.ts `walkable`).
import type { Instrument, Lab } from "../labmodel.js";

/** Types are one when they read the same, case and surrounding spaces aside (`graph::same_type`). */
export const sameType = (a: string, b: string): boolean => a.trim().toLowerCase() === b.trim().toLowerCase();

/** Storage and trash work on no plate, so neither measures. */
const works = (i: Instrument): boolean => i.capacity === "single" || i.capacity === "multi";

/** The types an instrument of the lab that can measure states, each once, in the lab's order. */
export function measurableTypes(lab: Lab): string[] {
  const out: string[] = [];
  for (const i of lab.bench.flatMap((b) => b.instruments)) {
    const t = i.type?.trim();
    if (t && works(i) && !out.some((o) => sameType(o, t))) out.push(t);
  }
  return out;
}

const holds = (lab: Lab, type: string): boolean => measurableTypes(lab).some((t) => sameType(t, type));

/** Why `lab`'s `measure` would be refused, or null when every type it names is still held. */
export function measureRefusal(lab: Lab): string | null {
  const gone = (lab.lab.measure ?? []).find((t) => !holds(lab, t));
  return gone === undefined ? null : `the lab measures at ${gone}, and that would leave it no ${gone}; keep one, or stop measuring at it first`;
}

/** `lab` measuring at `types`; none is no `measure` at all, which measures at any Single/Long. */
export function measuredAt(lab: Lab, types: readonly string[]): Lab {
  const { measure: _, ...rest } = lab.lab;
  return { ...lab, lab: types.length ? { ...rest, measure: [...types] } : rest };
}

/** `next` after the instrument that was `was` became `now`: when that renamed the type on its last
 * instrument to a name no instrument of `prev` held, the type is still measured, under its new name. */
export function followRename(prev: Lab, next: Lab, was: Instrument, now: Instrument): Lab {
  const [from, to] = [was.type?.trim(), now.type?.trim()];
  const measure = next.lab.measure ?? [];
  if (!from || !to || !works(now) || holds(next, from) || holds(prev, to)) return next;
  if (!measure.some((t) => sameType(t, from))) return next;
  return measuredAt(next, measure.map((t) => (sameType(t, from) ? to : t)));
}
