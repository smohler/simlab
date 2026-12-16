// Compare's two questions of size: the labs a week could have, or the counts a lab could be given,
// drawn as curves as they are measured (lib/analysis/sizecurve.ts). A point shows its figures; a lab
// chosen shows what it holds and can be put on screen. Nothing is graded: the person reads and picks.
// A lab with zones can instead be grown one zone at a time, by its copies (`zone_step`).
import type { Base } from "../../lib/analysis/levers.js";
import { jobWith } from "../../lib/analysis/levers.js";
import { copiesOf, endedText, growTable, holds, loadTable, zoneEndedText, zoneTable, type Goal, type Point, type Rung, type Study, type StudyRow, type StudyTable } from "../../lib/analysis/sizing.js";
import { curvesFor } from "../../lib/analysis/sizecurve.js";
import { count } from "../../lib/week/sentences.js";
import { button, el } from "../render/editor/dom.js";
import { setLab } from "../render/editor/store.js";
import { closeSheet } from "../render/shell/sheets.js";
import { showView } from "../render/shell/router.js";
import { runStudy } from "./client.js";
import { growChoice, loadNotes, zonesOf, type LoadNotes } from "./sizebar.js";
import { sizeChart, type Plot } from "./sizechart.js";

export type SizeTopic = "need" | "load";

const DEFAULT_MOST = 100;
/** Types short named beside the charts; the rows behind "All figures" name every one. */
const SHORT_READ = 2;

let most = DEFAULT_MOST;
/** The zone grown by its copies, or null for every kind; kept while the lab still has it. */
let grown: string | null = null;

interface State {
  topic: SizeTopic;
  /** Which figures come first: the engine's word for the week (sizing::Week::goal), as the CLI's. */
  goal: Goal;
  /** The zone grown, or null. */
  zone: string | null;
  rungs: Rung[];
  points: Point[];
  /** The engine's name for the span the arrivals were drawn over ("a week", "in 14.0 days"). */
  window: string;
  picked: number | null;
  /** The point that is the lab on hand at its own counts, or -1. */
  you: number;
}

function take(s: State, r: StudyRow, notes: LoadNotes | null): string {
  s.goal = r.goal;
  if ("rung" in r.row) {
    const { rung, ended } = r.row;
    s.rungs.push(rung);
    if (s.zone) return ended ? zoneEndedText(ended, rung) : `${count(copiesOf(rung))} ${copiesOf(rung) === 1 ? "copy" : "copies"}…`;
    return ended ? endedText(ended, rung.instruments) : `${rung.instruments} instruments…`;
  }
  if (r.row.point.multiple === 1) s.you = s.picked = s.points.length;
  s.points.push(r.row.point);
  s.window = r.row.window;
  notes?.timed(r.row.timed);
  return "";
}

function tableOf(s: State, short = Infinity): StudyTable {
  if (s.topic === "load") return loadTable(s.points, s.goal, s.window, short);
  return s.zone ? zoneTable(s.rungs, s.goal) : growTable(s.rungs, s.goal);
}

function plotOf(s: State): Plot {
  const figures = s.rungs.map((r) => r.figures);
  if (s.topic === "load") return { figures: s.points.map((p) => p.figures), xs: s.points.map((p) => p.figures.experiments), axis: s.window ? `Experiments ${s.window}` : "Experiments", you: s.you };
  if (s.zone) return { figures, xs: s.rungs.map(copiesOf), axis: `Copies of ${s.zone}`, you: -1 };
  return { figures, xs: s.rungs.map((r) => r.instruments), axis: "Instruments", you: -1 };
}

/** The point looked at, in words: every figure of it, whichever chart the pointer is on. */
function paintRead(box: HTMLElement, s: State, i: number | null): void {
  const t = tableOf(s, SHORT_READ);
  const cells = i === null ? undefined : t.rows[i];
  box.replaceChildren(...t.head.map((name, c) => {
    const fig = el("div", "size-fig");
    fig.append(el("dt", "pair-label", name), el("dd", "size-value", cells?.[c] || "–"));
    return fig;
  }));
}

function paintRows(body: HTMLElement, s: State): void {
  const t = tableOf(s);
  const table = el("table", "size-table");
  const head = el("tr", "");
  head.append(...t.head.map((h) => el("th", "", h)));
  table.createTHead().append(head);
  table.createTBody().append(...t.rows.map((cells) => {
    const tr = el("tr", "");
    tr.append(...cells.map((c) => el("td", "", c)));
    return tr;
  }));
  body.replaceChildren(table);
}

