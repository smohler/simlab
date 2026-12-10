// "One experiment": the first few experiments of the week the lab runs, as
// the engine itself declares them (WASM `sample_dags`), each laid out by lib/work/daglayout.ts
// and drawn as SVG — an icon per step (its class) labelled with its plates. Redrawn
// when the work, the seed or the lab changes; drawn only while the sheet is open.
import { sample_dags } from "../../../wasm.js";
import { debounce } from "../../../lib/debounce.js";
import { BOX, layoutDag, type DagDrawing, type DagJson } from "../../../lib/work/daglayout.js";
import { ICON_BOX } from "../../../lib/icons.js";
import type { ClassId } from "../../../lib/labsheet/classes.js";
import { ICON_TONE, iconPaths } from "../widgets/classicon.js";
import { onStoreChange } from "../../../lib/settings/store.js";
import { onViewChange } from "../editor/store.js";
import { labJson } from "./filepane.js";
import { collectParams, readSeed } from "../state.js";
import { svgEl } from "./svg.js";

/** How many of the week's experiments to draw. */
const SHOWN = 4;

function figure(d: DagDrawing): HTMLElement {
  const card = document.createElement("div");
  card.className = "dag-card";
  const head = document.createElement("span");
  head.className = "dag-head";
  const name = document.createElement("span");
  name.className = "dag-title";
  name.textContent = d.title;
  head.append(name);
  const scroll = document.createElement("div");
  scroll.className = "dag-scroll";
  scroll.appendChild(drawing(d));
  card.append(head, scroll);
  return card;
}

export function drawing(d: DagDrawing): SVGSVGElement {
  const svg = svgEl("svg", { width: d.w, height: d.h, viewBox: `0 0 ${d.w} ${d.h}`, role: "img", "aria-label": d.aria }, "dag-svg");
  svg.appendChild(svgEl("path", { d: d.edges.join(" ") }, "dag-edge"));
  for (const b of d.boxes) {
    const g = svgEl("g", { transform: `translate(${b.x} ${b.y})` });
    const tip = svgEl("title", {});
    tip.textContent = b.title;
    const icon = svgEl("g", { transform: `scale(${BOX.h / ICON_BOX})` }, ICON_TONE[b.tone as ClassId]);
    icon.append(...iconPaths(b.tone as ClassId));
    const label = svgEl("text", { x: BOX.h + 4, y: BOX.h / 2 }, "dag-label");
    label.textContent = b.label;
    g.append(tip, icon, label);
    svg.appendChild(g);
  }
  return svg;
}

function draw(host: HTMLElement, say: (t: string) => void): void {
  const out = JSON.parse(sample_dags(JSON.stringify(collectParams()), labJson(), BigInt(readSeed()), SHOWN));
  if ("error" in out) return void (say(`These graphs cannot be drawn: ${out.error}`), host.replaceChildren());
  say("");
  const dags = out.dags as DagJson[];
  host.replaceChildren(...dags.map((dag) => figure(layoutDag(dag))));
}

/** The drawings, with a refresh the sheet calls when it opens. */
export function mountGraphs(): [HTMLElement, () => void] {
  const box = document.createElement("div");
  box.className = "dag-list";
  const notice = document.createElement("p");
  notice.className = "sheet-notice";
  const host = document.createElement("div");
  host.className = "dag-list";
  box.append(notice, host);
  const refresh = () => {
    if (!box.isConnected || box.closest("[hidden]")) return;
    draw(host, (t) => (notice.textContent = t));
  };
  const later = debounce(refresh, 150);
  onStoreChange(later);
  onViewChange(later);
  return [box, refresh];
}
