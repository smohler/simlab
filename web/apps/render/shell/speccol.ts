// The Lab view's spec column: what this run is made of, one tight line each (lib/settings/summary.ts)
// — the lab, the work, and the rules — plus the header's lab title. The rule's description and
// the note on which rules are the algorithms their names say open from the ⓘ beside the picker,
// never at rest (user, 2026-11-29); the failure line opens its two settings (failline.ts). It repaints from the
// params store, the lab editor and the Work sheet's file, so a value changed anywhere (a sheet, All settings, an
// edit on the canvas) is described here at once.
import { failureSentence, labSummary, workSummary, type DeclaredLab, type FileWork } from "../../../lib/settings/summary.js";
import { getValue, onStoreChange } from "../../../lib/settings/store.js";
import { activeExperimentFile, listInForce, onWorkChange } from "../../../lib/work/expfile.js";
import { labDraft, onViewChange } from "../editor/store.js";
import { labSheetExact, onLabSheetMode } from "../editor/labsheet.js";
import { RULES_STATUS } from "../../../lib/settings/schedulers.js";
import { bindRuleNote, bindRulePicker } from "../widgets/rulepicker.js";
import { infoButton, text as para } from "../widgets/popover.js";
import { mountFailLine } from "./failline.js";

/** The declared lab as the summaries describe it; `null` on the random layout. */
export function declaredLab(): DeclaredLab | null {
  const lab = labDraft();
  if (!lab) return null;
  const instruments = lab.bench.reduce((n, b) => n + b.instruments.length, 0);
  return { name: lab.lab.name, benches: lab.bench.length, instruments, benchNames: lab.bench.map((b) => b.name) };
}

function fileWork(): FileWork | null {
  const f = activeExperimentFile();
  return f ? { name: f.name, experiments: f.described.experiments, list: listInForce() } : null;
}

/** A one-line spec: truncated by CSS if it must be, so the whole of it is its title too. */
function text(id: string, value: string): void {
  const el = document.getElementById(id);
  if (!el) return;
  el.textContent = value;
  if (el.classList.contains("spec-line")) el.title = value;
}

/** The ⓘ beside the rule picker: what the rule in use does, and which rules are named algorithms. */
function mountRuleInfo(slot: HTMLElement): void {
  const info = infoButton("About this rule", { className: "pop-wide" });
  const note = para("");
  bindRuleNote(note);
  info.set([note, para(RULES_STATUS, "pop-text pop-muted")]);
  slot.replaceWith(info.root);
}

function paint(): void {
  const lab = labSummary(declaredLab());
  const work = workSummary(getValue, fileWork());
  text("lab-title", lab.title);
  text("lab-mode", labSheetExact() ? "Exact" : lab.mode);
  text("lab-summary", lab.text);
  text("work-mode", work.mode);
  text("work-summary", work.text);
  text("fail-line", failureSentence());
}

export function mountSpecColumn(): void {
  const pick = document.getElementById("rule-pick") as HTMLSelectElement | null;
  if (pick) bindRulePicker(pick);
  const slot = document.getElementById("rule-info");
  if (slot) mountRuleInfo(slot);
  const fail = document.getElementById("fail-line");
  if (fail instanceof HTMLButtonElement) mountFailLine(fail);
  onStoreChange(paint);
  onViewChange(paint);
  onWorkChange(paint);
  onLabSheetMode(paint);
  paint();
}
