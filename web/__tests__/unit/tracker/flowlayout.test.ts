// The union graph over an experiment's dots is CYCLIC — a dot returns to storage
// and revisits incubators across steps — so layering must not assume a DAG. The
// topological version silently laid out zero nodes for a real 20-sample
// experiment; these tests are the floor that catches that class of loss.
import { describe, it, expect } from "vitest";
import { build, calcLayers, graphOf } from "../../../apps/tracker/flowlayout.js";
import type { Outcome } from "../../../lib/types.js";

function exp(...dots: number[][]): Outcome {
  return { path: { dots: dots.map((steps) => ({ steps })) } } as unknown as Outcome;
}

// One dot's real shape: storage -> liquid -> incubator -> measure -> storage.
const CYCLE = exp([0, 4, 7, 9, 0]);

describe("flow layering", () => {
  it("layers every node of a cyclic path at its earliest position", () => {
    const layers = calcLayers(CYCLE);
    const dropped = [...graphOf(CYCLE).allNodes].filter((n) => !layers.has(n));
    expect(dropped, `nodes with no layer: ${dropped.join(", ")}`).toEqual([]);
    expect(layers.get(0)).toBe(0); // storage stays at the top
    expect(layers.get(9)).toBe(3);
  });

  it("holds up when many dots share nodes at different depths", () => {
    // Every node here has an incoming edge, so Kahn's queue starts empty.
    const many = exp([0, 4, 7, 9, 0], [0, 4, 8, 9, 0], [0, 5, 7, 4, 9, 0]);
    const { nodes } = build(many, 240, 400);
    expect(nodes).toHaveLength(graphOf(many).allNodes.size);
    expect(new Set(nodes.map((n) => n.y)).size).toBeGreaterThan(1);
  });

  it("packs occupied layers into consecutive rows, leaving no blank band", () => {
    // Node 4 revisited at index 3 leaves index 3 unclaimed; rows must still be
    // evenly spaced.
    const { nodes } = build(exp([0, 4, 7, 4, 9]), 240, 400);
    const ys = [...new Set(nodes.map((n) => n.y))].sort((a, b) => a - b);
    const gaps = new Set(ys.slice(1).map((y, i) => y - ys[i]));
    expect(gaps.size).toBe(1);
  });
});
