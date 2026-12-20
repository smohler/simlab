// The Work sheet's "From a pattern": how many experiments and when (with the run's
// own arrivals per hour), what one experiment looks like (two starting points, the plate and
// round ranges, the graph shape fixed in this version, and the engine's own graphs), and what
// each experiment carries. Every control is bound to the params store.
import { setting } from "../../../lib/settings/registry.js";
import { getValue, onStoreChange, setValues } from "../../../lib/settings/store.js";
import { PRESETS, activePreset, graphShape } from "../../../lib/work/presets.js";
import { controlFor } from "../settings/controls.js";
import { el } from "../editor/dom.js";
import { type Sync, unitSlider } from "../widgets/unitslider.js";
import { mountCarries } from "./carriesview.js";
import { mountGraphs } from "./graphs.js";
import { mountHistogram } from "./histogram.js";

function section(title: string, first = false): HTMLElement {
  const s = el("section", first ? "work-section" : "work-section rule-top");
  s.appendChild(el("h3", "work-h", title));
  return s;
}

function bound(key: string, syncs: Map<string, Sync>): HTMLElement {
  const c = controlFor(setting(key)!);
  syncs.set(key, c.sync);
  return c.el;
}

/** When experiments arrive: the same curve for a pattern's and a list's. */
function when(syncs: Map<string, Sync>): HTMLElement[] {
  const [rhythm, r] = unitSlider("cyclicality", "Arrival hours", ["Round the clock", "Daytime"]);
  const [bursts, b] = unitSlider("burstiness", "Arrivals", ["Evenly spaced", "In bursts"]);
  syncs.set("cyclicality", r).set("burstiness", b);
  return [rhythm, bursts];
}

/** The list pane's arrivals: no count, because each experiment has its own. */
export function mountWhen(): HTMLElement {
  const syncs = new Map<string, Sync>();
  const s = section("Arrivals");
  const row = el("div", "sheet-fields");
  row.append(...when(syncs));
  s.append(row, mountHistogram());
  onStoreChange((keys, origin) => keys.forEach((k) => syncs.get(k)?.(origin)));
  syncs.forEach((sync) => sync());
  return s;
}

function howMany(syncs: Map<string, Sync>): HTMLElement {
  const s = section("Arrivals", true);
  const row = el("div", "sheet-fields");
  const n = el("label", "sheet-field", "Experiments per week");
  n.appendChild(bound("total_experiments", syncs));
  row.append(n, ...when(syncs));
  s.append(row, mountHistogram());
  return s;
}

function presets(): [HTMLElement, () => void] {
  const g = el("div", "preset-row");
  g.setAttribute("role", "group");
  g.setAttribute("aria-label", "Starting points");
  const buttons = PRESETS.map((p) => {
    const b = el("button", "seg", p.label);
    b.type = "button";
    b.addEventListener("click", () => setValues(p.values));
    return b;
  });
  g.append(...buttons);
  const paint = () => {
    const on = activePreset(getValue);
    buttons.forEach((b, i) => b.classList.toggle("active", PRESETS[i].id === on));
  };
  return [g, paint];
}

function ranges(syncs: Map<string, Sync>): HTMLElement {
  const row = el("div", "sheet-fields");
  for (const [label, lo, hi] of [["Plates per experiment", "samples_min", "samples_max"], ["Processing rounds", "steps_min", "steps_max"]]) {
    const pair = el("span", "range-pair");
    pair.append(bound(lo, syncs), " to ", bound(hi, syncs));
    const f = el("span", "sheet-field", label);
    f.appendChild(pair);
    row.appendChild(f);
  }
  const mix = el("span", "sheet-field", "Single/Long, Multi/Short, Multi/Long, Single/Short mix");
  mix.appendChild(bound("class_mix", syncs));
  row.appendChild(mix);
  return row;
}

function shapeLine(): HTMLElement {
  const line = el("p", "shape-line");
  line.appendChild(el("span", "", "Graph shape (fixed):"));
  for (const [what, value] of graphShape()) {
    const part = el("span", "", `${what} `);
    part.appendChild(el("span", "mono-figure", value));
    line.appendChild(part);
  }
  return line;
}

function onePiece(syncs: Map<string, Sync>, paints: (() => void)[]): [HTMLElement, () => void] {
  const s = section("One experiment");
  const [chooser, paintPresets] = presets();
  const [graphs, refresh] = mountGraphs();
  paints.push(paintPresets);
  s.append(chooser, ranges(syncs), shapeLine(), graphs,
    el("p", "work-note", "Each icon is a step, with its plates."));
  return [s, refresh];
}

/** The pane, and the refresh the sheet calls when it opens (the graphs draw only on screen). */
export function mountPattern(): [HTMLElement, () => void] {
  const pane = el("div", "sheet-section work-pane");
  const syncs = new Map<string, Sync>();
  const paints: (() => void)[] = [];
  const [piece, refresh] = onePiece(syncs, paints);
  const carried = section("Each experiment carries");
  carried.appendChild(mountCarries());
  pane.append(howMany(syncs), piece, carried);
  onStoreChange((keys, origin) => {
    keys.forEach((k) => syncs.get(k)?.(origin));
    paints.forEach((p) => p());
  });
  syncs.forEach((sync) => sync());
  paints.forEach((p) => p());
  return [pane, refresh];
}
