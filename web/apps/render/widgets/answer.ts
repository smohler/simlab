// The parts both Start answers share (shell/startplan.ts, shell/startanswer.ts): a tile, a figure
// that reads "now → then" while a what-if is asked, the bar naming the what-if with its Clear, and
// the rows that ask one. A what-if asked while the answer's own study still measures waits for it:
// the worker measures one study at a time, and the answer's own comes first.
import type { Base } from "../../../lib/analysis/levers.js";
import { whatIfJob, whatIfTip, whatIfTitle, type WhatIf } from "../../../lib/week/whatnext.js";
import { stopStudy } from "../../analysis/client.js";
import { el } from "../editor/dom.js";

/** A row of the Start list (shell/start.ts `row`). */
export type RowMaker = (title: string, tip: string, id: string, act: () => void) => HTMLElement;

/** An answer that can be asked a what-if. */
export interface Asking {
  whatIf: WhatIf | null;
  /** Which study is measuring: the answer's own, the what-if's, or none. */
  study: "now" | "then" | null;
  /** A what-if asked while the answer's own study measured. */
  pending: WhatIf | null;
  ui: { bar: HTMLElement };
  repaint(): void;
  /** Measure the what-if's week; `null` is the answer's own. */
  measure(w: WhatIf | null): void;
  /** Drop what a what-if measured. */
  forget(): void;
}

export function tile(label: string, ...body: Node[]): HTMLElement {
  const box = el("section", "answer-tile");
  box.append(el("h2", "answer-label", label), ...body);
  return box;
}

/** `now`, and while a what-if is asked, what it measured ("…" until it has). */
export function figure(a: Asking, now: string, then: string | null, cls = "answer-fig"): HTMLElement {
  const fig = el("span", cls, now);
  if (!a.whatIf) return fig;
  fig.append(el("span", "answer-arrow", " → "), el("span", "answer-fig-then", then ?? (a.study || a.pending ? "…" : "–")));
  return fig;
}

export function whatIfBar(a: Asking): void {
  a.ui.bar.hidden = !a.whatIf;
  if (!a.whatIf) return void a.ui.bar.replaceChildren();
  const clear = el("button", "link", "Clear");
  clear.type = "button";
  clear.addEventListener("click", () => forgetAsk(a));
  a.ui.bar.replaceChildren(el("span", "answer-whatif-name", whatIfTitle(a.whatIf)), clear);
}

export function ask(a: Asking, w: WhatIf): void {
  [a.whatIf, a.pending] = [w, null];
  a.forget();
  if (a.study === "now") a.pending = w;
  else a.measure(w);
  a.repaint();
}

/** The answer's own study ended: a what-if asked meanwhile is measured now. */
export function asked(a: Asking): void {
  const w = a.pending;
  a.pending = null;
  if (w && a.whatIf === w) a.measure(w);
}

function forgetAsk(a: Asking): void {
  [a.whatIf, a.pending] = [null, null];
  if (a.study === "then") {
    stopStudy();
    a.study = null;
  }
  a.forget();
  a.repaint();
}

/** A row for each what-if this lab can be asked. */
export function whatIfRows(a: Asking, b: Base, asks: readonly WhatIf[], row: RowMaker, id: string): HTMLElement[] {
  return asks.filter((w) => whatIfJob(b, w)).map((w, i) => row(whatIfTitle(w), whatIfTip(w), `${id}-${i}`, () => ask(a, w)));
}
