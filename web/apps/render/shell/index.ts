// The app shell, mounted once: the five views and their router, the Lab view's spec column
// and sheets, Compare, All settings and Help. Everything it mounts reads and writes the params store
// (lib/settings/store.ts); nothing here owns a value.
import { fidelityMode, onFidelityChange, setFidelityMode } from "../../../lib/fidelitymode.js";
import { getValue, onStoreChange, setValue } from "../../../lib/settings/store.js";
import type { Fidelity } from "../computeroute.js";
import { mountSettingsView } from "../settings/view.js";
import { mountHelp } from "./help.js";
import { registerLabSheets } from "./labsheets.js";
import { mountRouter } from "./router.js";
import { mountSheets } from "./sheets.js";
import { mountSpecColumn } from "./speccol.js";
import { mountStart } from "./start.js";
import { mountCompare } from "../../analysis/compare.js";
import { mountAutoRank } from "../../analysis/ranking.js";

// `--fidelity` is a setting like any other in All settings, but the page's Local/Cloud mode
// (lib/fidelitymode.ts) is what every run and the Deploy sheet obey, with its hazards held
// shut there (no reactive runs in Cloud, nothing persisted). So the store follows the mode and
// the mode follows the store; neither is a second source of truth.
function syncFidelity(): void {
  const mark = (m: Fidelity) => ((document.body.dataset.fidelity = m), setValue("fidelity", m));
  mark(fidelityMode());
  onFidelityChange(mark);
  onStoreChange((keys) => {
    if (!keys.includes("fidelity")) return;
    setFidelityMode(getValue("fidelity") as Fidelity);
    // A mode refused (a static build's Cloud, #76) puts the store back on the mode in force.
    if (getValue("fidelity") !== fidelityMode()) setValue("fidelity", fidelityMode());
  });
}

export function mountShell(): void {
  mountRouter("start");
  mountSheets();
  registerLabSheets();
  mountSpecColumn();
  const start = document.getElementById("view-start");
  if (start) mountStart(start);
  const settings = document.getElementById("view-settings");
  if (settings) mountSettingsView(settings);
  mountHelp();
  const compare = document.getElementById("view-compare");
  if (compare) mountCompare(compare);
  mountAutoRank();
  syncFidelity();
}
