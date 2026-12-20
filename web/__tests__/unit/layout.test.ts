import { describe, it, expect } from "vitest";
import { benchRects, computeLayout, facilityMode, gridDims } from "../../apps/render/layout.js";
import { pathRuns } from "../../utils/canvas.js";
import type { Graph, NodeTraits } from "../../lib/types.js";

describe("bench layout", () => {
  it("covers every bench at any count", () => {
    for (const n of [1, 5, 10, 18, 100]) {
      const [cols, rows] = gridDims(n, 2.5);
      expect(cols * rows).toBeGreaterThanOrEqual(n);
    }
  });

  // The squish case: 10 benches in a wide-flat 1241x390 area were ~3.3:1 with
  // the blind ceil(sqrt) grid.
  it("keeps benches near square in a wide area", () => {
    const rects = benchRects(10, 1241, 390);
    expect(rects).toHaveLength(10);
    expect(rects[0].w / rects[0].h).toBeLessThan(2);
  });
});

// Past four benches (DETAIL_MAX_BENCHES) the canvas draws no facility in the overview (the tiles are DOM), and
// one bench, alone and full-size, when it is drilled into.
describe("what the 2D canvas lays out", () => {
  const traits = { capacity: "singlesample", duration: "shortduration" } as NodeTraits;
  const graph = (benches: number): Graph => ({
    nodes: [...Array(benches * 5).keys()].map((id) => ({ id, bench: Math.floor(id / 5), traits })),
    edges: [],
  });

  it("draws every bench in detail up to the threshold, and the overview past it", () => {
    expect(facilityMode(graph(4), null)).toBe("all");
    expect(facilityMode(graph(4), 2)).toBe("all");
    expect(facilityMode(graph(5), null)).toBe("overview");
    expect(facilityMode(graph(5), 3)).toBe("bench");
    // A bench the run no longer has is no drill-in.
    expect(facilityMode(graph(5), 9)).toBe("overview");
    const all = computeLayout(graph(4), 1000, 600);
    expect([all.benches.length, all.pos.size, all.benchIds]).toEqual([4, 20, undefined]);
    const over = computeLayout(graph(20), 1000, 600);
    expect([over.benches.length, over.pos.size]).toEqual([0, 0]);
  });

  it("lays out a drilled-into bench alone, its instruments only, across the whole area", () => {
    const one = computeLayout(graph(20), 1000, 600, 7);
    expect(one.benches).toEqual(benchRects(1, 1000, 600));
    expect(one.benchIds).toEqual([7]);
    expect([...one.pos.keys()]).toEqual([35, 36, 37, 38, 39]);
    // Round a ring, so no instrument sits on the line between two others: all five distinct,
    // the first at the top centre, all inside the bench.
    const pts = [...one.pos.values()];
    const r = one.benches[0];
    expect(new Set(pts.map((p) => `${p.x.toFixed(1)},${p.y.toFixed(1)}`)).size).toBe(5);
    expect(pts[0].x).toBeCloseTo(r.x + r.w / 2);
    expect(pts.every((p) => p.x > r.x && p.x < r.x + r.w && p.y > r.y && p.y < r.y + r.h)).toBe(true);
  });

  // Clockwise from the top in the order a plate meets them: storage, the four processing classes,
  // trash. Declared here in the reverse order, so the ring's order is its own.
  it("goes round a drilled-into bench from storage, through the processing classes, to trash", () => {
    const t = (capacity: string, duration = "shortduration") => ({ capacity, duration }) as NodeTraits;
    const kinds = [t("trash"), t("singlesample", "longduration"), t("multisample", "longduration"), t("multisample"), t("singlesample"), t("storage")];
    const lab: Graph = { nodes: [...kinds, ...Array(4).fill(t("storage"))].map((traits, id) => ({ id, bench: id < 6 ? 0 : id - 5, traits })), edges: [] };
    const pos = computeLayout(lab, 1000, 600, 0).pos;
    const angle = (id: number) => (Math.atan2(pos.get(id)!.y - 300, pos.get(id)!.x - 500) + Math.PI * 2.5) % (Math.PI * 2);
    const round = [0, 1, 2, 3, 4, 5].sort((a, b) => angle(a) - angle(b));
    expect(round).toEqual([5, 4, 3, 2, 1, 0]);
  });

  it("breaks a drawn walk where it leaves the bench on screen, never joining across", () => {
    const pos = new Map([[1, { x: 0, y: 0 }], [2, { x: 1, y: 0 }], [5, { x: 2, y: 0 }]]);
    expect(pathRuns([1, 2, 9, 5], pos)).toEqual([[{ x: 0, y: 0 }, { x: 1, y: 0 }], [{ x: 2, y: 0 }]]);
    expect(pathRuns([1, 2, 5], pos)).toHaveLength(1);
    expect(pathRuns([9, 8], pos)).toEqual([]);
  });
});
