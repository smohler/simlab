// The Work sheet's "From a file": drop a .json file or choose one, or download an
// example; what each experiment lists, and where every field is explained. A chosen file is
// checked by the engine exactly as a run would check it (WASM `describe_experiments`) and,
// when it passes, becomes the week at once. A refusal is the engine's own sentence, shown as
// it is, and changes nothing.
import { describe_experiments, week_file } from "../../../wasm.js";
import { DOSE_RESPONSE, EXP_SNIPPET, SCREENS_WEEK } from "../../../lib/work/examples.js";
import { experimentFile, fileSentence, onWorkChange, savedCaveats, savedSentence, setExperimentFile, setWorkSource } from "../../../lib/work/expfile.js";
import { preset } from "../../../lib/work/presets.js";
import { download, filePicker } from "../widgets/download.js";
import { showHelp } from "../shell/help.js";
import { labDraft } from "../editor/store.js";
import { collectParams, readSeed } from "../state.js";
import { button, el, textButton } from "../editor/dom.js";

type Say = (t: string) => void;

/** The declared lab as the WASM entries take it: its JSON, or empty for the random layout. */
export function labJson(): string {
  const lab = labDraft();
  return lab ? JSON.stringify(lab) : "";
}

function take(text: string, name: string, say: Say): void {
  const out = JSON.parse(describe_experiments(JSON.stringify(collectParams()), text, labJson(), BigInt(readSeed())));
  if ("error" in out) return say(`${name} could not be used: ${out.error}`);
  say("");
  setExperimentFile({ name, text, described: out });
}

function dropZone(picker: HTMLInputElement, say: Say): HTMLElement {
  const zone = el("div", "drop");
  const line = el("span", "drop-line", "Drop a ");
  line.append(el("span", "mono", ".json"), " experiment file here");
  zone.append(line, button("Choose a file", () => picker.click()));
  zone.addEventListener("dragover", (e) => (e.preventDefault(), zone.classList.add("over")));
  zone.addEventListener("dragleave", () => zone.classList.remove("over"));
  zone.addEventListener("drop", async (e) => {
    e.preventDefault();
    zone.classList.remove("over");
    const f = e.dataTransfer?.files[0];
    if (f) take(await f.text(), f.name, say);
  });
  return zone;
}

// The screens week is written by the engine when asked for, on the lab in force, so it is a
// file this lab runs.
function screensWeek(say: Say): void {
  const params = { ...collectParams(), ...preset("screens").values, total_experiments: SCREENS_WEEK.experiments };
  const out = JSON.parse(week_file(JSON.stringify(params), labJson(), BigInt(readSeed())));
  if ("error" in out) return say(`The example could not be written: ${out.error}`);
  download(out.text, SCREENS_WEEK.name, "application/json");
}

function example(name: string, about: string, get: () => void): HTMLElement {
  const line = el("span", "example-row");
  const label = el("span", "", `${name} `);
  label.appendChild(el("span", "muted-text", about));
  line.append(label, textButton("Download", get));
  return line;
}

function examples(say: Say): HTMLElement {
  const box = el("div", "examples");
  box.append(el("span", "examples-title", "Or start from an example"),
    example(SCREENS_WEEK.name, `${SCREENS_WEEK.experiments} experiments`, () => screensWeek(say)),
    example("dose-response.json", "1 branching experiment", () => download(DOSE_RESPONSE, "dose-response.json", "application/json")));
  return box;
}

function snippet(): HTMLElement {
  const side = el("div", "import-side");
  side.append(el("span", "examples-title", "One entry per experiment"), el("pre", "code-box", EXP_SNIPPET),
    textButton("Every field, in Help", () => showHelp("exp")));
  return side;
}

function chooser(picker: HTMLInputElement, say: Say): HTMLElement {
  const main = el("div", "import-main");
  main.append(dropZone(picker, say), examples(say));
  const grid = el("div", "import-grid");
  grid.append(main, snippet());
  return grid;
}

function loaded(picker: HTMLInputElement): [HTMLElement, () => void] {
  const box = el("div", "callout callout-narrow");
  const fill = () => {
    const f = experimentFile();
    if (!f) return void box.replaceChildren();
    const acts = el("span", "callout-actions");
    acts.append(button("Choose another file", () => picker.click()), button("Back to a pattern", () => setWorkSource("pattern")));
    const said = [fileSentence(f.described), savedSentence(savedCaveats(f.text))].filter(Boolean).join(" ");
    box.replaceChildren(el("span", "muted-text", `Using ${f.name}`), el("span", "callout-title", said), acts);
  };
  return [box, fill];
}

/** The pane. A loaded file shows as what it holds; otherwise the ways to bring one in. */
export function mountFilePane(): HTMLElement {
  const pane = el("div", "sheet-section work-pane");
  const notice = el("p", "sheet-notice");
  const say: Say = (t) => (notice.textContent = t);
  const picker = filePicker(".json,application/json", (text, name) => take(text, name, say));
  const choose = chooser(picker, say);
  const [card, fill] = loaded(picker);
  pane.append(notice, choose, card, picker);
  const paint = () => {
    const has = experimentFile() !== null;
    choose.hidden = has;
    card.hidden = !has;
    fill();
  };
  onWorkChange(paint);
  paint();
  return pane;
}
