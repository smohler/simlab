// Geometry and node positioning logic
import type { Graph, Layout, Node, NodeTraits, Pt, Rect } from "../../lib/types.js";
import { DESIGN } from "../../lib/design-tokens.js";
import { classIdOf } from "../../lib/icons.js";
import type { ClassId } from "../../lib/labsheet/classes.js";

const MARGIN = 48;
const GAP = 24;

export function traitsEqual(a: NodeTraits, b: NodeTraits): boolean {
  return a.capacity === b.capacity && a.duration === b.duration;
}

// Pick a column count so benches stay near-square in the available area, instead
// of a blind ceil(sqrt) that packs a wide-flat area into a near-square grid and
// squishes every bench. cols ≈ sqrt(n · areaAspect); areaAspect = w/h.
export function gridDims(n: number, areaAspect = 1): [number, number] {
  const cols = Math.min(n, Math.max(1, Math.round(Math.sqrt(n * areaAspect))));
  const rows = Math.ceil(n / cols);
  return [cols, rows];
}

export function benchRects(n: number, w: number, h: number): Rect[] {
  const inner = { w: w - 2 * MARGIN, h: h - 2 * MARGIN };
  const [cols, rows] = gridDims(n, inner.w / inner.h);
  const tw = (w - 2 * MARGIN - (cols - 1) * GAP) / cols;
  const th = (h - 2 * MARGIN - (rows - 1) * GAP) / rows;
  const rects: Rect[] = [];
  for (let i = 0; i < n; i++) {
    const c = i % cols;
    const r = Math.floor(i / cols);
    rects.push({
      x: MARGIN + c * (tw + GAP),
      y: MARGIN + r * (th + GAP),
      w: tw,
      h: th,
    });
  }
  return rects;
}

function getUniqueTraits(nodes: Node[]): NodeTraits[] {
  const uniqueTraits: NodeTraits[] = [];
  for (const node of nodes) {
    if (!uniqueTraits.some((t) => traitsEqual(t, node.traits))) {
      uniqueTraits.push(node.traits);
    }
  }
  return uniqueTraits;
}

function placeNodesInRow(
  group: Node[],
  rect: Rect,
  rowY: number,
  pos: Map<number, Pt>,
) {
  for (let ni = 0; ni < group.length; ni++) {
    const nodeX = rect.x + ((ni + 1) * rect.w) / (group.length + 1);
    pos.set(group[ni].id, { x: nodeX, y: rowY });
  }
}

function placeNodes(nodes: Node[], benches: Rect[]): Map<number, Pt> {
  const pos = new Map<number, Pt>();
  const uniqueTraits = getUniqueTraits(nodes);

  for (let t = 0; t < benches.length; t++) {
    const rect = benches[t];
    for (let ki = 0; ki < uniqueTraits.length; ki++) {
      const targetTraits = uniqueTraits[ki];
      const group = nodes.filter(
        (n) => n.bench === t && traitsEqual(n.traits, targetTraits),
      );
      const rowY = rect.y + ((ki + 0.5) * rect.h) / uniqueTraits.length;
      placeNodesInRow(group, rect, rowY, pos);
    }
  }
  return pos;
}

/** `maxR` caps the radius: the token size across a whole lab, larger for one bench drilled into. */
export function scaleNodes(
  benches: Rect[],
  nodesPerBench: number,
  maxR = DESIGN.canvas.nodeRadius,
): { nodeR: number; dotR: number } {
  if (benches.length === 0) return { nodeR: 5, dotR: 3 };
  const row = Math.ceil(nodesPerBench / 4);
  const space = benches[0].w / (row + 1);
  const nodeR = Math.max(2, Math.min(maxR, space / 3));
  const dotR = Math.max(1.5, Math.min(nodeR * 0.4, DESIGN.canvas.focusDotRadius));
  return { nodeR, dotR };
}

// Up to this many benches the canvas draws every bench in detail, plates and paths included, as
// it always has: four benches still leave each one room for its rows of instruments and the
// lines between them. Past it the Lab view shows the bench OVERVIEW instead (a grid of compact
// tiles, apps/render/shell/benchgrid.ts) and the detail is one bench at a time, drilled into.
const DETAIL_MAX_BENCHES = 4;

function benchCount(graph: Graph): number {
  return graph.nodes.length ? Math.max(...graph.nodes.map((n) => n.bench)) + 1 : 0;
}

/** What the 2D canvas draws: every bench in detail, the overview (no facility on the canvas,
 * the tiles are DOM), or one bench drilled into. */
export type FacilityMode = "all" | "overview" | "bench";

export function facilityMode(graph: Graph, focus: number | null | undefined): FacilityMode {
  if (benchCount(graph) <= DETAIL_MAX_BENCHES) return "all";
  return focus !== null && focus !== undefined && focus < benchCount(graph) ? "bench" : "overview";
}

const OVERVIEW: () => Layout = () => ({ benches: [], pos: new Map() });

/** Storage first, then the four processing classes, and trash last, the order a plate meets them
 * (shell/benchgrid.ts orders marks so too). */
const RING_ORDER: readonly ClassId[] = ["st", "ss", "ms", "ml", "sl", "tr"];
const ringRank = (t: NodeTraits): number => RING_ORDER.indexOf(classIdOf(t));

// A drilled-into bench's instruments go round an ellipse, not into the whole-lab rows: one bench
// has about one instrument per class, so the rows collapsed into a single column and every path
// between two instruments ran straight through the ones between them. On a ring each hop is
// its own chord. Clockwise from the top, in the order a plate meets them.
function placeRing(nodes: Node[], rect: Rect): Map<number, Pt> {
  const ring = [...nodes].sort((a, b) => ringRank(a.traits) - ringRank(b.traits) || a.id - b.id);
  const [cx, cy] = [rect.x + rect.w / 2, rect.y + rect.h / 2];
  const [rx, ry] = [rect.w * 0.36, rect.h * 0.36];
  const pos = new Map<number, Pt>();
  ring.forEach((n, i) => {
    const a = -Math.PI / 2 + (2 * Math.PI * i) / ring.length;
    pos.set(n.id, ring.length === 1 ? { x: cx, y: cy } : { x: cx + rx * Math.cos(a), y: cy + ry * Math.sin(a) });
  });
  return pos;
}

export function computeLayout(graph: Graph, w: number, h: number, focus: number | null = null): Layout {
  const mode = facilityMode(graph, focus);
  if (mode === "overview") return OVERVIEW();
  if (mode === "bench") {
    const benches = benchRects(1, w, h);
    const pos = placeRing(graph.nodes.filter((n) => n.bench === focus), benches[0]);
    return { benches, pos, benchIds: [focus as number] };
  }
  const benches = benchRects(benchCount(graph), w, h);
  return { benches, pos: placeNodes(graph.nodes, benches) };
}
