// The Work sheet, as the approved prototype has it: where the week's experiments come from —
// "From a pattern" (pattern.ts) or "From a file" (filepane.ts) — and in
// its header "Save as a file" (the week on screen as an experiment file the engine writes,
// WASM `week_file`) and "All settings" (All settings, Work).
//
// The store's `experiments` flag names the file in force, so the command line All settings
// shows runs the same week; a run itself takes the file's text (apps/render/state.ts).
import { week_file } from "../../../wasm.js";
import { setValue } from "../../../lib/settings/store.js";
import { activeExperimentFile, noteSaved, onWorkChange, setWorkSource, workSource, type Source } from "../../../lib/work/expfile.js";
import { showSettings } from "../settings/view.js";
import { registerSheet } from "../shell/sheets.js";
import { download } from "../widgets/download.js";
import { collectParams, readSeed } from "../state.js";
import { el, textButton } from "../editor/dom.js";
import { labJson, mountFilePane } from "./filepane.js";
import { mountList } from "./listpane.js";
import { mountPattern, mountWhen } from "./pattern.js";

const SAVED_NAME = "simlab-week.json";

function segments(): [HTMLElement, () => void] {
  const g = el("div", "seg-group");
  g.setAttribute("role", "group");
  g.setAttribute("aria-label", "Source of experiments");
  const make = (label: string, to: Source) => {
    const b = el("button", "seg", label);
    b.type = "button";
    b.addEventListener("click", () => setWorkSource(to));
    return b;
  };
  const all: [HTMLButtonElement, Source][] = [[make("Experiments", "list"), "list"], [make("Random", "pattern"), "pattern"], [make("File", "file"), "file"]];
  g.append(...all.map(([b]) => b));
  return [g, () => all.forEach(([b, s]) => b.classList.toggle("active", workSource() === s))];
}

// A file in force is the week, so it is saved as it is; otherwise the engine writes the
// generated week, and says what the format cannot carry.
function save(say: (text: string, error: boolean) => void): void {
  const f = activeExperimentFile();
  if (f) return download(f.text, f.name, "application/json");
  const out = JSON.parse(week_file(JSON.stringify(collectParams()), labJson(), BigInt(readSeed())));
  if ("error" in out) return say(`Nothing was saved: ${out.error}`, true);
  noteSaved(out.text, out.caveats);
  download(out.text, SAVED_NAME, "application/json");
  const plain = `Saved ${SAVED_NAME}: ${out.experiments} experiments. Run it with simlab --experiments ${SAVED_NAME}.`;
  say(out.caveats.length ? `Saved ${SAVED_NAME}. ${out.caveats.join(" ")}` : plain, false);
}

export function registerWorkSheet(): void {
  const said = el("p", "sheet-note");
  const say = (text: string, error: boolean) => ((said.className = error ? "sheet-notice" : "sheet-note"), (said.textContent = text));
  const [pattern, refreshGraphs] = mountPattern();
  const file = mountFilePane();
  const pane = el("div", "lab-sheet");
  const list = el("div", "sheet-section work-pane");
  list.append(mountList(), mountWhen());
  pane.append(said, list, pattern, file);
  const [seg, paintSeg] = segments();
  const paint = () => {
    list.hidden = workSource() !== "list";
    pattern.hidden = workSource() !== "pattern";
    file.hidden = workSource() !== "file";
    paintSeg();
    setValue("experiments", activeExperimentFile()?.name ?? null);
    refreshGraphs();
  };
  onWorkChange(() => (say("", false), paint()));
  const actions = [textButton("Save as a file", () => save(say)), textButton("All settings", () => showSettings("Work"))];
  registerSheet({ id: "work", title: "Work", pane, lead: [seg], actions, onShow: refreshGraphs, onHide: () => say("", false) });
  paint();
}
