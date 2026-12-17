// The Start view's answer to "Your lab, this week": three tiles of the run on screen. How long
// results took (every finished experiment's time from submission to result, as bars); the time to
// result at twice the work, from the engine's load study (crates/analysis/src/sizing/load.rs: the
// same lab at a quarter of the week's counts up to four times them), its curve with the week as it
// is marked "you"; and how busy each kind was, busiest first. A what-if (lib/week/whatnext.ts)
// runs the changed week and its load study and draws them dashed on the same tiles, each figure
// read "now → then". Figures only: the person judges them. The planning answer is startplan.ts.
import { jobWith } from "../../../lib/analysis/levers.js";
import { refused, type Summary } from "../../../lib/analysis/protocol.js";
import type { LoadRow, Point } from "../../../lib/analysis/sizing.js";
import { binned, busiest, hours, niceWidth, minutesText, pointAt, spread, resultTimes, type Busy, type Spread } from "../../../lib/week/answer.js";
import { whatIfJob, type WhatIf } from "../../../lib/week/whatnext.js";
import type { Results, SimOutput } from "../../../lib/types.js";
import { runLatest, runStudy, stopStudy } from "../../analysis/client.js";
import { currentBase } from "../../analysis/ranking.js";
import { el } from "../editor/dom.js";
import { onRunApplied } from "../state.js";
import { asked, figure, tile, whatIfBar, whatIfRows, type Asking, type RowMaker } from "../widgets/answer.js";
import { classIcon } from "../widgets/classicon.js";
import { curveChart } from "../widgets/curve.js";
import { svgEl } from "../work/svg.js";
import { showView } from "./router.js";
import { closeSheet } from "./sheets.js";

/** The run on screen. */
let last: SimOutput | null = null;
onRunApplied((d) => (last = d));

/** Leaving an answer stops a study still measuring, so it never paints where nobody looks. */
export function leaveAnswer(): void {
  stopStudy();
}

interface Have extends Asking {
  load: Point[];
  thenLoad: Point[];
  /** The engine's name for the span the arrivals were drawn over ("a week"). */
  window: string;
  /** The what-if's week, run. */
  then: Summary | null;
  ui: { bar: HTMLElement; line: HTMLElement; tiles: HTMLElement };
}

export function haveView(row: RowMaker): HTMLElement {
  const ui = { bar: el("div", "answer-whatif-bar"), line: el("p", "cmp-sub"), tiles: el("div", "answer-tiles") };
  const h: Have = { load: [], thenLoad: [], window: "a week", then: null, whatIf: null, study: null, pending: null, ui, repaint: () => paint(h), measure: (w) => measure(h, w), forget: () => void ((h.then = null), (h.thenLoad = [])) };
  const rows = el("div", "q-list");
  rows.append(...nextRows(h, row));
  const box = el("div", "check");
  box.append(ui.bar, ui.line, ui.tiles, rows);
  say(h, "");
  if (last) measure(h, null);
  paint(h);
  return box;
}

/** What to ask next: of the busiest kind, if it failed more and if there were one more; then the
 * week played out. */
function nextRows(h: Have, row: RowMaker): HTMLElement[] {
  const top = last ? busiest(last.results)[0]?.name : undefined;
  const asks: WhatIf[] = top ? [{ kind: "fail", type: top }, { kind: "more", type: top }] : [];
  const watch = row("Watch the week", "The lab playing the week, instrument by instrument.", "have-watch", () => (closeSheet(), showView("lab")));
  return [...whatIfRows(h, currentBase(), asks, row, "have"), watch];
}

function say(h: Have, line: string): void {
  h.ui.line.textContent = line;
  h.ui.line.hidden = !line;
}

/** The load study of the week as it is (`w` null) or of a what-if's, which is also run once. */
function measure(h: Have, w: WhatIf | null): void {
  const job = w ? whatIfJob(currentBase(), w) : jobWith(currentBase());
  if (!job) return say(h, "This lab cannot be asked that.");
  if (w) void runThen(h, w, job);
  const into = w ? (h.thenLoad = []) : h.load;
  h.study = w ? "then" : "now";
  runStudy({ kind: "load", job }, {
    row: (r) => heard(h, into, r as LoadRow),
    end: (why) => {
      h.study = null;
      say(h, why ? `${why[0].toUpperCase()}${why.slice(1)}.` : "");
      paint(h);
      asked(h);
    },
  });
}

function heard(h: Have, into: Point[], r: LoadRow): void {
  if (!("point" in r.row)) return;
  into.push(r.row.point);
  h.window = r.row.window || h.window;
  paint(h);
}

