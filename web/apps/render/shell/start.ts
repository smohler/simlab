// The Start view: one list (lib/week/start.ts). What the lab runs asks which one; the choice sets
// the week up (lib/workflows/) and becomes the questions that fit it, with the way back, one level
// at a time, above them; a question goes where it is answered. Each row shows only its title, its
// tip appearing under it after a pause on hover or keyboard focus (start.css). Beside it "Your
// lab", the lab on screen drawn bench by bench.
//
// The card follows the lab and the run, not the Start view being looked at. It used to say the
// run in one line; that was cut (#11), and only a refusal is said there now, so a lab that
// cannot run says why where it is shown.
import { labSummary } from "../../../lib/settings/summary.js";
import { setValues } from "../../../lib/settings/store.js";
import { labSketch, levelAt, moreText, TOP, type Act, type At, type Destination, type KeyRow, type Level } from "../../../lib/week/start.js";
import type { Choice } from "../../../lib/workflows/choice.js";
import { showCompare } from "../../analysis/compare.js";
import { el } from "../editor/dom.js";
import { openExactLab } from "../editor/labsheet.js";
import { currentLab, onLabChange } from "../editor/store.js";
import { onRunApplied } from "../state.js";
import { classIcon } from "../widgets/classicon.js";
import { lanesSvg } from "../widgets/lanes.js";
import { checkView } from "./startcheck.js";
import { randomView } from "./startrandom.js";
import { benchTile, labEditor, labView, onWorkcells, startLab } from "./startlab.js";
import { haveView, leaveAnswer, planView, showWhatIf } from "./startanswer.js";
import { onWorkChange } from "../../../lib/work/expfile.js";
import type { ListExperiment } from "../../../lib/work/explist.js";
import { startList } from "../work/listpane.js";
import { setWorkSource } from "../../../lib/work/expfile.js";
import { showView } from "./router.js";
import { closeSheet, openSheet } from "./sheets.js";
import { declaredLab } from "./speccol.js";

function go(to: Destination): void {
  if (to.kind === "compare") return showCompare(to.topic);
  if (to.kind === "whatif") return void showWhatIf(to.topic);
  closeSheet();
  showView("lab");
}

/** The experiment a choice sets up, as plate lanes on the right of its row. */
function previewOf(e: ListExperiment): HTMLElement {
  const box = el("span", "q-preview");
  box.append(lanesSvg(e));
  return box;
}

/** A row of the list: its title, the experiment it sets up drawn beside it, and its tip after a pause. */
function row(title: string, tipSays: string, id: string, act: () => void, preview?: ListExperiment): HTMLElement {
  const wrap = el("div", "q-row");
  const b = el("button", "q");
  b.type = "button";
  b.append(el("span", "q-title", title));
  if (preview) b.append(previewOf(preview));
  const tip = el("span", "q-tip", tipSays);
  tip.id = `q-tip-${id}`;
  tip.setAttribute("role", "tooltip");
  b.setAttribute("aria-describedby", tip.id);
  b.addEventListener("click", act);
  wrap.append(b, tip);
  return wrap;
}

/** The clicks, all in the one list: what the lab runs, which one, the work it set up shown back,
 * then what to know about it. `wide` is told when the check needs the room the card takes. */
function questions(wide: (on: boolean) => void): HTMLElement {
  const [title, crumb, list] = [el("h1", "start-title"), el("button", "link start-back"), el("div", "q-list")];
  [crumb.type, title.tabIndex] = ["button", -1];
  let here: At = TOP;
  const show = (at: At, focus = true): void => {
    const lv = levelAt(at);
    between(levelAt(here).view, lv.view);
    [title.textContent, crumb.textContent, crumb.hidden, here] = [lv.heading, lv.crumb, !lv.up, at];
    fill(list, lv, at, show);
    wide(lv.view !== "rows");
    // A list's first row takes focus; any other screen its heading, so it opens at its top.
    if (focus) (lv.view === "rows" ? list.querySelector("button") : title)?.focus();
  };
  crumb.addEventListener("click", () => { const up = levelAt(here).up; if (up) show(up); });
  follow(() => here, show);
  show(TOP, false);
  return column(crumb, title, list);
}

/** The work or the lab changed elsewhere (the Work sheet, the Lab sheet, the card): the check of it
 * on screen is shown as it now is; a new run redraws the answer; Start goes back to the beginning. */
function follow(here: () => At, show: (at: At, focus: boolean) => void): void {
  // Start in the header, and the simlab name, go back to the first question.
  document.addEventListener("click", (e) => (e.target as Element | null)?.closest?.('[data-go="start"]') && show(TOP, false));
  onWorkChange(() => levelAt(here()).view === "work" && show(here(), false));
  onLabChange(() => levelAt(here()).view === "lab" && show(here(), false));
  onRunApplied(() => levelAt(here()).view === "have" && show(here(), false));
}

