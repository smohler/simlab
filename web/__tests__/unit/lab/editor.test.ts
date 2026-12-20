import { describe, it, expect, beforeEach } from "vitest";
import type { Graph, Layout, NodeTraits, SimOutput } from "../../../lib/types.js";
import { benchAt, bindPointer, nodeAt } from "../../../apps/render/editor/pointer.js";
import { computeLayout } from "../../../apps/render/layout.js";
import type { RenderState } from "../../../apps/render/state.js";
import {
  currentLab, edit, inspect, labDraft, onInspect, onLabChange, readGraphFrom, refusal, select, selection, setLab,
} from "../../../apps/render/editor/store.js";
import { remove, update } from "../../../lib/labmodel.js";

const traits = (capacity: string, duration: string) => ({ capacity, duration }) as unknown as NodeTraits;
const graph: Graph = {
  nodes: [
    { id: 0, bench: 0, traits: traits("storage", "shortduration") },
    { id: 1, bench: 0, traits: traits("singlesample", "longduration") },
    { id: 2, bench: 0, traits: traits("trash", "shortduration") },
  ],
  edges: [],
};

describe("hit testing", () => {
  const layout: Layout = {
    benches: [{ x: 0, y: 0, w: 100, h: 100 }, { x: 120, y: 0, w: 100, h: 100 }],
    pos: new Map([[0, { x: 20, y: 20 }], [1, { x: 50, y: 20 }]]),
  };

  it("takes the nearest node within its radius plus slop, and nothing past it", () => {
    expect(nodeAt(layout, { x: 23, y: 22 }, 5)).toBe(0);
    expect(nodeAt(layout, { x: 47, y: 20 }, 5)).toBe(1);
    expect(nodeAt(layout, { x: 35, y: 20 }, 5)).toBeNull();
  });

  it("finds the bench under a point, and none in the gutter", () => {
    expect(benchAt(layout, { x: 150, y: 50 })).toBe(1);
    expect(benchAt(layout, { x: 110, y: 50 })).toBeNull();
  });
});

describe("the store", () => {
  beforeEach(() => {
    setLab(null);
    readGraphFrom(() => graph);
  });

  it("tells the Lab sheet when an instrument is clicked, and only then", () => {
    const asked: unknown[] = [];
    onInspect((ref) => asked.push(ref));
    select({ bench: 0, index: 0 });
    inspect({ bench: 0, index: 1 });
    expect(asked).toEqual([{ bench: 0, index: 1 }]);
    expect(selection()).toEqual({ bench: 0, index: 1 });
  });

  it("looks at the random layout as a lab without declaring one", () => {
    select({ bench: 0, index: 1 });
    expect(currentLab()!.bench[0].instruments[1].name).toBe("Incubator / reader 1");
    expect(labDraft()).toBeNull();
  });

  it("declares the lab on the first edit, and re-runs for it", () => {
    let runs = 0;
    onLabChange(() => runs++);
    edit((l) => update(l, { bench: 0, index: 0 }, { name: "Hotel" }));
    expect(labDraft()!.bench[0].instruments[0].name).toBe("Hotel");
    expect(selection()).toEqual({ bench: 0, index: 0 });
    expect(runs).toBe(1);
  });

  it("a refused edit changes nothing but the message", () => {
    edit((l) => remove(l, { bench: 0, index: 0 }));
    expect(labDraft()).toBeNull();
    expect(refusal()).toContain("Storage");
    select(null);
    expect(refusal()).toBeNull();
  });
});

// Past four benches the canvas draws one bench at a time (a drill-in, layout.ts): the editor
// must still inspect the instrument clicked there, and a drop there lands on THAT bench, not on
// bench 0, whose index the drill-in's single rect has.
describe("the editor in a drill-in", () => {
  const six: Graph = {
    nodes: [...Array(12).keys()].map((id) => ({ id, bench: Math.floor(id / 2), traits: id % 2 ? traits("singlesample", "longduration") : traits("storage", "shortduration") })),
    edges: [],
  };
  const state: RenderState = {
    simData: { graph: six, results: {} as SimOutput["results"] }, layout: computeLayout(six, 1000, 600, 4),
    simTime: 0, speed: 10, playing: false, lastFrame: 0, viewMode: "2d", nodeR: 7, dotR: 4, owner: "local", focus: 4,
  };
  const canvas = document.createElement("canvas");
  canvas.setPointerCapture = () => {};
  const at = (type: string, p: { x: number; y: number }): void => {
    const e = new PointerEvent(type, { bubbles: true });
    Object.defineProperty(e, "offsetX", { value: p.x });
    Object.defineProperty(e, "offsetY", { value: p.y });
    canvas.dispatchEvent(e);
  };

  beforeEach(() => {
    setLab(null);
    readGraphFrom(() => six);
  });

  it("inspects the instrument clicked, on the bench drilled into", () => {
    bindPointer(state, canvas);
    const p = state.layout!.pos.get(9)!;
    at("pointerdown", p);
    at("pointerup", p);
    expect(selection()).toEqual({ bench: 4, index: 1 });
  });

  it("keeps an instrument dropped inside the drilled-into bench on that bench", () => {
    const p = state.layout!.pos.get(8)!;
    at("pointerdown", p);
    at("pointermove", { x: p.x + 40, y: p.y + 40 });
    at("pointerup", { x: p.x + 40, y: p.y + 40 });
    const lab = currentLab()!;
    expect(lab.bench.map((b) => b.instruments.length)).toEqual([2, 2, 2, 2, 2, 2]);
  });
});