async function runThen(h: Have, w: WhatIf, job: Parameters<typeof runLatest>[1][number]): Promise<void> {
  const [o] = (await runLatest("start-whatif", [job])) ?? [];
  if (h.whatIf !== w || !o) return;
  if (refused(o)) say(h, `This lab does not run as set: ${o.error}.`);
  else h.then = o;
  paint(h);
}

function paint(h: Have): void {
  whatIfBar(h);
  if (!last) return void h.ui.tiles.replaceChildren(el("p", "muted-text", "No week has run yet."));
  h.ui.tiles.replaceChildren(timeTile(h, last.results), twiceTile(h), busyTile(h, last.results));
}

/** Every experiment's time to result as bars, a what-if's as a dashed outline over them, with the
 * ends of the range under them. */
function spreadChart(s: Spread, then: number[] | null): SVGSVGElement {
  const n = Math.max(s.bins.length, then?.length ?? 0), top = Math.max(...s.bins, ...(then ?? [])), w = 300, h = 110, bw = w / n;
  const y = (c: number): number => h - (c / top) * h;
  const svg = svgEl("svg", { viewBox: `0 0 ${w} ${h + 16}`, role: "img", "aria-label": `Time to result of every experiment, in bins of ${minutesText(s.width)}` }, "answer-hist");
  s.bins.forEach((c, i) => svg.append(svgEl("rect", { x: i * bw + 1, y: y(c), width: Math.max(1, bw - 2), height: h - y(c) }, "answer-bar")));
  if (then) svg.append(svgEl("polyline", { points: then.flatMap((c, i) => [`${i * bw},${y(c)}`, `${(i + 1) * bw},${y(c)}`]).join(" ") }, "answer-then"));
  const end = (x: number, text: string, anchor: string) => Object.assign(svgEl("text", { x, y: h + 13, "text-anchor": anchor }, "answer-axis"), { textContent: text });
  svg.append(end(0, "0", "start"), end(w, minutesText(s.width * n), "end"));
  return svg;
}

function timeTile(h: Have, r: Results): HTMLElement {
  const times = h.then?.result_times?.length ? h.then.result_times : null, mine = resultTimes(r);
  // A what-if's week is read on the same bins, wide enough for the longer of the two.
  const s = spread(mine, 12, times ? niceWidth(Math.max(...mine, ...times), 12) : 0);
  if (!s) return tile("Time to result, average", el("p", "muted-text", "No experiment finished."));
  const then = times && spread(times);
  return tile("Time to result, average", figure(h, minutesText(s.avg), then ? minutesText(then.avg) : null), el("span", "muted-text", `9 in 10 within ${minutesText(s.p90)}`), spreadChart(s, times && binned(times, s.width)));
}

const avgAt = (points: readonly Point[], m: number): string | null => {
  const p = pointAt(points, m);
  return p ? minutesText(p.figures.avg_result_time) : null;
};

const loadSeries = (points: readonly Point[]) => ({ xs: points.map((p) => p.figures.experiments), ys: points.map((p) => hours(p.figures.avg_result_time)) });

function twiceTile(h: Have): HTMLElement {
  const now = avgAt(h.load, 2) ?? (h.study === "now" ? "…" : "–");
  const body: Node[] = [figure(h, now, avgAt(h.thenLoad, 2))];
  const you = h.load.findIndex((p) => p.multiple === 1);
  if (h.load.length) body.push(curveChart({
    label: "Time to result against experiments", x: `Experiments ${h.window}`, y: "Time to result (h)", size: [320, 200],
    now: loadSeries(h.load), then: h.whatIf ? loadSeries(h.thenLoad) : null, marks: new Map(you < 0 ? [] : [[you, "you"]]),
  }));
  return tile("At twice the work", ...body);
}

function busyRow(h: Have, b: Busy, then: Busy | undefined): HTMLElement {
  const row = el("div", "answer-busy");
  const bar = svgEl("svg", { viewBox: "0 0 100 8", preserveAspectRatio: "none", "aria-hidden": "true" }, "answer-busy-bar");
  bar.append(svgEl("rect", { x: 0, y: 0, width: Math.max(0.5, b.pct), height: 8 }, "answer-bar"));
  if (then) bar.append(svgEl("line", { x1: then.pct, y1: 0, x2: then.pct, y2: 8 }, "answer-then-tick"));
  const pct = (x: Busy | undefined): string | null => (x ? `${Math.round(x.pct)}%` : null);
  row.append(classIcon(b.id), el("span", "", b.name), bar, figure(h, pct(b)!, pct(then), "data muted-text"));
  return row;
}

function busyTile(h: Have, r: Results): HTMLElement {
  const then = h.then ? busiest(h.then) : [];
  return tile("Busy, share of the week", ...busiest(r).map((b) => busyRow(h, b, then.find((t) => t.name === b.name))));
}