function paintPicked(box: HTMLElement, s: State): void {
  const r = s.picked === null ? null : s.rungs[s.picked];
  box.hidden = !r;
  if (!r) return;
  const use = button("Use this lab", () => {
    setLab(r.lab);
    closeSheet();
    showView("lab");
  }, true);
  box.replaceChildren(el("p", "cmp-next-text", holds(r).join(" · ")), use);
}

/** The point chosen from the keyboard. */
function paintSlider(field: HTMLInputElement, s: State, p: Plot): void {
  field.max = String(Math.max(0, p.xs.length - 1));
  field.disabled = p.xs.length === 0;
  field.value = String(s.picked ?? 0);
  field.setAttribute("aria-valuetext", s.picked === null ? "none" : `${count(p.xs[s.picked])} ${p.axis.toLowerCase()}`);
  field.setAttribute("aria-label", p.axis);
}

function limitField(again: () => void): HTMLElement {
  const box = el("label", "size-limit");
  const field = el("input", "num");
  field.type = "number";
  field.min = "1";
  field.value = String(most);
  field.addEventListener("change", () => {
    most = Math.max(1, Math.round(Number(field.value)) || DEFAULT_MOST);
    again();
  });
  box.append("At most", field, "instruments");
  return box;
}

interface Parts {
  charts: HTMLElement;
  slider: HTMLInputElement;
  read: HTMLElement;
  picked: HTMLElement;
  rows: HTMLElement;
}

function parts(s: State): Parts {
  const slider = el("input", "size-slider");
  slider.type = "range";
  slider.min = "0";
  return { charts: el("div", "size-charts"), slider, read: el("dl", "size-read"), picked: el("div", s.topic === "need" ? "cmp-next size-picked" : "cmp-next"), rows: el("div", "size-rows") };
}

function painter(s: State, ui: Parts): () => void {
  const paint = (): void => {
    const p = plotOf(s);
    const look = (i: number | null): void => {
      charts.forEach((c) => c.cursor(i));
      paintRead(ui.read, s, i);
    };
    const pick = (i: number): void => void ((s.picked = i), paint());
    const charts = curvesFor(s.goal).map((c) => sizeChart(c, p, { over: (i) => look(i ?? s.picked), pick }));
    ui.charts.replaceChildren(...charts.map((c) => c.el));
    paintSlider(ui.slider, s, p);
    look(s.picked);
    paintPicked(ui.picked, s);
    paintRows(ui.rows, s);
  };
  ui.slider.addEventListener("input", () => ((s.picked = Number(ui.slider.value)), paint()));
  return paint;
}

function everyRow(rows: HTMLElement): HTMLElement {
  const box = el("details", "size-all");
  box.append(el("summary", "link", "All figures"), rows);
  return box;
}

/** What is measured: every kind grown, one zone grown by its copies, or the counts raised. */
function studyOf(s: State, b: Base): Study {
  const job = jobWith(b);
  if (s.topic === "load") return { kind: "load", job };
  return s.zone ? { kind: "zone", job, zone: s.zone, most } : { kind: "grow", job, most };
}

/** The controls above the charts, and the load's notes when it is the load. */
function bar(s: State, b: Base, again: () => void): [HTMLElement, LoadNotes | null] {
  const row = el("div", "cmp-bar");
  if (s.topic === "load") {
    const notes = loadNotes();
    row.append(...notes.els);
    return [row, notes];
  }
  const choose = (zone: string | null): void => void ((grown = zone), again());
  row.append(...growChoice(zonesOf(b.lab), s.zone, choose), limitField(again));
  return [row, null];
}

/** Measure `topic` for `b` into `host`; `say` hears where it stands, and a refusal. */
export function showSize(topic: SizeTopic, b: Base, host: HTMLElement, say: (line: string) => void, again: () => void): void {
  if (grown && !zonesOf(b.lab).includes(grown)) grown = null;
  const s: State = { topic, goal: "time_to_result", zone: topic === "need" ? grown : null, rungs: [], points: [], window: "", picked: null, you: -1 };
  const ui = parts(s);
  const paint = painter(s, ui);
  const [controls, notes] = bar(s, b, again);
  host.replaceChildren(controls, ui.charts, ui.slider, ui.read, ui.picked, everyRow(ui.rows));
  paint();
  say("Measuring…");
  runStudy(studyOf(s, b), {
    row: (r) => (say(take(s, r, notes)), paint()),
    end: (why) => why && say(`${why[0].toUpperCase()}${why.slice(1)}.`),
  });
}
