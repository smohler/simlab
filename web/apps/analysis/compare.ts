// The Compare view: the lab on screen compared, each run in the analysis worker (lib/analysis/).
// Two are questions of size, measured row by row and left to the person (sizeview.ts). The other
// three are said in a verdict computed from their own runs:
//
// - What raises utilization: the lab one change at a time (lever table) beside a sweep of one
//   lever. The table's batch holds the 29-rule ranking too, since one lever is the fastest rule;
//   the ranking it produces is published for the Lab view's suggestion like any other.
// - Bench arrangement: the same week on mixed and on specialized benches.
// - Failure rate: the same week at today's failure rate and at ten times it.
//
// It computes when it is looked at, and again when a new run lands while it is on screen (a
// setting changed); a newer refresh supersedes an older one's batch.
import { cached } from "../../lib/analysis/cache.js";
import { leverClosing, leverRows, leverVerdict, type Closing, type Next } from "../../lib/analysis/leverrows.js";
import { jobWith, levers, ruleLever, type Base } from "../../lib/analysis/levers.js";
import { arrangementJobs, arrangementPair, arrangementUnavailable, benchSketch, failureJobs, failurePair } from "../../lib/analysis/pairs.js";
import { refused, type Outcome, type Summary } from "../../lib/analysis/protocol.js";
import { fastestRule, rankingJobs } from "../../lib/analysis/rank.js";
import { lockOf, setValues } from "../../lib/settings/store.js";
import { button, el } from "../render/editor/dom.js";
import { onViewShown, showView } from "../render/shell/router.js";
import { openSheet } from "../render/shell/sheets.js";
import { showSettings } from "../render/settings/view.js";
import { onRunApplied } from "../render/state.js";
import { runLatest, stopStudy } from "./client.js";
import { showSize, type SizeTopic } from "./sizeview.js";
import { paintLeverTable } from "./levertable.js";
import { paintPair } from "./pairview.js";
import { progressLine, type ProgressLine } from "./progress.js";
import { currentBase, publishFrom } from "./ranking.js";
import { sweepPanel, type SweepPanel } from "./sweepchart.js";
import { topSweeps } from "../../lib/analysis/sweep.js";

export type Topic = "levers" | "arr" | "fail" | SizeTopic;

const TOPICS: [Topic, string][] = [["need", "Lab size"], ["load", "Load"], ["levers", "Utilization"], ["arr", "Arrangement"], ["fail", "Failures"]];

const SIZE_TITLES: Record<SizeTopic, string> = { need: "What lab do I need?", load: "How much can my lab do?" };

const LEVERS_SUB = "Balance is the geometric mean of efficiency and utilization.";

interface View {
  segs: HTMLButtonElement[];
  verdict: HTMLElement;
  sub: HTMLElement;
  body: HTMLElement;
  next: HTMLElement;
  progress: ProgressLine;
  sweeps: SweepPanel;
}

let topic: Topic = "levers";
let generation = 0;
let ui: View;

function build(): View {
  const progress = progressLine("Running your lab");
  const [verdict, sub, body, next] = [el("h1", "cmp-verdict"), el("p", "cmp-sub"), el("div", "cmp-body"), el("div", "cmp-next")];
  return { segs: [], verdict, sub, body, next, progress, sweeps: sweepPanel() };
}

function act(n: Next): void {
  if (n.kind === "rank") openSheet("rules");
  else if (n.kind === "topic") choose(n.topic);
  else if (n.kind === "settings") showSettings(n.group);
  else if (n.kind === "sheet") openSheet(n.id);
  else if (n.kind === "lab") showView("lab");
  else setValues(n.patch);
}

function say(verdict: string, sub: string, closing: Closing | null): void {
  ui.verdict.textContent = verdict;
  ui.sub.textContent = sub;
  ui.next.hidden = !closing;
  if (closing) ui.next.replaceChildren(...closingParts(closing));
}

// A closing that would change a setting a deployed fleet holds says why it cannot, and its
// button stays disabled (S-180): the store refuses the write anyway.
function closingParts(c: Closing): HTMLElement[] {
  const why = c.act.kind === "set" ? lockOf(Object.keys(c.act.patch)) : null;
  const b = button(c.label, () => act(c.act), true);
  b.disabled = why !== null;
  return [el("p", "cmp-next-text", why ? `${c.text} ${why}.` : c.text), b];
}

