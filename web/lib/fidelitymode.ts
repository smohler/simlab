// The PAGE's Local/Cloud mode (S-144), holding shut the two hazards S-106b removed a
// fidelity control FOR: `reactiveRunsAllowed()` is false in Cloud so a slider drag never
// dispatches to a fleet, and the mode is NOT persisted so a reload starts Local and
// cannot address a fleet unattended. Deliberately no localStorage.
import type { Fidelity } from "../apps/render/computeroute.js";
import { isStatic } from "./staticmode.js";

let mode: Fidelity = "local";
const listeners = new Set<(m: Fidelity) => void>();

export function fidelityMode(): Fidelity {
  return mode;
}

/** False in Cloud: the debounced re-run must not dispatch to a fleet (S-106b). */
export function reactiveRunsAllowed(): boolean {
  return mode === "local";
}

export function onFidelityChange(fn: (m: Fidelity) => void): void {
  listeners.add(fn);
}

/** A static build has no server to reach a fleet through (#76), so it stays Local. */
export function setFidelityMode(next: Fidelity): void {
  if (next === mode || (next === "cloud" && isStatic())) return;
  mode = next;
  for (const fn of listeners) fn(mode);
}

/** Test seam only: the module is page-global state, so a test that flips it must
 * put it back or the next test inherits Cloud. */
export function resetFidelityMode(): void {
  mode = "local";
  listeners.clear();
}
