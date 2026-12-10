// params.json in and out of All settings: the same file `simlab -p` reads (lib/settings/params.ts).
// An import is checked whole first (lib/settings/paramsfile.ts): one bad value and nothing
// changes, and the line under the heading says which value and why. A key this version does
// not know is ignored, as the command line ignores it, and named.
import { importMessage, loadParamsFile, paramsFile, type Said } from "../../../lib/settings/params.js";
import { download, filePicker } from "../widgets/download.js";

function button(text: string, act: () => void): HTMLButtonElement {
  const b = document.createElement("button");
  b.type = "button";
  b.className = "btn";
  b.textContent = text;
  b.addEventListener("click", act);
  return b;
}

/** The Import and Export buttons, and the hidden file input Import clicks. */
export function fileButtons(say: (t: Said) => void): HTMLElement[] {
  const file = filePicker(".json,application/json", (text) => say(importMessage(loadParamsFile(text))));
  return [
    button("Import params.json", () => file.click()),
    button("Export params.json", () => download(paramsFile(), "params.json", "application/json")),
    file,
  ];
}
