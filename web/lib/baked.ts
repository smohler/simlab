// Which parameters a deployment BAKES into its containers, and which take effect on
// the next run (S-133).
//
// The baked set is `protocol::FacilitySpec` (crates/workload/src/protocol/mod.rs) — the one blob
// `fidelity::spec` writes to facility.json, which the bridge's `cluster::manifest` turns
// into the device pods' environment (TIME_FACTOR, FAIL_RATE, DOWNTIME, POLL_INTERVAL_MS),
// their `devices.json` (ids, types, operations, per-device seeds) and the scheduler
// annotation. A device draws its failures from the FAIL_RATE it was DEPLOYED with, so
// changing one of these changes the fleet, not the run — it needs a re-deploy, never a
// silent relaunch.
//
// Everything else (demand shape, workload counts, streams, transit and hold times) is
// free: the host sends it per task and a deployed fleet honours it immediately.
//
// `time_factor` and `time_budget_secs` are FacilitySpec fields too, set in All settings → Run
// and posted with every deploy verb; `poll_interval_ms` alone has no control and cannot
// drift (S-131 — hardcoded, no flag moves it).
//
// Which keys are baked is the registry's `baked` flag (lib/settings/registry.ts); the values are
// read from the params store, never from a control, so a view that is not on screen still
// counts.
import { BAKED_KEYS } from "./settings/registry.js";
import { getValue, setLock } from "./settings/store.js";

export { BAKED_KEYS };

function text(key: string): string {
  const v = getValue(key);
  return Array.isArray(v) ? v.join(", ") : String(v);
}

// The value each baked setting currently holds, as text, so a drift message can quote it.
export function readBaked(): Record<string, string> {
  return Object.fromEntries(BAKED_KEYS.map((k) => [k, text(k)]));
}

// The baked settings whose value no longer matches what was deployed.
export function bakedDrift(deployed: Record<string, string>): string[] {
  const now = readBaked();
  return Object.keys(deployed).filter((id) => now[id] !== undefined && now[id] !== deployed[id]);
}

// `key: was -> now`, for a message that names what has to be rebuilt rather than only
// that something was.
export function driftText(deployed: Record<string, string>, ids: string[]): string {
  const now = readBaked();
  return ids.map((id) => `${id} ${deployed[id]} -> ${now[id]}`).join(", ");
}

const LOCKED = "Baked into the deployed fleet; tear it down to change this";

// Read-only while a fleet holds these values (S-180).
//
// A baked value is container ENVIRONMENT: a device draws its failures from the FAIL_RATE it
// was BUILT with and moves only when the container is recreated (S-133b). Nothing here can
// apply an edit to a running fleet — there is no container manager, and the run path answers
// a changed facility with a refusal, not a relaunch. So the setting is closed rather than
// editable-and-then-refused (user, 2026-09-09: *"it is just not clear how this would even
// work"*). `down` is what frees them, which is the sequence the Deploy sheet already asks for.
//
// A lock is the store's, not a control's: every view showing a baked setting disables it, and
// `collectParams` still reads it, so a locked lab still describes the fleet it is locked to.
export function lockBaked(locked: boolean): void {
  setLock("fleet", BAKED_KEYS, locked ? LOCKED : null);
}
