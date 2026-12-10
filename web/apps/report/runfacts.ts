// What a report says about the run: the rule, the lab, the mode, and whether a week is on screen.
import { fidelityMode } from "../../lib/fidelitymode.js";
import { SETTINGS } from "../../lib/settings/registry.js";
import { labSummary } from "../../lib/settings/summary.js";
import { getValue, isChanged } from "../../lib/settings/store.js";
import { labDraft } from "../render/editor/store.js";
import type { RenderState } from "../render/state.js";
import { declaredLab } from "../render/shell/speccol.js";
import { fleetContainers } from "../render/deploy.js";
import { offerFacts } from "./facts.js";

function onScreen(s: RenderState): string {
  if (!s.simData) return `no run${s.runError ? `: ${s.runError}` : ""}`;
  return `a run at minute ${s.simTime.toFixed(0)} of ${s.simData.results.sim_span.toFixed(0)}, ${s.playing ? "playing" : "paused"}`;
}

function changed(): string {
  const set = SETTINGS.filter((s) => isChanged(s.key)).map((s) => `${s.key}=${JSON.stringify(getValue(s.key))}`);
  return set.join(" ") || "none";
}

export function offerRunFacts(state: RenderState): void {
  offerFacts(() => [["on screen", `${onScreen(state)} (${state.viewMode})`]]);
  offerFacts(() => [["mode", `${fidelityMode()}; the screen belongs to ${state.owner}`], ["containers last counted", String(fleetContainers() ?? "not asked")]]);
  offerFacts(() => [["lab", `${labDraft() ? "declared" : "random layout"}, ${JSON.stringify(labSummary(declaredLab()))}`]]);
  offerFacts(() => [["settings changed from the default", changed()]]);
}
