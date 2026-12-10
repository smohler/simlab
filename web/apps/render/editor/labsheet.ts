// The Lab sheet, as the approved prototype has it: "Approximate" (the random layout
// and its five classes, approx.ts) or "Exact" (the lab bench by bench, with
// the inspector, exact.ts), and in its header the ways a lab comes and goes — import a file,
// save one, every lab setting in All settings.
//
// Clicking an instrument on the canvas opens this sheet in Exact on that instrument; dragging
// one between benches does not open anything. While a declared lab is in force the
// random-layout settings are LOCKED in the params store, not merely ignored: an input that
// looks live but changes nothing is the failure `cli/inert.rs` exists to prevent on the CLI
// side. The store's `lab` flag names the file the lab exports as, what `simlab --lab` reads.
import type { Lab } from "../../../lib/labmodel.js";
import { setLock, setValue } from "../../../lib/settings/store.js";
import { onRunApplied } from "../state.js";
import { showSettings } from "../settings/view.js";
import { openSheet, registerSheet } from "../shell/sheets.js";
import { mountApprox } from "./approx.js";
import { mountHours } from "./hours.js";
import { mountExact } from "./exact.js";
import { registerImportSheet } from "./importsheet.js";
import { exportToml, labFileName } from "./io.js";
import { currentLab, labDraft, onInspect, onViewChange, refusal } from "./store.js";
import { el, textButton } from "./dom.js";

type Mode = "approx" | "exact";

const RANDOM_LAYOUT_KEYS = ["bpa_num", "ipb_num", "dist_balance", "node_type_ratios"];
const SET_BY_LAB = "Set by the declared lab; Discard edits to unlock";

let mode: Mode = "approx";
let paintMode: () => void = () => {};

function freeze(lab: Lab | null): void {
  setLock("lab", RANDOM_LAYOUT_KEYS, lab ? SET_BY_LAB : null);
  setValue("lab", lab ? labFileName(lab) : null);
}

const modeHeard = new Set<() => void>();

function setMode(next: Mode): void {
  mode = next;
  paintMode();
  for (const fn of [...modeHeard]) fn();
}

/** Whether the Lab sheet is on "Exact": the spec column's mode says so too,
 * as the prototype's does, whether or not a lab is declared yet. */
export function labSheetExact(): boolean {
  return mode === "exact";
}

export function onLabSheetMode(fn: () => void): void {
  modeHeard.add(fn);
}

function segment(label: string, to: Mode): HTMLButtonElement {
  const b = el("button", "seg", label);
  b.type = "button";
  b.dataset.mode = to;
  b.addEventListener("click", () => setMode(to));
  return b;
}

function segments(): HTMLElement {
  const g = el("div", "seg-group");
  g.setAttribute("role", "group");
  g.setAttribute("aria-label", "Lab detail");
  g.append(segment("Approximate", "approx"), segment("Exact", "exact"));
  return g;
}

function actions(say: (t: string) => void): HTMLElement[] {
  const save = () => {
    const lab = currentLab();
    say(lab ? (exportToml(lab) ?? "") : "Nothing has run yet.");
  };
  return [
    textButton("Import a lab", () => openSheet("importlab")),
    textButton("Save as a file", save),
    textButton("All settings", () => showSettings("Lab")),
  ];
}

/** Open the Lab sheet in Exact (the Start view's "Will my layout work?"). */
export function openExactLab(): void {
  setMode("exact");
  openSheet("lab");
}

/** Register the Lab sheet and the Import a lab sheet it opens. */
export function registerLabSheet(): void {
  const notice = el("p", "sheet-notice");
  const say = (t: string) => (notice.textContent = t);
  const approx = mountApprox();
  const [exact, repaintExact] = mountExact();
  const pane = el("div", "lab-sheet");
  pane.append(notice, mountHours(), approx, exact);
  const seg = segments();
  paintMode = () => {
    approx.hidden = mode !== "approx";
    exact.hidden = mode !== "exact";
    seg.querySelectorAll<HTMLElement>(".seg").forEach((b) => b.classList.toggle("active", b.dataset.mode === mode));
  };
  registerSheet({ id: "lab", title: "Lab", pane, lead: [seg], actions: actions(say) });
  registerImportSheet(() => setMode("exact"));
  onInspect(() => (setMode("exact"), openSheet("lab")));
  onViewChange(() => (freeze(labDraft()), say(refusal() ?? "")));
  onRunApplied(repaintExact);
  freeze(labDraft());
  paintMode();
}
