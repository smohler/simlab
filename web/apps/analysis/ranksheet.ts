// The Rules sheet, "Rules": the same week under every scheduling rule,
// fastest first, each with a bar against the slowest and the rule in use highlighted. Choosing
// one applies it and closes the sheet; the week then runs again under it.
//
// A rule that did not run (an experiment file refuses one whose required input it does not
// declare) is listed under the ranking by name with the reason, and the lede says the ranking
// covers only the rules that ran. The lede is one short line; what the ranking covers and which
// rules are the algorithms their names say open from the ⓘ beside it (user, 2026-11-29).
//
// Opened with no ranking for what is on screen, it ranks one in the analysis worker and shows
// the runs coming in. A new run landing while it is open (a setting changed) ranks again.
import { rankRows, refusedRows, rulesThatRan, type RankRow } from "../../lib/analysis/rank.js";
import { onRanking, type Refusals } from "../../lib/week/ranking.js";
import { RULES_STATUS, ruleLabel } from "../../lib/settings/schedulers.js";
import { lockReason, setValue } from "../../lib/settings/store.js";
import { el } from "../render/editor/dom.js";
import { closeSheet, registerSheet } from "../render/shell/sheets.js";
import { onRunApplied } from "../render/state.js";
import { svgEl } from "../render/work/svg.js";
import { progressLine } from "./progress.js";
import { infoButton } from "../render/widgets/popover.js";
import { currentBase, currentCells, currentRanking, currentRefusals, rank } from "./ranking.js";

/** A bar `pct` long of a full-width track, drawn in its own 100 x 10 box. */
function bar(pct: number, current: boolean): SVGSVGElement {
  const svg = svgEl("svg", { viewBox: "0 0 100 10", preserveAspectRatio: "none", "aria-hidden": "true" }, "rank-bar");
  svg.append(svgEl("rect", { x: 0, y: 0, width: 100, height: 10 }, "bar-track"));
  svg.append(svgEl("rect", { x: 0, y: 0, width: pct, height: 10 }, current ? "bar-current" : "bar-other"));
  return svg;
}

function row(r: RankRow): HTMLButtonElement {
  const b = el("button", r.current ? "rank-row on" : "rank-row");
  b.type = "button";
  const name = el("span", "rank-name");
  name.append(el("span", "rank-rule", r.name));
  b.append(name, bar(r.pct, r.current), el("span", "rank-avg", r.avg));
  // While a deployed fleet holds the rule the ranking still reads, but no row applies.
  const why = lockReason("scheduler_type");
  b.disabled = why !== null;
  b.title = why ?? ruleLabel(r.rule);
  b.addEventListener("click", () => (setValue("scheduler_type", r.rule), closeSheet()));
  return b;
}

/** The lede's one line: fastest first, and what choosing does (or why it does nothing now). */
function lede(left: Refusals, why: string | null): string {
  const out = Object.keys(left).length;
  const below = out === 0 ? "" : ` ${out} did not run.`;
  return `Fastest first.${below} ${why ? `${why}.` : "Click to use."}`;
}

/** What the ranking covers: every rule, or only those that ran, with the rest named below; and,
 * on a lab with one-batch cells, what a rule can decide there (`Graph::one_batch_cells`). */
function ranked(left: Refusals, cells: readonly string[]): string {
  const out = Object.keys(left).length;
  const below = out === 0 ? "" : ` ${out} did not run, listed below.`;
  return `The same week under ${rulesThatRan(left)}, by time to result.${below} ${RULES_STATUS}${cellsNote(cells)}`;
}

/** In a one-batch cell a rule picks only the next batch and its copy. */
function cellsNote(cells: readonly string[]): string {
  if (!cells.length) return "";
  return ` In one-batch cells (${cells.join(", ")}) a rule picks only the next batch and its copy, so rules that only route take FCFS's times.`;
}

/** The rules that did not run, each by name with the engine's reason. */
function refusedList(left: Refusals, file: boolean): HTMLElement[] {
  const rows = refusedRows(left);
  if (!rows.length) return [];
  const head = el("p", "sheet-lede", file ? "Did not run on this file:" : "Did not run this week:");
  return [head, ...rows.map((r) => el("p", "sheet-note", `${r.name}: ${r.why.replace(/\.$/, "")}.`))];
}

const NONE = "No rule could run; the Lab view says why.";

export function registerRankSheet(): void {
  const pane = el("div", "rank-pane");
  const head = el("div", "lede-row");
  const line = el("p", "sheet-lede", lede({}, null));
  const about = infoButton("About this ranking", { className: "pop-wide" });
  about.set(ranked({}, []));
  head.append(line, about.root);
  const progress = progressLine("Running every rule");
  const list = el("div", "rank-list");
  pane.append(head, progress.el, list);
  let open = false;
  const paint = (): void => {
    if (!open) return;
    const b = currentBase();
    const r = currentRanking();
    if (!r) return list.replaceChildren(), void rank(b, progress.show);
    progress.hide();
    const rows = rankRows(r, b.params.scheduler_type as string);
    if (!rows.length) {
      line.textContent = NONE;
      return list.replaceChildren();
    }
    const left = currentRefusals();
    line.textContent = lede(left, lockReason("scheduler_type"));
    about.set(ranked(left, currentCells()));
    list.replaceChildren(...rows.map(row), ...refusedList(left, b.experiments !== null));
  };
  const show = (): void => ((open = true), paint());
  registerSheet({ id: "rules", title: "Rules", pane, onShow: show, onHide: () => (open = false) });
  onRanking(paint);
  onRunApplied(paint);
}
