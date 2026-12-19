// The static build (#76): the page served from plain files, with no simlab server behind it (a
// static host such as GitHub Pages). The engine still runs in this tab's WASM; everything that
// needs the server (a cloud run, a fleet, the host's logs, a run past the WASM ceilings) is
// hidden or refused by name instead of failing on a 404.
//
// Decided at BUILD time, not probed: `just build::web` passes `--define SIMLAB_STATIC=...` from
// the environment, so `SIMLAB_STATIC=1 just build::web` builds the static page and a plain build
// is the served one. A probe of `/health` at boot would decide per load, and a server that was
// slow to answer once would hide Deploy from someone who has one. Tests set
// `globalThis.SIMLAB_STATIC`, which the bare name reads when no define replaced it.
import { hasCpSat } from "./settings/dayplan.js";

declare const SIMLAB_STATIC: string | undefined;

/** True in the build for a host with no simlab server. */
export function isStatic(): boolean {
  return typeof SIMLAB_STATIC !== "undefined" && SIMLAB_STATIC === "1";
}

/** Help and reference entries about the server, the fleet and the desktop app. */
const SERVER_DOCS = new Set([
  "guide-local-cloud", "guide-deploy", "guide-logs", "guide-desktop", "fidelity", "time-factor", "time-budget",
  "plan-objective", "plan-budget",
]);

/** Sheets about the fleet and the host: Deploy and Logs. */
const SERVER_SHEETS = new Set(["deploy", "logs"]);

/** Settings that only a cloud run reads. */
const SERVER_SETTINGS = new Set(["fidelity", "time_factor", "time_budget"]);

/** Whether this build shows the doc or topic of that id. */
export function docShown(id: string): boolean {
  return !isStatic() || !SERVER_DOCS.has(id);
}

/** Settings only the CP-SAT planner reads, which only the desktop app has (lib/settings/dayplan.ts). */
const CPSAT_SETTINGS = new Set(["plan_objective", "plan_budget"]);

/** Whether this build shows the setting of that registry key. */
export function settingShown(key: string): boolean {
  if (CPSAT_SETTINGS.has(key)) return hasCpSat();
  return !isStatic() || !SERVER_SETTINGS.has(key);
}

/** Whether the server has a source checkout to bring a fleet up from (#6). An installed app's
 * has none and says so at `/api/host`. Until it has answered, or when it cannot, the page assumes
 * one, so a slow answer never hides Deploy from someone who has a fleet. */
let checkout = true;

/** What the server said about its checkout. */
export function setCheckout(has: boolean): void {
  checkout = has;
}

/** Whether this build, on this host, offers the Lab view sheet of that id. */
export function sheetShown(id: string): boolean {
  return !SERVER_SHEETS.has(id) || (!isStatic() && checkout);
}

/** Where the simlab command line is installed from: the README's Get started (#80). */
export const CLI_INSTALL = "https://github.com/smohler/simlab#get-started";

/** Said in place of a run the server would have taken. */
export const TOO_LARGE_FOR_BROWSER =
  "too large to run in the browser, and this page has no server to send it to; run it with the simlab command line";
