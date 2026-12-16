import { describe, it, expect, beforeEach } from "vitest";
import type { Graph, NodeTraits, SimOutput } from "../../../lib/types.js";
import { bindPointer } from "../../../apps/render/editor/pointer.js";
import { computeLayout } from "../../../apps/render/layout.js";
import type { RenderState } from "../../../apps/render/state.js";
import { labScale } from "../../../apps/render/state.js";
import { currentLab, readGraphFrom, setLab } from "../../../apps/render/editor/store.js";
import { benchOf, builtBenches, nodeIdOf, refOf, remove, type Lab } from "../../../lib/labmodel.js";

// A lab whose first bench is a workcell built twice: the file has three benches, the graph four
// (`graph/copies.rs`: Cell 1, Cell 2, Bay, Extra). The canvas counts the graph's.
const lab: Lab = {
  lab: { name: "Cells" },
  transit: {},
  zone: [{ name: "cell", copies: 2 }],
  bench: [
    { name: "Cell", zone: "cell", instruments: [{ name: "Hotel", capacity: "single", duration: "short" }, { name: "Handler", capacity: "multi", duration: "short" }] },
    { name: "Bay", instruments: [{ name: "Reader", capacity: "single", duration: "long" }, { name: "Bin", capacity: "trash" }] },
    { name: "Extra", instruments: [{ name: "Store", capacity: "single", duration: "short" }] },
  ],
};

const traits = (capacity: string, duration: string) => ({ capacity, duration }) as unknown as NodeTraits;
const SS = traits("singlesample", "shortduration");
/** `Graph::from_lab`'s numbering: bench by bench, each copy in place. */
const built: Graph = {
  nodes: [
    { id: 0, bench: 0, traits: SS }, { id: 1, bench: 0, traits: traits("multisample", "shortduration") },
    { id: 2, bench: 1, traits: SS }, { id: 3, bench: 1, traits: traits("multisample", "shortduration") },
    { id: 4, bench: 2, traits: traits("singlesample", "longduration") }, { id: 5, bench: 2, traits: traits("trash", "shortduration") },
    { id: 6, bench: 3, traits: SS },
  ],
  edges: [],
};

describe("a built bench is a copy of a bench of the file", () => {
  it("maps each built bench to the file's bench it copies", () => {
    expect([0, 1, 2, 3, 4].map((b) => benchOf(lab, b))).toEqual([0, 0, 1, 2, null]);
    expect(builtBenches(lab)).toBe(4);
    expect(labScale(lab).bpa_num).toBe(4);
  });

  it("agrees with refOf and nodeIdOf", () => {
    expect(refOf(lab, 4)).toEqual({ bench: 1, index: 0 });
    expect(nodeIdOf(lab, { bench: 2, index: 0 })).toBe(6);
  });

  it("drops a zone table no bench is in any more", () => {
    const out = remove(lab, { bench: 0, index: 1 });
    const gone = "lab" in out ? remove(out.lab, { bench: 0, index: 0 }) : out;
    expect("lab" in gone && gone.lab.zone).toBeUndefined();
  });
});

// The canvas's rects are BUILT benches. A drop on one used to move the instrument to the FILE's
// bench of that index: on Extra (built 3) that is no bench at all, on Bay (built 2) it is Extra.
describe("dragging onto a bench of a lab with copies", () => {
  const state: RenderState = {
    simData: { graph: built, results: {} as SimOutput["results"] }, layout: computeLayout(built, 1000, 600),
    simTime: 0, speed: 10, playing: false, lastFrame: 0, viewMode: "2d", nodeR: 7, dotR: 4, owner: "local", focus: null,
  };
  const canvas = document.createElement("canvas");
  canvas.setPointerCapture = () => {};
  const at = (type: string, p: { x: number; y: number }): void => {
    const e = new PointerEvent(type, { bubbles: true });
    Object.defineProperty(e, "offsetX", { value: p.x });
    Object.defineProperty(e, "offsetY", { value: p.y });
    canvas.dispatchEvent(e);
  };
  const drag = (node: number, toBuilt: number): void => {
    const from = state.layout!.pos.get(node)!;
    const r = state.layout!.benches[toBuilt];
    const to = { x: r.x + r.w / 2, y: r.y + r.h - 2 };
    at("pointerdown", from);
    at("pointermove", to);
    at("pointerup", to);
  };
  const names = (): string[][] => currentLab()!.bench.map((b) => b.instruments.map((i) => i.name));

  bindPointer(state, canvas);
  beforeEach(() => {
    setLab(structuredClone(lab));
    readGraphFrom(() => built);
  });

  it("puts the reader on Extra when it is dropped on Extra", () => {
    drag(4, 3);
    expect(names()).toEqual([["Hotel", "Handler"], ["Bin"], ["Store", "Reader"]]);
  });

  it("puts the store on the cell when it is dropped on the cell's second copy", () => {
    drag(6, 1);
    expect(names()).toEqual([["Hotel", "Handler", "Store"], ["Reader", "Bin"]]);
  });
});
