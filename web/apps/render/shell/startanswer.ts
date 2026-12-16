// The Start view's answers: the question the person came with, answered where they asked it. For
// "What lab does this work need?" that is Compare's own lab-size study (apps/analysis/sizeview.ts),
// measured in place on the work and lab now set up: the labs of every size as curves, a lab picked
// to see what it holds and put it on screen. What to ask next follows it.
import { stopStudy } from "../../analysis/client.js";
import { currentBase } from "../../analysis/ranking.js";
import { showSize } from "../../analysis/sizeview.js";
import { el } from "../editor/dom.js";

/** The labs of every size for this work, measured as the study runs, then `next`. */
export function planView(next: HTMLElement[]): HTMLElement {
  const box = el("div", "check");
  const [line, host] = [el("p", "cmp-sub"), el("div", "cmp-body")];
  const measure = (): void => showSize("need", currentBase(), host, (said) => (line.textContent = said), measure);
  measure();
  const rows = el("div", "q-list");
  rows.append(...next);
  box.append(line, host, rows);
  return box;
}

/** Leaving an answer stops a study still measuring, so it never paints where nobody looks. */
export function leaveAnswer(): void {
  stopStudy();
}
