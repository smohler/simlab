// The class icons' key (lib/icons.ts), behind a button under the stage: it is read once, so it
// takes no room at rest.
import { CLASS_ROWS, type ClassRow } from "../../lib/labsheet/classes.js";
import { classIcon } from "./widgets/classicon.js";
import { popover } from "./widgets/popover.js";

export function buildLegend(): HTMLElement {
  const b = document.createElement("button");
  b.className = "link";
  b.textContent = "Legend";
  const p = popover(b, { up: true });
  p.set(CLASS_ROWS.map(legendRow));
  return p.root;
}

function legendRow({ id, name, example }: ClassRow): HTMLElement {
  const row = document.createElement("div");
  row.className = "legend-row";
  const text = document.createElement("span");
  text.textContent = example;
  const cls = document.createElement("span");
  cls.className = "muted-text";
  cls.textContent = name;
  row.append(classIcon(id), text, cls);
  return row;
}
