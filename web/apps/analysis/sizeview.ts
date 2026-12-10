// Compare's two questions of size: the labs a week could have, or the counts a lab could be given,
// drawn as curves as they are measured (lib/analysis/sizecurve.ts). A point shows its figures; a lab
// chosen shows what it holds and can be put on screen. Nothing is graded: the person reads and picks.
import type { Base } from "../../lib/analysis/levers.js";
import { jobWith } from "../../lib/analysis/levers.js";
import { endedText, growTable, holds, loadTable, type Figures, type Goal, type Rung, type StudyRow, type StudyTable } from "../../lib/analysis/sizing.js";
import { curvesFor } from "../../lib/analysis/sizecurve.js";
import { count } from "../../lib/week/sentences.js";
import { button, el } from "../render/editor/dom.js";
import { setLab } from "../render/editor/store.js";
import { closeSheet } from "../render/shell/sheets.js";
import { showView } from "../render/shell/router.js";
import { runStudy } from "./client.js";
import { sizeChart, type Plot } from "./sizechart.js";

export type SizeTopic = "need" | "load";

const DEFAULT_MOST = 100;

let most = DEFAULT_MOST;

interface State {
  topic: SizeTopic;
  /** Which figures come first: the engine's word for the week (sizing::Week::goal), as the CLI's. */
  goal: Goal;
  rungs: Rung[];
  figures: Figures[];
  picked: number | null;
  /** The point that is the lab on hand at its own counts, or -1. */
  you: number;
}

function take(s: State, r: StudyRow): string {
  s.goal = r.goal;
  if ("rung" in r.row) {
    s.rungs.push(r.row.rung);
    return r.row.ended ? endedText(r.row.ended, r.row.rung.instruments) : `${r.row.rung.instruments} instruments…`;
  }
  if (r.row.point.multiple === 1) s.you = s.picked = s.figures.length;
  s.figures.push(r.row.point.figures);
  return "";
}

const tableOf = (s: State): StudyTable => (s.topic === "need" ? growTable(s.rungs, s.goal) : loadTable(s.figures, s.goal));

function plotOf(s: State): Plot {
  if (s.topic === "need") return { figures: s.rungs.map((r) => r.figures), xs: s.rungs.map((r) => r.instruments), axis: "Instruments", you: -1 };
  return { figures: s.figures, xs: s.figures.map((f) => f.experiments), axis: "Experiments a week", you: s.you };
}

/** The point looked at, in words: every figure of it, whichever chart the pointer is on. */
function paintRead(box: HTMLElement, s: State, i: number | null): void {
  const t = tableOf(s);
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

/** Measure `topic` for `b` into `host`; `say` hears where it stands, and a refusal. */
export function showSize(topic: SizeTopic, b: Base, host: HTMLElement, say: (line: string) => void, again: () => void): void {
  const s: State = { topic, goal: "time_to_result", rungs: [], figures: [], picked: null, you: -1 };
  const ui = parts(s);
  const paint = painter(s, ui);
  const bar = topic === "need" ? [limitField(again)] : [];
  host.replaceChildren(...bar, ui.charts, ui.slider, ui.read, ui.picked, everyRow(ui.rows));
  paint();
  const job = jobWith(b);
  say("Measuring…");
  runStudy(topic === "need" ? { kind: "grow", job, most } : { kind: "load", job }, {
    row: (r) => (say(take(s, r)), paint()),
    end: (why) => why && say(`${why[0].toUpperCase()}${why.slice(1)}.`),
  });
}
