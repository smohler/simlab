// The Start view's answer to "What lab does this work need?": the labs the engine grows for the
// work set up (crates/analysis/src/sizing/grow.rs: one of each kind the steps use, then one more of
// the busiest kind the week was short of), as ONE curve of time to result against instruments.
// Each lab is a point to pick; the tiles say what the picked one holds, how long results took and
// how busy its busiest kind was. A what-if grows the labs again for the changed week and dashes its
// curve over the first, the tiles reading "now → then". Figures only: the person picks.
import { jobWith } from "../../../lib/analysis/levers.js";
import type { Ended, GrowRow, Rung } from "../../../lib/analysis/sizing.js";
import { busiestKind, holdsText, shareIn, statesDue, hours, minutesText, rungMarks, rungOf } from "../../../lib/week/answer.js";
import { whatIfJob, type WhatIf } from "../../../lib/week/whatnext.js";
import { runStudy } from "../../analysis/client.js";
import { currentBase } from "../../analysis/ranking.js";
import { el } from "../editor/dom.js";
import { setLab } from "../editor/store.js";
import { asked, figure, tile, whatIfBar, whatIfRows, type Asking, type RowMaker } from "../widgets/answer.js";
import { curveChart } from "../widgets/curve.js";
import { showView } from "./router.js";
import { closeSheet } from "./sheets.js";

/** The most instruments a lab grows to, as Compare's own default. */
const MOST = 100;

interface Plan extends Asking {
  now: Rung[];
  then: Rung[];
  ended: Ended | null;
  picked: number;
  /** The person picked a lab; till then the pick follows the newest, ending on the engine's last. */
  chosen: boolean;
  ui: { line: HTMLElement; bar: HTMLElement; chart: HTMLElement; tiles: HTMLElement };
}

const ASKS: readonly WhatIf[] = [{ kind: "double" }, { kind: "fail", type: null }];

export function planView(row: RowMaker): HTMLElement {
  const ui = { line: el("p", "cmp-sub"), bar: el("div", "answer-whatif-bar"), chart: el("div", "answer-panel"), tiles: el("div", "answer-tiles") };
  const p: Plan = { now: [], then: [], ended: null, picked: 0, chosen: false, whatIf: null, study: null, pending: null, ui, repaint: () => paint(p), measure: (w) => measure(p, w), forget: () => void (p.then = []) };
  const rows = el("div", "q-list");
  rows.append(row("Show me this lab", "The picked lab, on screen.", "plan-show", () => show(p)), ...whatIfRows(p, currentBase(), ASKS, row, "plan"));
  const box = el("div", "check");
  box.append(ui.bar, ui.line, ui.chart, ui.tiles, rows);
  paint(p);
  measure(p, null);
  return box;
}

/** Grow the labs for the week as it is (`w` null) or as a what-if changes it. */
function measure(p: Plan, w: WhatIf | null): void {
  const b = currentBase(), job = w ? whatIfJob(b, w) : jobWith(b);
  if (!job) return say(p, "This lab cannot be asked that.");
  const into = w ? (p.then = []) : p.now;
  p.study = w ? "then" : "now";
  say(p, "Measuring…");
  // Work that says when it is due grows until every due time is met; other work until nothing is short.
  runStudy({ kind: "grow", job, most: MOST, ...(statesDue(job.experiments) ? { until: "on-time" as const } : {}) }, {
    row: (r) => heard(p, into, r as GrowRow, !w),
    end: (why) => {
      p.study = null;
      say(p, why ? `${why[0].toUpperCase()}${why.slice(1)}.` : "");
      asked(p);
    },
  });
}

function heard(p: Plan, into: Rung[], r: GrowRow, own: boolean): void {
  if (!("rung" in r.row)) return;
  into.push(r.row.rung);
  if (own && r.row.ended) p.ended = r.row.ended;
  if (own && !p.chosen) p.picked = p.now.length - 1;
  say(p, `Measuring… ${r.row.rung.instruments} instruments`);
  paint(p);
}

function say(p: Plan, line: string): void {
  p.ui.line.textContent = line;
  p.ui.line.hidden = !line;
}

const series = (rungs: readonly Rung[], of: (r: Rung) => number = (r) => r.figures.avg_result_time) => ({ xs: rungs.map((r) => r.instruments), ys: rungs.map((r) => hours(of(r))) });

/** The part of each lab's time to result spent waiting for people, when any was: the floor no
 * instrument lowers. */
const floorOf = (rungs: readonly Rung[]) => (rungs.some((r) => r.figures.closed_wait > 0) ? series(rungs, (r) => r.figures.closed_wait) : null);

function paint(p: Plan): void {
  whatIfBar(p);
  const had = p.ui.chart.contains(document.activeElement);
  const chart = curveChart({
    label: "Time to result against instruments in the lab", x: "Instruments in the lab", y: "Time to result, average (h)",
    now: series(p.now), then: p.whatIf ? series(p.then) : null, floor: floorOf(p.now), floorName: "waiting for people",
    picked: p.picked, marks: rungMarks(p.now, p.picked, p.ended),
    pick: (i) => ((p.picked = i), (p.chosen = true), paint(p)), says: (i) => `${p.now[i].instruments} instruments, ${minutesText(p.now[i].figures.avg_result_time)}`,
  });
  p.ui.chart.replaceChildren(...(p.now.length ? [chart] : []));
  p.ui.chart.hidden = !p.now.length;
  if (had) chart.focus();
  paintTiles(p);
}

function paintTiles(p: Plan): void {
  const r = p.now[p.picked], then = r && rungOf(p.then, r.instruments);
  p.ui.tiles.hidden = !r;
  if (!r) return;
  const time = (x: Rung | undefined): string | null => (x ? minutesText(x.figures.avg_result_time) : null);
  p.ui.tiles.replaceChildren(
    tile(`${r.instruments} instruments`, el("span", "answer-holds", holdsText(r))),
    tile("Time to result, average", figure(p, time(r)!, time(then)), ...waitedForPeople(r)),
    busiestTile(p, r, then),
  );
}

/** The picked lab's busiest kind and its share, and that kind's share in the what-if's lab. */
function busiestTile(p: Plan, r: Rung, then: Rung | undefined): HTMLElement {
  const top = busiestKind(r);
  if (!top) return tile("Busiest, share of the week");
  return tile("Busiest, share of the week", figure(p, shareIn(r, top.name)!, shareIn(then, top.name)), el("span", "muted-text", top.name));
}

/** How much of the average was waiting for people, when any was. */
function waitedForPeople(r: Rung): HTMLElement[] {
  const m = r.figures.closed_wait;
  return m > 0 ? [el("span", "muted-text", `${minutesText(m)} of it waiting for people`)] : [];
}

/** "Show me this lab": the picked lab on screen, in the Lab view. */
function show(p: Plan): void {
  const r = p.now[p.picked];
  if (!r) return;
  setLab(r.lab);
  closeSheet();
  showView("lab");
}