/** The first outcome as a usable run, or why the lab did not run. */
function usable(o: Outcome | undefined): Summary | string {
  if (!o) return "The run did not finish.";
  return refused(o) ? `This lab does not run as set: ${o.error}.` : o;
}

async function showLevers(b: Base, gen: number): Promise<void> {
  const table = el("section", "lever-table");
  table.setAttribute("aria-label", "One change at a time");
  const row = el("div", "cmp-levers");
  row.append(table);
  ui.body.replaceChildren(row);
  const all = levers(b);
  const ranks = rankingJobs(b);
  const outcomes = await runLatest("compare", [jobWith(b), ...ranks, ...all.flatMap((l) => (l.job ? [l.job] : []))], ui.progress.show);
  if (!outcomes || gen !== generation) return;
  const base = usable(outcomes[0]);
  if (typeof base === "string") return say(base, "", null);
  // The fastest of the rules that RAN: a file refuses a rule it lacks the inputs of, and the
  // lever names the ones left out rather than calling the winner the fastest of all 29.
  const { ranking, refusals } = publishFrom(b, outcomes.slice(1, 1 + ranks.length));
  const fastest = fastestRule(ranking);
  const shown = fastest ? [...all, ruleLever(b, fastest, Object.keys(refusals))] : all;
  const rows = leverRows(shown, shown.map((l) => (l.job ? cached(l.job) : undefined)), base);
  paintLeverTable(table, rows);
  row.append(ui.sweeps.el);
  say(leverVerdict(rows), LEVERS_SUB, leverClosing(rows));
  await ui.sweeps.offer(b, topSweeps(rows, b));
}

async function showPair(b: Base, gen: number): Promise<void> {
  const why = topic === "arr" ? arrangementUnavailable(b) : null;
  if (why) return say(why, "", { text: "Only the random layout has an arrangement.", label: "Open the lab", act: { kind: "lab" } });
  const outcomes = await runLatest("compare", topic === "arr" ? arrangementJobs(b) : failureJobs(b), ui.progress.show);
  if (!outcomes || gen !== generation) return;
  const [one, two] = [usable(outcomes[0]), usable(outcomes[1])];
  if (typeof one === "string" || typeof two === "string") return say(typeof one === "string" ? one : (two as string), "", null);
  const pair = topic === "arr" ? arrangementPair(one, two, b) : failurePair(one, two, b);
  const n = [b.params.bpa_num, b.params.ipb_num];
  paintPair(ui.body, pair, topic === "arr" ? [benchSketch(false, n[0], n[1]), benchSketch(true, n[0], n[1])] : null);
  say(pair.verdict, pair.sub, pair.closing);
}

function refresh(): void {
  const gen = ++generation;
  ui.segs.forEach((s, i) => s.classList.toggle("active", TOPICS[i][0] === topic));
  ui.body.replaceChildren();
  // The line belongs to the batch this refresh starts, if any: one that returns early (a
  // declared lab has no arrangement) or finds every run cached reports no progress at all.
  ui.progress.hide();
  stopStudy();
  const b = currentBase();
  if (topic === "need" || topic === "load") {
    const title = SIZE_TITLES[topic];
    say(title, "", null);
    return showSize(topic, b, ui.body, (line) => gen === generation && say(title, line, null), refresh);
  }
  say("Running the comparison…", "", null);
  void (topic === "levers" ? showLevers(b, gen) : showPair(b, gen));
}

function choose(t: Topic): void {
  topic = t;
  refresh();
}

let visible = false;

/** Open Compare at a topic (the Start view's questions). Showing the view refreshes it. */
export function showCompare(t: Topic): void {
  topic = t;
  if (visible) refresh();
  else showView("compare");
}

/** Build the view into `host` and follow the router and the runs. */
export function mountCompare(host: HTMLElement): void {
  ui = build();
  const bar = el("div", "cmp-bar");
  const segs = el("div", "seg-group");
  segs.setAttribute("role", "group");
  segs.setAttribute("aria-label", "What to compare");
  ui.segs = TOPICS.map(([id, name]) => {
    const b = el("button", "seg", name);
    b.type = "button";
    b.addEventListener("click", () => choose(id));
    return b;
  });
  segs.append(...ui.segs);
  bar.append(segs);
  const head = el("section", "cmp-head");
  head.append(ui.verdict, ui.sub);
  host.replaceChildren(bar, head, ui.progress.el, ui.body, ui.next);
  onViewShown((v) => ((visible = v === "compare"), visible ? refresh() : stopStudy()));
  onRunApplied(() => visible && refresh());
}
