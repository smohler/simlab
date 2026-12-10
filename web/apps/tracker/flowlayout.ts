// Layer assignment and vertical sizing for the tracker flow diagram.
//
// Moved out of flowdiagram.ts, which was 277 lines against the 250 limit. Split
// on the seam that was already there: everything here is pure geometry over the
// experiment's step lists, everything left there touches a canvas context. The
// move was behavior-preserving.
import type { Outcome } from "../../lib/types.js";

export interface GraphNode {
  id: number;
  x: number;
  y: number;
}

export const PAD = 24;
export const STEP_MAX = 60;
export const STEP_MIN = 20;

export function graphOf(exp: Outcome): { allNodes: Set<number>; edges: Set<string> } {
  const edges = new Set<string>();
  const allNodes = new Set<number>();
  for (const dot of exp.path.dots) {
    for (let i = 0; i < dot.steps.length; i++) {
      allNodes.add(dot.steps[i]);
      if (i < dot.steps.length - 1) {
        edges.add(`${dot.steps[i]}-${dot.steps[i + 1]}`);
      }
    }
  }
  return { allNodes, edges };
}

// A node's layer is the EARLIEST position it occupies on any dot's path, read
// straight off the step lists. This used to be Kahn's algorithm over the union
// graph, which assumed a DAG that does not exist: a dot returns to storage and
// revisits an incubator across steps, so the union graph is cyclic. With no
// in-degree-zero node the queue starts empty and the layer map comes back EMPTY
// — zero nodes laid out, a blank diagram at samples 20+, and even at the default
// 2-3 samples only 8 of 14 nodes survived (the rest sat on a cycle and vanished
// with no error). Positional layering cannot drop a node: every step index is a
// layer, and a revisit just draws an edge back up the column.
export function calcLayers(exp: Outcome): Map<number, number> {
  const layers = new Map<number, number>();
  for (const dot of exp.path.dots) {
    dot.steps.forEach((node, i) => {
      const seen = layers.get(node);
      if (seen === undefined || i < seen) layers.set(node, i);
    });
  }
  return layers;
}

function groupByLayer(layers: Map<number, number>): Map<number, number[]> {
  const groups = new Map<number, number[]>();
  for (const [n, layer] of layers) {
    if (!groups.has(layer)) groups.set(layer, []);
    groups.get(layer)!.push(n);
  }
  return groups;
}

function stepFor(count: number, h: number): number {
  if (count < 2) return 0;
  const fit = (h - 2 * PAD) / (count - 1);
  return Math.max(STEP_MIN, Math.min(STEP_MAX, fit));
}

// Rows are the OCCUPIED layers in order, not the raw step indices: a revisited
// node leaves its index unclaimed, and multiplying by the raw index would open a
// blank band for every one of them.
function layoutNodes(layers: Map<number, number>, w: number, h: number): GraphNode[] {
  const rows = [...groupByLayer(layers)].sort((a, b) => a[0] - b[0]);
  const stepH = stepFor(rows.length, h);
  const nodes: GraphNode[] = [];
  rows.forEach(([, ids], row) => {
    const y = PAD + row * stepH;
    const spacing = w / (ids.length + 1);
    ids.forEach((id, idx) => nodes.push({ id, x: spacing * (idx + 1), y }));
  });
  return nodes;
}

export function build(
  exp: Outcome,
  w: number,
  h: number,
): { nodes: GraphNode[]; edges: Set<string> } {
  const { edges } = graphOf(exp);
  const nodes = layoutNodes(calcLayers(exp), w, h);
  return { nodes, edges };
}

// Measured off the children, NOT off scrollHeight: scrollHeight is clamped to
// clientHeight from below, so it reports "full" for a half-empty column and the
// diagram always collapsed to its floor.
function roomLeft(container: HTMLElement): number {
  const cs = getComputedStyle(container);
  const pad = (parseFloat(cs.paddingTop) || 0) + (parseFloat(cs.paddingBottom) || 0);
  let used = 0;
  for (const child of container.children) {
    used += child.getBoundingClientRect().height;
  }
  return container.clientHeight - used - pad - PAD;
}

// Height the diagram wants, capped by the room the sidebar's text left over.
// Nothing here scrolls if the experiment is shallow enough to fit. The floor is
// the STEP_MIN layout, not a constant: layoutNodes will not compress past
// STEP_MIN, so a shorter canvas than that clips the last layers off the bottom.
export function fitHeight(exp: Outcome, container: HTMLElement | null): number {
  const hops = Math.max(0, groupByLayer(calcLayers(exp)).size - 1);
  const natural = 2 * PAD + hops * STEP_MAX;
  if (!container) return natural;
  return Math.max(2 * PAD + hops * STEP_MIN, Math.min(natural, roomLeft(container)));
}
