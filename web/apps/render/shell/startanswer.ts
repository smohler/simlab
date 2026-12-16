// The Start view's answers: the question the person came with, answered where they asked it. For
// "What lab does this work need?" that is Compare's own lab-size study (apps/analysis/sizeview.ts),
// measured in place on the work and lab now set up: the labs of every size as curves, a lab picked
// to see what it holds and put it on screen. For "Your lab, this week" it is the run on screen (how
// long results took, how busy each kind was; lib/week/answer.ts) and Compare's load study, the
// work grown and shrunk. What to ask next follows each. Figures only: the person judges them.
import { runLatest, stopStudy } from "../../analysis/client.js";
import { paintPair } from "../../analysis/pairview.js";
import { failureJobs, failurePair } from "../../../lib/analysis/pairs.js";
import { refused, type Outcome, type Summary } from "../../../lib/analysis/protocol.js";
import { currentBase } from "../../analysis/ranking.js";
import { showSize } from "../../analysis/sizeview.js";
import { busiest, minutesText, resultTimes, spread, type Busy, type Spread } from "../../../lib/week/answer.js";
import type { Results, SimOutput } from "../../../lib/types.js";
import { el } from "../editor/dom.js";
import { onRunApplied } from "../state.js";
import { classIcon } from "../widgets/classicon.js";
import { svgEl } from "../work/svg.js";

/** The run on screen, for "Your lab, this week". */
let last: SimOutput | null = null;
onRunApplied((d) => (last = d));

/** The labs of every size for this work, measured as the study runs, then `next`. */
export function planView(next: HTMLElement[]): HTMLElement {
  const box = el("div", "check");
  const rows = el("div", "q-list");
  rows.append(...next);
  box.append(...study("need"), rows);
  return box;
}

/** Leaving an answer stops a study still measuring, so it never paints where nobody looks. */
export function leaveAnswer(): void {
  stopStudy();
}

/** Compare's study of `topic` measured into the answer, with the line that says where it stands. */
function study(topic: "need" | "load"): HTMLElement[] {
  const [line, host] = [el("p", "cmp-sub"), el("div", "cmp-body")];
  const measure = (): void => showSize(topic, currentBase(), host, (said) => (line.textContent = said), measure);
  measure();
  return [line, host];
}

/** Every experiment's time to result as bars, with the ends of the range under them. */
function spreadChart(s: Spread): SVGSVGElement {
  const top = Math.max(...s.bins), w = 240, h = 64, bw = w / s.bins.length;
  const svg = svgEl("svg", { viewBox: `0 0 ${w} ${h + 16}`, role: "img", "aria-label": `Time to result of every experiment, in bins of ${minutesText(s.width)}` }, "answer-hist");
  s.bins.forEach((n, i) => svg.append(svgEl("rect", { x: i * bw + 1, y: h - (n / top) * h, width: Math.max(1, bw - 2), height: (n / top) * h }, "answer-bar")));
  const end = (x: number, text: string, anchor: string) => Object.assign(svgEl("text", { x, y: h + 13, "text-anchor": anchor }, "answer-axis"), { textContent: text });
  svg.append(end(0, "0", "start"), end(w, minutesText(s.width * s.bins.length), "end"));
  return svg;
}

function timeTile(r: Results): HTMLElement {
  const box = el("section", "answer-tile");
  const s = spread(resultTimes(r));
  box.append(el("h2", "answer-label", "Time to result"));
  if (!s) {
    box.append(el("p", "muted-text", "No experiment finished."));
    return box;
  }
  box.append(el("span", "answer-fig", minutesText(s.avg)), el("span", "muted-text", `9 in 10 within ${minutesText(s.p90)}`), spreadChart(s));
  return box;
}

function busyRow(b: Busy): HTMLElement {
  const row = el("div", "answer-busy");
  const bar = svgEl("svg", { viewBox: "0 0 100 8", preserveAspectRatio: "none", "aria-hidden": "true" }, "answer-busy-bar");
  bar.append(svgEl("rect", { x: 0, y: 0, width: Math.max(0.5, b.pct), height: 8 }, "answer-bar"));
  row.append(classIcon(b.id), el("span", "", b.name), bar, el("span", "data muted-text", `${Math.round(b.pct)}%`));
  return row;
}

function busyTile(r: Results): HTMLElement {
  const box = el("section", "answer-tile");
  box.append(el("h2", "answer-label", "Busy, share of the week"), ...busiest(r).map(busyRow));
  return box;
}

/** The week on the lab: how long results took and how busy each kind was, then the work grown and
 * shrunk (Compare's load study), then `next`. */
export function haveView(next: HTMLElement[]): HTMLElement {
  const box = el("div", "check");
  const tiles = el("div", "answer-tiles");
  tiles.append(...(last ? [timeTile(last.results), busyTile(last.results)] : [el("p", "muted-text", "No week has run yet.")]));
  const rows = el("div", "q-list");
  rows.append(...next);
  whatIf = el("section", "answer-whatif");
  whatIf.hidden = true;
  box.append(tiles, el("h2", "answer-label", "As the work grows"), ...study("load"), whatIf, rows);
  return box;
}

/** Where a what-if is shown on the answer on screen; null when none is. */
let whatIf: HTMLElement | null = null;
let asked = 0;

const summaryOf = (o: Outcome | undefined): Summary | string => (!o ? "The run did not finish." : refused(o) ? `This lab does not run as set: ${o.error}.` : o);

/** "What if instruments fail?": the same week with ten times the failures, run beside the week as it
 * is (Compare's failure pair), shown on the answer above what to ask next. A later ask supersedes it. */
export async function showWhatIf(_topic: "fail"): Promise<void> {
  const host = whatIf;
  if (!host?.isConnected) return;
  const n = ++asked, b = currentBase();
  const [line, body, close] = [el("p", "cmp-sub", "Running both weeks…"), el("div", "answer-pair"), el("button", "link", "Close")];
  close.addEventListener("click", () => (host.hidden = true));
  host.replaceChildren(el("h2", "answer-label", "What if instruments fail?"), line, body, close);
  host.hidden = false;
  const outcomes = await runLatest("start-whatif", failureJobs(b));
  if (n === asked && host.isConnected && outcomes) paintFailures(line, body, outcomes, b);
}

/** The two weeks side by side under the comparison's verdict, or why one of them did not run. */
function paintFailures(line: HTMLElement, body: HTMLElement, outcomes: (Outcome | undefined)[], b: ReturnType<typeof currentBase>): void {
  const [now, more] = [summaryOf(outcomes[0]), summaryOf(outcomes[1])];
  if (typeof now === "string" || typeof more === "string") {
    line.textContent = typeof now === "string" ? now : (more as string);
    return;
  }
  const pair = failurePair(now, more, b);
  line.textContent = pair.verdict;
  paintPair(body, pair, null);
}

