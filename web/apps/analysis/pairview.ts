// The two side-by-side comparisons' panels: each side's title, how it differs, a sketch of the
// benches when the arrangement is what differs, and its four figures. The verdict above and the
// figures are computed in lib/analysis/pairs.ts.
import type { ClassTone, Pair, Side } from "../../lib/analysis/pairs.js";
import { classIcon } from "../render/widgets/classicon.js";
import { el } from "../render/editor/dom.js";

function sketch(benches: ClassTone[][]): HTMLElement {
  const box = el("div", "pair-sketch");
  box.setAttribute("aria-hidden", "true");
  for (const bench of benches) {
    const col = el("div", "pair-bench");
    col.append(...bench.map(classIcon));
    box.append(col);
  }
  return box;
}

function side(s: Side, benches: ClassTone[][] | null): HTMLElement {
  const box = el("section", "pair-side");
  const head = el("div", "pair-head");
  head.append(el("h2", "pair-title", s.title), el("span", "pair-how", s.how));
  box.append(head);
  if (benches) box.append(sketch(benches));
  const figs = el("dl", "pair-figs");
  for (const f of s.figs) {
    const cell = el("div", "pair-fig");
    cell.append(el("dt", "pair-label", f.label), el("dd", "pair-value", f.value));
    figs.append(cell);
  }
  box.append(figs);
  return box;
}

/** Both sides into `host`; `sketches` draws each side's benches (the arrangement only). */
export function paintPair(host: HTMLElement, p: Pair, sketches: [ClassTone[][], ClassTone[][]] | null): void {
  const row = el("div", "pair-row");
  row.append(side(p.sides[0], sketches?.[0] ?? null), side(p.sides[1], sketches?.[1] ?? null));
  host.replaceChildren(row);
}
