// The Lab sheet's "Exact": the lab bench by bench, every instrument with its
// name, class and time, and the inspector opened under whichever one is selected. On the
// random layout it shows that layout as a lab (`currentLab`); the first edit declares it.
//
// The table is REBUILT only when its shape changes (lib/labsheet/exact.ts `tableShape`): a
// name is committed on `change` and only rewritten in place, so typing one never rebuilds the
// input under the cursor, and tabbing to the next keeps its focus.
import {
  addBench, addInstrument, className, classKey, renameBench, update, type ClassKey, type Instrument, type Lab, type Ref,
} from "../../../lib/labmodel.js";
import { meanMinutes, fromDist } from "../../../lib/labtiming.js";
import { instrumentCount, tableShape, timeFace } from "../../../lib/labsheet/exact.js";
import { onStoreChange } from "../../../lib/settings/store.js";
import { classDefault } from "./effective.js";
import { mountInspector } from "./inspector.js";
import { currentLab, edit, labDraft, onViewChange, select, selection, setLab } from "./store.js";
import { classIcon } from "../widgets/classicon.js";
import { button, el, textButton } from "./dom.js";
import { zoneField, zoneRows } from "./zones.js";
import { measureRow } from "./measure.js";

const classMean = (key: ClassKey): number => meanMinutes(fromDist(classDefault(key)));
const same = (a: Ref | null, b: Ref): boolean => !!a && a.bench === b.bench && a.index === b.index;

function nameInput(value: string, label: string, commit: (v: string) => void, cls = "cell"): HTMLInputElement {
  const input = el("input", cls);
  input.value = value;
  input.setAttribute("aria-label", label);
  input.addEventListener("change", () => commit(input.value));
  return input;
}

function row(ref: Ref, inst: Instrument): HTMLElement {
  const r = el("div", "exact-row");
  const name = el("span", "exact-name");
  const input = nameInput(inst.name, `${className(inst)} instrument name`, (v) => renameInstrument(ref, v));
  input.dataset.ref = `${ref.bench}:${ref.index}`;
  name.title = className(inst);
  name.append(classIcon(classKey(inst) ?? "tr"), input);
  const face = timeFace(inst, classMean);
  const time = el("button", face.own ? "cell exact-time own" : "cell exact-time", face.text);
  time.type = "button";
  time.title = "Edit this instrument";
  time.addEventListener("click", () => select(same(selection(), ref) ? null : ref));
  r.classList.toggle("on", same(selection(), ref));
  r.append(name, el("span", "exact-type", inst.type ?? ""), time);
  return r;
}

// A name never makes a lab unwalkable, and committing one must not select its row: that would
// rebuild the table (and drop the focus a Tab is moving) for a change the table does not show.
function renameInstrument(ref: Ref, v: string): void {
  const lab = currentLab();
  const next = lab && update(lab, ref, { name: v });
  if (next && "lab" in next) setLab(next.lab, selection());
}

function renameTo(b: number, v: string): void {
  const lab = currentLab();
  if (lab) setLab(renameBench(lab, b, v), selection());
}

function bench(lab: Lab, b: number, card: HTMLElement): HTMLElement {
  const sec = el("section", "exact-bench");
  sec.setAttribute("aria-label", lab.bench[b].name);
  const head = el("div", "exact-bench-head");
  const name = nameInput(lab.bench[b].name, "Bench name", (v) => renameTo(b, v), "cell bench-cell");
  name.dataset.bench = String(b);
  head.append(name, el("span", "muted-text", instrumentCount(lab.bench[b].instruments.length)), zoneField(lab, b), el("span", "fill"),
    button("Add instrument", () => edit((l) => addInstrument(l, b))));
  sec.appendChild(head);
  lab.bench[b].instruments.forEach((inst, index) => {
    sec.appendChild(row({ bench: b, index }, inst));
    if (same(selection(), { bench: b, index })) sec.appendChild(card);
  });
  return sec;
}

function status(line: HTMLElement, lab: Lab | null): void {
  if (!lab) return void (line.textContent = "Random layout. Your first edit makes it yours.");
  const name = nameInput(lab.lab.name ?? "", "Lab name", (v) => {
    const l = labDraft();
    if (l) setLab({ ...l, lab: { ...l.lab, name: v } }, selection());
  }, "cell lab-name-cell");
  name.placeholder = "Name this lab";
  line.replaceChildren(name, el("span", "muted-text", "Your own lab."), textButton("Discard edits", () => setLab(null)));
}

// Names rewritten in place, never the one being typed in.
function rename(pane: HTMLElement, lab: Lab): void {
  pane.querySelectorAll<HTMLInputElement>("input[data-ref]").forEach((i) => {
    const [b, n] = i.dataset.ref!.split(":").map(Number);
    if (i !== document.activeElement) i.value = lab.bench[b]?.instruments[n]?.name ?? i.value;
  });
  const own = pane.querySelector<HTMLInputElement>(".lab-name-cell");
  if (own && own !== document.activeElement) own.value = labDraft()?.lab.name ?? "";
  pane.querySelectorAll<HTMLInputElement>("input[data-bench]").forEach((i) => {
    if (i !== document.activeElement) i.value = lab.bench[Number(i.dataset.bench)]?.name ?? i.value;
  });
}

/** The pane, and its repaint for a new graph on screen (a re-run of the random layout). The
 * status line is rebuilt only when the lab turns declared or back, the table only when its
 * shape changes; anything else is rewritten in place. */
export function mountExact(): [HTMLElement, () => void] {
  const pane = el("div", "sheet-section");
  const line = el("div", "exact-status");
  const table = el("div", "sheet-section");
  pane.append(line, table);
  const card = mountInspector();
  let shown = "";
  let declared: boolean | null = null;
  const paint = () => {
    if (declared !== !!labDraft()) status(line, labDraft());
    declared = !!labDraft();
    const lab = currentLab();
    const shape = lab ? tableShape(lab, selection(), classMean) : "";
    if (lab && shape === shown) return rename(pane, lab);
    shown = shape;
    const benches = lab ? lab.bench.map((_, b) => bench(lab, b, card)) : [el("p", "sheet-note", "Nothing has run yet.")];
    const more = el("span", "");
    more.appendChild(button("Add a bench", () => edit(addBench)));
    table.replaceChildren(...(lab ? [...measureRow(lab), ...zoneRows(lab)] : []), ...benches, more);
    if (card.isConnected) card.scrollIntoView({ block: "nearest" });
  };
  onViewChange(paint);
  // A class default is shown on every instrument without a time of its own.
  onStoreChange((keys) => keys.some((k) => k.endsWith("_time")) && paint());
  paint();
  return [pane, paint];
}
