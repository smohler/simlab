// The Start view's check for "Something different every time": the engine's random week, shown as
// three of its own experiments (WASM `sample_dags`, drawn as plate lanes) and the shapes they are
// drawn from, each edited with the control All settings has for it, so a distribution shows its
// histogram. Plates and steps a run are a range, drawn evenly across it unless a shape is given,
// which is then clamped to it; a step's kind is drawn by weight; its minutes from its class's
// time; a plate is thrown away by chance. How often a round splits is the engine's own constant.
import { sample_dags } from "../../../wasm.js";
import { debounce } from "../../../lib/debounce.js";
import { setting } from "../../../lib/settings/registry.js";
import { onStoreChange } from "../../../lib/settings/store.js";
import type { DagJson } from "../../../lib/work/daglayout.js";
import { fromDag, type LaneMetrics } from "../../../lib/work/lanes.js";
import type { ClassId } from "../../../lib/labsheet/classes.js";
import { el } from "../editor/dom.js";
import { controlFor } from "../settings/controls.js";
import { collectParams, readSeed } from "../state.js";
import { classIcon } from "../widgets/classicon.js";
import { lanesSvg } from "../widgets/lanes.js";
import { labJson } from "../work/filepane.js";
import type { Sync } from "../widgets/unitslider.js";
import { weekAndNext } from "./startcheck.js";

/** Between the Start list's small drawings and the check's named ones: icons, no names. */
const MID: LaneMetrics = { col: 40, row: 24, pad: 14, lead: 32, tail: 26, labels: false };
const SHOWN = 3;

/** Each row: what it is, and the settings that shape it ("" between two is "to"). */
const ROWS: [string, (string | ClassId)[]][] = [
  ["Plates a run", ["samples_min", "", "samples_max", "samples_distribution"]],
  ["Steps a run", ["steps_min", "", "steps_max", "steps_distribution"]],
  ["Instruments a step needs", ["class_mix"]],
  ["Minutes a step", ["ms", "multi_short_time", "ml", "multi_long_time", "sl", "single_long_time", "ss", "single_short_time"]],
  ["Plates thrown away", ["trash_probability"]],
  ["Runs a week", ["total_experiments"]],
];

/** The controls on screen, kept in step with the store by one listener for the life of the page. */
const syncs = new Map<string, Sync>();
let redraw: () => void = () => {};
let listening = false;

function listen(): void {
  if (listening) return;
  listening = true;
  const later = debounce(() => redraw(), 150);
  onStoreChange((keys, origin) => {
    keys.forEach((k) => syncs.get(k)?.(origin));
    later();
  });
}

function part(key: string): Node {
  if (key === "") return document.createTextNode("to");
  if (key.length === 2) return classIcon(key as ClassId);
  const c = controlFor(setting(key)!);
  syncs.set(key, c.sync);
  c.sync();
  if (key === "class_mix") mixIcons(c.el);
  return c.el;
}

/** The step mix's four weights, each after its class's icon, in the engine's order (class_mix). */
const MIX: ClassId[] = ["sl", "ms", "ml", "ss"];
function mixIcons(box: HTMLElement): void {
  box.classList.add("random-mix");
  [...box.querySelectorAll("input")].forEach((input, i) => input.before(classIcon(MIX[i])));
}

function rows(): HTMLElement {
  const box = el("div", "random-rows");
  for (const [label, keys] of ROWS) {
    const row = el("div", "random-row");
    const ctl = el("div", "random-ctl");
    ctl.append(...keys.map(part));
    row.append(el("span", "random-label", label), ctl);
    box.append(row);
  }
  return box;
}

function drawn(d: DagJson): HTMLElement {
  const box = el("div", "random-draw");
  box.append(lanesSvg(fromDag(d), MID));
  return box;
}

/** The engine's own experiments, `SHOWN` at a time: the first, then the next on "Draw three more". */
function samples(host: HTMLElement, say: HTMLElement, page: number): void {
  const out = JSON.parse(sample_dags(JSON.stringify(collectParams()), labJson(), BigInt(readSeed()), SHOWN * (page + 1)));
  say.textContent = "error" in out ? out.error : "";
  const dags: DagJson[] = "error" in out ? [] : out.dags.slice(SHOWN * page);
  host.replaceChildren(...dags.map(drawn));
}

/** The check, and what "Close enough" does. */
export function randomView(done: () => void): HTMLElement {
  listen();
  syncs.clear();
  const box = el("div", "check");
  const [host, say] = [el("div", "random-draws"), el("p", "sheet-notice")];
  let page = 0;
  const more = el("button", "link", "Draw three more");
  more.type = "button";
  more.addEventListener("click", () => samples(host, say, ++page));
  redraw = () => box.isConnected && samples(host, say, page);
  samples(host, say, page);
  box.append(host, say, more, rows(), ...weekAndNext(done));
  return box;
}