/** The list's rows, or at the check the work shown back, whose "Close enough" goes on to the questions. */
function fill(list: HTMLElement, lv: Level, at: At, show: (at: At) => void): void {
  list.classList.toggle("q-list-check", lv.view !== "rows");
  if (lv.view === "work") {
    const done = () => show({ ...at, checked: true });
    return list.replaceChildren(at.choice?.setup.kind === "pattern" ? randomView(done) : checkView(done));
  }
  if (lv.view === "lab") return list.replaceChildren(labView(() => show({ ...at, labChecked: true })));
  if (lv.view === "plan") return list.replaceChildren(planView(rowsOf(lv, show)));
  if (lv.view === "have") return list.replaceChildren(haveView(rowsOf(lv, show)));
  list.replaceChildren(...rowsOf(lv, show));
}

const rowsOf = (lv: Level, show: (at: At) => void): HTMLElement[] => lv.rows.map((r) => row(r.title, r.tip, r.id, () => act(r.act, show), r.preview));

/** From one view to another: entering the lab's check starts it from the work's lab when there is
 * none of one's own; leaving an answer stops its study. */
function between(was: Level["view"], now: Level["view"]): void {
  if (now === "lab" && was !== "lab") startLab();
  if ((was === "plan" || was === "have") && was !== now) leaveAnswer();
}

function column(crumb: HTMLElement, title: HTMLElement, list: HTMLElement): HTMLElement {
  const intro = el("div", "start-intro");
  intro.append(crumb, title);
  const col = el("section", "start-questions");
  col.append(intro, list);
  return col;
}

/** A row's click: a question goes where it is answered, a choice sets the week up first. */
function act(a: Act, show: (at: At) => void): void {
  if ("go" in a) return go(a.go);
  if (a.sets) sets(a.sets);
  show(a.to);
}

/** The week becomes what was chosen; experiments already written are kept. */
function sets(c: Choice): void {
  if (c.setup.kind === "list") return startList(c.setup.list);
  setValues({ ...c.setup.values });
  setWorkSource("pattern");
}


interface Card {
  key: HTMLElement;
  title: HTMLElement;
  drawing: HTMLElement;
  more: HTMLElement;
  refusal: HTMLElement;
  /** The lab's editor, open from "Edit this lab". */
  editor: HTMLElement;
}

/** What each icon in the drawing is, and how many. */
function keyRow(k: KeyRow): HTMLElement {
  const row = el("span", "start-key-row");
  row.append(classIcon(k.id), el("span", "", k.name), el("span", "muted-text", `× ${k.count}`));
  return row;
}

function paintLab(c: Card): void {
  const sketch = labSketch(currentLab());
  c.title.textContent = labSummary(declaredLab()).title;
  c.drawing.replaceChildren(...sketch.benches.map(benchTile));
  if (c.editor.hidden === false) c.editor.replaceChildren(labEditor());
  c.drawing.hidden = sketch.benches.length === 0;
  c.key.replaceChildren(...sketch.key.map(keyRow));
  c.more.textContent = moreText(sketch.more);
}

function actionButton(text: string, cls: string, act: () => void): HTMLButtonElement {
  const b = el("button", cls, text);
  b.type = "button";
  b.addEventListener("click", act);
  return b;
}

function card(): [HTMLElement, Card] {
  const box = el("aside", "start-card");
  box.setAttribute("aria-label", "Your lab");
  const head = el("div", "start-card-head");
  const c: Card = { key: el("div", "start-key"), title: el("span", "muted-text"), drawing: el("div", "start-benches"), more: el("p", "start-more"), refusal: el("p", "start-refusal"), editor: el("div", "start-editor") };
  [c.refusal.id, c.editor.hidden] = ["start-refusal", true];
  c.refusal.hidden = true;
  head.append(el("h2", "start-card-title", "Your lab"), c.title);
  const acts = el("div", "page-actions");
  acts.append(actionButton("Open this lab", "btn btn-primary", () => go({ kind: "lab" })), editToggle(c), actionButton("Import a lab", "btn", () => openSheet("importlab")));
  box.append(head, c.drawing, c.key, c.more, c.editor, c.refusal, acts);
  return [box, c];
}

/** "Edit this lab": the lab's editor in the card (startlab.ts), and "Done" to close it. */
function editToggle(c: Card): HTMLButtonElement {
  const b = actionButton("Edit this lab", "btn", () => {
    c.editor.hidden = !c.editor.hidden;
    c.editor.replaceChildren(...(c.editor.hidden ? [] : [labEditor()]));
    b.textContent = c.editor.hidden ? "Edit this lab" : "Done";
  });
  return b;
}

/** Build the Start view into `host` and keep its card on the lab and run on screen. */
export function mountStart(host: HTMLElement): void {
  onWorkcells(openExactLab);
  const [box, c] = card();
  host.replaceChildren(questions((on) => (box.hidden = on)), box);
  paintLab(c);
  onLabChange(() => paintLab(c));
  // Why a run was refused is painted by week.ts with "This week" (#start-refusal).
  onRunApplied(() => paintLab(c));
}
