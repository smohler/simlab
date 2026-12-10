// "Import a lab": a sheet of its own, slim on purpose — drop a TOML file or choose one,
// or download one of the repo's two examples (labs/small.toml, labs/large.toml, bundled into
// the page so they are there however it is served). A chosen file is parsed by the crate
// (io.ts) and PREVIEWED; nothing changes until "Replace my lab".
import smallToml from "../../../../labs/small.toml" with { type: "text" };
import largeToml from "../../../../labs/large.toml" with { type: "text" };
import type { Lab } from "../../../lib/labmodel.js";
import { LAB_SNIPPET, benchCount, benchesText, labPreview } from "../../../lib/labsheet/importlab.js";
import { download, filePicker } from "../widgets/download.js";
import { showHelp } from "../shell/help.js";
import { closeSheet, registerSheet } from "../shell/sheets.js";
import { adoptTransit, parseToml } from "./io.js";
import { setLab } from "./store.js";
import { button, el, textButton } from "./dom.js";

const EXAMPLES: [string, string][] = [["small.toml", smallToml], ["large.toml", largeToml]];

let pending: { file: string; lab: Lab } | null = null;
let paint: () => void = () => {};

function take(text: string, file: string, say: (t: string) => void): void {
  const lab = parseToml(text);
  if (typeof lab === "string") return say(`${file} could not be read: ${lab}`);
  say("");
  pending = { file, lab };
  paint();
}

function dropZone(picker: HTMLInputElement, say: (t: string) => void): HTMLElement {
  const zone = el("div", "drop");
  const line = el("span", "drop-line", "Drop a ");
  line.append(el("span", "mono", ".toml"), " lab file here");
  zone.append(line, button("Choose a file", () => picker.click()), picker);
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

function examples(): HTMLElement {
  const box = el("div", "examples");
  box.appendChild(el("span", "examples-title", "Or start from an example"));
  for (const [file, text] of EXAMPLES) {
    const line = el("span", "example-row");
    const name = el("span", "", `${file} `);
    name.appendChild(el("span", "muted-text", benchesText(benchCount(text))));
    line.append(name, textButton("Download", () => download(text, file, "application/toml")));
    box.appendChild(line);
  }
  return box;
}

function snippet(): HTMLElement {
  const side = el("div", "import-side");
  const code = el("pre", "code-box", LAB_SNIPPET);
  side.append(el("span", "examples-title", "One block per bench"), code,
    textButton("Every field, in Help", () => showHelp("lab")));
  return side;
}

function chooser(): HTMLElement {
  const error = el("p", "sheet-notice sheet-notice-code");
  const say = (t: string) => (error.textContent = t);
  const picker = filePicker(".toml", (text, name) => take(text, name, say));
  const main = el("div", "import-main");
  main.append(dropZone(picker, say), error, examples());
  const grid = el("div", "import-grid");
  grid.append(main, snippet());
  return grid;
}

function ready(onReplace: () => void): [HTMLElement, () => void] {
  const box = el("div", "callout callout-narrow");
  const fill = () => {
    if (!pending) return;
    const p = labPreview(pending.lab);
    const acts = el("span", "callout-actions");
    acts.append(button("Replace my lab", onReplace, true), button("Choose another file", () => ((pending = null), paint())));
    box.replaceChildren(el("span", "muted-text", `${pending.file} is ready`), el("span", "callout-title", p.title),
      el("span", "callout-text", p.text), acts);
  };
  return [box, fill];
}

/** `replaced` runs once a file's lab is in force (the Lab sheet turns to Exact). */
export function registerImportSheet(replaced: () => void): void {
  const pane = el("div", "sheet-section");
  const choose = chooser();
  const [preview, fill] = ready(() => {
    if (!pending) return;
    setLab(adoptTransit(pending.lab));
    pending = null;
    replaced();
    closeSheet();
  });
  pane.append(choose, preview);
  paint = () => {
    choose.hidden = pending !== null;
    preview.hidden = pending === null;
    fill();
  };
  paint();
  registerSheet({ id: "importlab", title: "Import a lab", pane, doneLabel: "Cancel", onHide: () => ((pending = null), paint()) });
}
