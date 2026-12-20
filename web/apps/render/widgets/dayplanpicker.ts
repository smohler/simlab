// All settings' day-plan picker (issue #83), beside the rule picker: who plans the day before it
// runs (no one, the rule's own run, or CP-SAT where the desktop app has it) and how a failure is
// met (right-shift, the rest of the day planned again, or insertion repair; right-shift and
// insertion repair also non-delay, never idle while a plate waits). Both write the one
// `scheduler_type` the engine is given (lib/settings/dayplan.ts); what each choice does opens from
// the rule's note and the Scheduler entry in Help, not from text here.
import { hasCpSat, type Planner, type Repair } from "../../../lib/settings/dayplan.js";
import { lockReason, onStoreChange } from "../../../lib/settings/store.js";
import { heldPlan, option, setPlan } from "./rulepicker.js";

const PLANNERS: [Planner, string][] = [["none", "Not planned"], ["rule", "Planned by the rule"], ["cpsat", "Planned by CP-SAT"]];
const REPAIRS: [Repair, string][] = [
  ["shift", "Right-shift at failures"], ["replan", "Re-plan at failures"], ["insert", "Insertion repair at failures"],
  ["shift-nd", "Right-shift, non-delay"], ["insert-nd", "Insertion repair, non-delay"],
];

function select(label: string, choices: [string, string][]): HTMLSelectElement {
  const sel = document.createElement("select");
  sel.className = "pick pick-narrow";
  sel.setAttribute("aria-label", label);
  sel.replaceChildren(...choices.map(([value, text]) => option(text, value)));
  return sel;
}

function sync(planner: HTMLSelectElement, repair: HTMLSelectElement): void {
  const held = heldPlan();
  planner.value = held.planner;
  repair.value = held.repair;
  repair.hidden = held.planner === "none";
  const why = lockReason("scheduler_type");
  for (const sel of [planner, repair]) {
    sel.disabled = why !== null;
    sel.title = why ?? "";
  }
}

/** The two selects, bound to the store. CP-SAT is offered only where the app's server has it. */
export function dayPlanPicker(): HTMLElement[] {
  const planner = select("Day plan", PLANNERS.filter(([p]) => p !== "cpsat" || hasCpSat()));
  const repair = select("Repair", REPAIRS);
  planner.addEventListener("change", () => setPlan({ ...heldPlan(), planner: planner.value as Planner }, planner));
  repair.addEventListener("change", () => setPlan({ ...heldPlan(), repair: repair.value as Repair }, repair));
  onStoreChange((keys) => keys.includes("scheduler_type") && sync(planner, repair));
  sync(planner, repair);
  return [planner, repair];
}
