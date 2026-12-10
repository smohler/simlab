// The Local/Cloud radio pair for the Deploy sheet (S-144; the ribbon tab it began in is gone). Split from
// `fidelitymode.ts` so the state stays DOM-free and testable, and from `deploy.ts`
// because that file is at 239 of its 250 lines. Radios, not the select S-106b removed:
// each mode states what it costs, in the pane, at the moment of choosing.
import { fidelityMode, setFidelityMode } from "./fidelitymode.js";
import type { Fidelity } from "../apps/render/computeroute.js";

const NOTE: Record<Fidelity, string> = {
  local: "Runs in this tab; every change re-runs the week.",
  cloud:
    "Runs on the fleet below, only when you press Run. Deploy a fleet first.",
};

function option(value: Fidelity, name: string): HTMLLabelElement {
  const label = document.createElement("label");
  label.className = "mode-option";
  const input = document.createElement("input");
  input.type = "radio";
  input.name = "fidelity-mode";
  input.value = value;
  input.id = `mode-${value}`;
  input.checked = fidelityMode() === value;
  input.addEventListener("change", () => setFidelityMode(value));
  label.appendChild(input);
  label.appendChild(document.createTextNode(name));
  return label;
}

/** The whole control: the two options plus the live note for whichever is on. */
export function buildModeToggle(): HTMLElement {
  const box = document.createElement("div");
  box.className = "mode-toggle";
  box.id = "mode-toggle";
  const row = document.createElement("div");
  row.className = "mode-row";
  row.appendChild(option("local", "Local"));
  row.appendChild(option("cloud", "Cloud"));
  box.appendChild(row);
  const note = document.createElement("p");
  note.className = "mode-note";
  note.id = "mode-note";
  box.appendChild(note);
  return box;
}

/** Kept out of `buildModeToggle` for the 16-line limit, and called on every change
 * so neither the note nor the radios can describe a mode the page is not in. */
export function paintModeNote(): void {
  const note = document.getElementById("mode-note");
  if (note) note.textContent = NOTE[fidelityMode()];
  // The mode can now be set from All settings as well, so the radios follow it too.
  const on = document.getElementById(`mode-${fidelityMode()}`) as HTMLInputElement | null;
  if (on) on.checked = true;
}

const LOCAL_NOTE =
  "Nothing to deploy: Local runs in this tab. Switch to Cloud for the fleet.";

/** Everything marked `data-fleet-only` belongs to the CONTAINER fleet and has no meaning
 * in Local — they are different deployments (user, 2026-09-03). Hidden, not disabled: a
 * greyed-out "Build images" still implies Local might one day need one. */
export function paintFleetOnly(view: HTMLElement): void {
  const cloud = fidelityMode() === "cloud";
  view.querySelectorAll<HTMLElement>("[data-fleet-only]").forEach((e) => {
    e.hidden = !cloud;
  });
  let note = view.querySelector<HTMLElement>(".deploy-local-note");
  if (!note) {
    note = document.createElement("p");
    note.className = "deploy-local-note";
    note.textContent = LOCAL_NOTE;
    view.querySelector(".mode-toggle")!.after(note);
  }
  note.hidden = cloud;
}
