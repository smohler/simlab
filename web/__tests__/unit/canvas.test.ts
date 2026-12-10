import { it, expect, afterEach } from "vitest";
import { relayout } from "../../apps/render/canvas.js";
import type { RenderState } from "../../apps/render/state.js";
import type { Graph, NodeTraits, SimOutput } from "../../lib/types.js";

// S-177. The half of the bug happy-dom CAN see: a resize that sizes the canvas without
// recomputing the layout leaves the benches laid out for the previous height. The other half
// — that the canvas element's own bottom lands on the fold — needs real layout and is
// measured in a browser (S-178), because happy-dom returns 0 from getBoundingClientRect.
const graph: Graph = {
  nodes: [0, 1, 2, 3].map((bench) => ({
    id: bench,
    bench,
    traits: { capacity: "singlesample", duration: "shortduration" } as NodeTraits,
  })),
  edges: [],
};

// The canvas is sized off the Lab view's stage; happy-dom has no layout, so the stage's
// client size is stated here the way the browser would report it.
function setStage(h: number): void {
  let el = document.getElementById("stage");
  if (!el) el = document.body.appendChild(Object.assign(document.createElement("div"), { id: "stage" }));
  Object.defineProperty(el, "clientWidth", { value: 1000, configurable: true });
  Object.defineProperty(el, "clientHeight", { value: h, configurable: true });
}

afterEach(() => document.getElementById("stage")?.remove());

it("relayout moves the bottom bench up by exactly what the stage shrank", () => {
  const s: RenderState = {
    simData: { graph, results: {} as SimOutput["results"] },
    layout: null, simTime: 0, speed: 10, playing: false,
    lastFrame: 0, viewMode: "2d", nodeR: 8, dotR: 3, owner: "local",
  };
  setStage(600);
  relayout(s);
  const before = s.layout!.benches.at(-1)!;
  setStage(482);
  relayout(s);
  const after = s.layout!.benches.at(-1)!;

  // Same grid (4 benches, same width), so the shrink lands entirely on the rows.
  expect(before.y + before.h - (after.y + after.h)).toBe(118);
});
