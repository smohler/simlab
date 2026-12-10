// "This week" under the lab, as ONE row of numbers (lib/week/strip.ts): the average experiment,
// the share of it spent waiting, how busy the instruments were, how many experiments were
// rerouted and, when the week has deadlines, how many were met. Each number is a button that
// opens the sentence explaining it (shared popover, widgets/popover.ts); what the run supplied
// for its rule and its time-sensitive steps are chips that open their full line. Under the row,
// at most one suggestion (lib/week/suggest.ts), on one line with its action and an ⓘ for why.
// The sentences used to sit here at rest, five lines and a column of callouts; the user's
// verdict (2026-11-29) was "so much statically displayed text on the simulation for god sakes".
//
// Repainted when a different run is on screen — checked each frame by identity, because a run
// can also be cleared (a mode switch, a refusal) — and when a counterfactual or a ranking lands.
// The old readout strip stays below for a Cloud run only (week.css): there it carries the
// fleet's own counts, which no figure says.
import type { Results } from "../../../lib/types.js";
import { getValue, lockReason, num, onStoreChange, setValue, setValues } from "../../../lib/settings/store.js";
import { figures, oneLine } from "../../../lib/week/sentences.js";
import type { EntryTable } from "../../../lib/week/entries.js";
import { strip, type Chip, type Figure } from "../../../lib/week/strip.js";
import { suggestion, type Action, type Suggestion } from "../../../lib/week/suggest.js";
import { onRanking } from "../../../lib/week/ranking.js";
import type { RenderState } from "../state.js";
import { currentRanking, currentRefusals } from "../../analysis/ranking.js";
import { SIMPLE_WORK } from "../../../lib/work/presets.js";
import { activeExperimentFile } from "../../../lib/work/expfile.js";
import { onSimpleAverage, simpleAverage } from "./whatif.js";
import { infoButton, popover, text, type Popover } from "../widgets/popover.js";

let shown: Results | null | undefined;
let shownError: string | null = null;
let row: HTMLElement | null = null;
let note: HTMLElement;
let title: HTMLElement;
let cloud = false;
const pops = new Map<string, Popover>();

interface Tip {
  box: HTMLElement;
  text: HTMLElement;
  go: HTMLButtonElement;
  why: Popover;
  act: Action | null;
}
let tip: Tip | null = null;

function span(cls: string, text = ""): HTMLSpanElement {
  const s = document.createElement("span");
  s.className = cls;
  s.textContent = text;
  return s;
}

/** The popover for a figure or chip, made the first time its key is shown and kept after. */
function popFor(key: string, cls: string): Popover {
  let p = pops.get(key);
  if (!p) {
    const b = document.createElement("button");
    b.className = cls;
    b.dataset.key = key;
    p = popover(b, { up: true, className: "strip-pop" });
    pops.set(key, p);
  }
  return p;
}

function figure(f: Figure): HTMLElement {
  const p = popFor(f.key, "fig");
  p.trigger.replaceChildren(span("fig-val", f.value), span("fig-label", f.label));
  p.trigger.setAttribute("aria-label", `${f.value} ${f.label}: what this means`);
  p.set([text(f.say), ...(f.lines ?? []).map((l) => text(l))]);
  return p.root;
}

function cells(tag: "th" | "td", values: readonly string[]): HTMLTableRowElement {
  const tr = document.createElement("tr");
  tr.append(...values.map((v) => Object.assign(document.createElement(tag), { textContent: v })));
  return tr;
}

function tableOf(t: EntryTable): HTMLElement[] {
  const table = document.createElement("table");
  table.className = "strip-table";
  const head = table.createTHead();
  head.append(cells("th", t.head));
  table.createTBody().append(...t.rows.map((r) => cells("td", r)));
  return t.more ? [table, text(t.more, "pop-text pop-muted")] : [table];
}

function chip(c: Chip): HTMLElement {
  const p = popFor(c.key, "chip");
  p.trigger.textContent = c.label;
  p.set([text(c.say), ...(c.table ? tableOf(c.table) : [])]);
  p.panel.classList.toggle("pop-fit", !!c.table);
  return p.root;
}

function act(a: Action): void {
  if (a.kind === "simple") setValues(SIMPLE_WORK);
  else setValue("scheduler_type", a.rule);
}

function paintTip(r: Results | null): void {
  if (!tip) return;
  const s: Suggestion | null = r ? suggest(r) : null;
  tip.box.hidden = !s;
  if (!s) return void tip.why.close();
  tip.text.textContent = s.text;
  tip.go.textContent = s.label;
  tip.why.set(s.detail);
  tip.act = s.act;
}

function suggest(r: Results): Suggestion | null {
  const f = figures(r);
  // A file in force is the work; "Try simple assays" would change the pattern, not the file.
  const pattern = !activeExperimentFile();
  return suggestion({
    samplesMax: pattern ? num("samples_max") : 1, stepsMax: pattern ? num("steps_max") : 1, avg: f.avg, wait: f.wait,
    simpleAvg: cloud || !pattern ? null : simpleAverage(), rule: getValue("scheduler_type") as string,
    ranking: currentRanking(), ruleLock: lockReason("scheduler_type"), refused: Object.keys(currentRefusals()),
  });
}

function paint(r: Results | null, refusal: string | null = null): void {
  const s = strip(r, refusal);
  note.textContent = s.note;
  const keep = new Set([...s.figures.map((f) => f.key), ...s.chips.map((c) => c.key)]);
  for (const [key, p] of pops) if (!keep.has(key)) p.close();
  row!.replaceChildren(title, ...(s.note ? [note] : []), ...s.figures.map(figure), ...s.chips.map(chip));
  // The run in one line under the preview beside a sheet; the Start card says only a refusal.
  const line = document.getElementById("preview-line");
  if (line) line.textContent = refusal ?? oneLine(r);
  const refused = document.getElementById("start-refusal");
  if (refused) {
    refused.textContent = refusal ?? "";
    refused.hidden = !refusal;
  }
  paintTip(r);
}

function mountTip(host: HTMLElement): Tip {
  const box = document.createElement("div");
  box.className = "week-tip";
  box.hidden = true;
  const go = document.createElement("button");
  go.type = "button";
  go.className = "btn btn-compact btn-primary";
  const why = infoButton("Why this is suggested", { up: true });
  const t: Tip = { box, text: span("tip-text"), go, why, act: null };
  go.addEventListener("click", () => t.act && act(t.act));
  box.append(t.text, go, why.root);
  host.appendChild(box);
  return t;
}

/** Build the strip and the suggestion line into `host` (the readout strip is mounted after). */
export function mountWeek(host: HTMLElement): void {
  row = document.createElement("div");
  row.className = "strip";
  title = span("strip-title", "This week");
  note = span("strip-note");
  host.appendChild(row);
  tip = mountTip(host);
  const again = () => paintTip(shown ?? null);
  onSimpleAverage(again);
  onRanking(again);
  // A fleet coming up or going down locks or frees the rule, and the suggestion follows it.
  onStoreChange((keys) => keys.includes("scheduler_type") && again());
  paint(null);
}

/** Each frame: repaint when the run on screen is not the one described. */
export function paintWeek(state: RenderState): void {
  const r = state.simData?.results ?? null;
  const why = r ? null : state.runError ?? null;
  if ((r === shown && why === shownError) || !row) return;
  shown = r;
  shownError = why;
  cloud = state.owner === "cloud";
  paint(r, why);
}
