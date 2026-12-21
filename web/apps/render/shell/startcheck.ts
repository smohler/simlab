// The Start view's check: the work a choice set up, shown back before any question, so a person can
// see whether it is theirs. Each experiment in force as plate lanes with its count; when the work
// arrives and when the lab is staffed (the engine's `burstiness`, `open_hour`/`close_hour`), with
// the run's own arrivals under them; then "Close enough". Anything more is the Work sheet's. The
// work runs, and so is checked, on the lab it will run on: the lab for the work (startlab.ts) when
// there is none of one's own, following the work as experiments are added or switched on.
import { BIG } from "../../../lib/work/lanes.js";
import type { ListExperiment } from "../../../lib/work/explist.js";
import { num, setValue, setValues } from "../../../lib/settings/store.js";
import { button, el } from "../editor/dom.js";
import { lanesSvg } from "../widgets/lanes.js";
import { mountHistogram } from "../work/histogram.js";
import { addExperiment, canSwitchOff, listedNow, setCount, setOn } from "../work/listpane.js";
import { BLANK, addable } from "../../../lib/workflows/index.js";
import { numField } from "../work/stages.js";
import { openSheet } from "./sheets.js";
import { startLab } from "./startlab.js";

/** How work arrives, as the engine's burstiness: 0 even, 0.5 at random, 1 in clumps. */
const ARRIVING: [string, number][] = [["steadily", 0], ["at random", 0.5], ["in bursts", 1]];
/** When someone is there to load an instrument, as opening and closing hours. */
const STAFFED: [string, number, number][] = [["round the clock", 0, 24], ["08:00 to 18:00", 8, 18], ["06:00 to 22:00", 6, 22]];

const clock = (h: number): string => `${String(Math.floor(h)).padStart(2, "0")}:${String(Math.round((h % 1) * 60)).padStart(2, "0")}`;

/** A choice of a few, which also shows a value set elsewhere (All settings) as it is. */
function pick(label: string, options: [string, string][], now: string, write: (v: string) => void): HTMLLabelElement {
  const box = el("label", "check-field");
  const s = el("select", "pick");
  s.setAttribute("aria-label", label);
  for (const [text, v] of options) s.append(Object.assign(el("option", "", text), { value: v }));
  s.value = now;
  s.addEventListener("change", () => write(s.value));
  box.append(label, s);
  return box;
}

function arriving(): HTMLLabelElement {
  const now = num("burstiness"), opts = ARRIVING.map(([t, v]): [string, string] => [t, String(v)]);
  if (!ARRIVING.some(([, v]) => v === now)) opts.push([`burstiness ${now}`, String(now)]);
  return pick("Arriving", opts, String(now), (v) => setValue("burstiness", Number(v)));
}

function staffed(): HTMLLabelElement {
  const [open, close] = [num("open_hour"), num("close_hour")], key = `${open}-${close}`;
  const opts = STAFFED.map(([t, o, c]): [string, string] => [t, `${o}-${c}`]);
  if (!opts.some(([, k]) => k === key)) opts.push([`${clock(open)} to ${clock(close)}`, key]);
  return pick("Staffed", opts, key, (k) => {
    const [o, c] = k.split("-").map(Number);
    setValues({ open_hour: o, close_hour: c });
  });
}

/** "200 plates a week", or, for a run of several plates, "100 runs a week × 2 plates = 200". */
function count(e: ListExperiment, i: number): HTMLLabelElement {
  const box = el("label", "check-field check-count");
  const total = el("span", "muted-text");
  const say = (n: number) => (total.textContent = e.plates > 1 ? `× ${e.plates} plates = ${(n * e.plates).toLocaleString("en-US")}` : "");
  const field = numField(e.count, e.plates > 1 ? "Runs a week" : "Plates a week", 1, true, (n) => (say(n), setCount(i, n)));
  say(e.count);
  box.append(field, e.plates > 1 ? "runs a week" : "plates a week", total);
  return box;
}

/** With several: whether it runs, its name, and the Work sheet to edit it. */
function head(e: ListExperiment, i: number): HTMLElement {
  const row = el("div", "check-head");
  const tick = el("input", "");
  tick.type = "checkbox";
  [tick.checked, tick.disabled] = [!e.off, !canSwitchOff(i)];
  tick.setAttribute("aria-label", `${e.name} runs`);
  tick.addEventListener("change", () => (setOn(i, tick.checked), startLab()));
  const edit = el("button", "link", "Edit");
  edit.type = "button";
  edit.addEventListener("click", () => openSheet("work"));
  row.append(tick, el("h2", "check-name", e.name), edit);
  return row;
}

function experiment(e: ListExperiment, i: number, named: boolean): HTMLElement {
  const box = el("section", e.off ? "check-exp check-exp-off" : "check-exp");
  box.setAttribute("aria-label", e.name);
  if (named) box.append(head(e, i));
  const drawing = el("div", "check-lanes");
  drawing.append(lanesSvg(e, BIG));
  box.append(drawing, count(e, i));
  return box;
}

/** One experiment that can be added: its name, drawn small beside it. */
function row(e: ListExperiment, act: () => void): HTMLButtonElement {
  const b = el("button", "q");
  b.type = "button";
  const pic = el("span", "q-preview");
  pic.append(lanesSvg(e));
  b.append(el("span", "q-title", e.name), pic);
  b.addEventListener("click", act);
  return b;
}

/** Add one to the work; the lab for the work, while no one has changed it, follows (startlab.ts). */
function adds(e: ListExperiment): void {
  addExperiment(e);
  startLab();
}

/** "+ Add an experiment", which opens what can be added: one written from nothing (on the Work
 * sheet), or any the Start view knows, each drawn small. */
function adding(): HTMLElement {
  const box = el("div", "check-add");
  const open = el("button", "link", "+ Add an experiment");
  open.type = "button";
  const rows = el("div", "q-list");
  rows.hidden = true;
  rows.append(row(BLANK, () => (adds(BLANK), openSheet("work"))), ...addable(listedNow()).map((e) => row(e, () => adds(e))));
  open.addEventListener("click", () => (rows.hidden = !rows.hidden));
  box.append(open, rows);
  return box;
}

/** The run's arrivals, mounted once: it follows every run from then on. */
let arrivals: HTMLElement | null = null;

/** The check, and what "Close enough" does. */
export function checkView(done: () => void): HTMLElement {
  const box = el("div", "check");
  const list = listedNow();
  const edit = el("button", "link", "Edit steps");
  edit.type = "button";
  edit.addEventListener("click", () => openSheet("work"));
  box.append(...list.map((e, i) => experiment(e, i, list.length > 1)), edit, adding(), ...weekAndNext(done));
  return box;
}

/** When the work arrives and when the lab is staffed, the run's arrivals, and "Close enough":
 * the end of every check, a list's or a shape's. */
export function weekAndNext(done: () => void): HTMLElement[] {
  const week = el("div", "check-week");
  week.append(arriving(), staffed());
  arrivals ??= mountHistogram();
  const next = el("div", "check-next");
  next.append(button("Close enough", done, true));
  return [week, arrivals, next];
}
