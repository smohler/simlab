import { describe, it, expect } from "vitest";
import { BOX, columns, layoutDag, levels, platesLabel, sideBySide, toneOf, type DagJson } from "../../../lib/work/daglayout.js";

// The approved prototype's "2 plates, 3 rounds" graph, in the shape wasm `sample_dags` returns.
const SPLIT: DagJson = {
  samples: 2, rounds: 3,
  steps: [
    { class: "Single/Short", samples: [0, 1], deps: [] },
    { class: "Single/Long", samples: [0], deps: [0] },
    { class: "Single/Long", samples: [1], deps: [0] },
    { class: "Multi/Long", samples: [0], deps: [1, 2] },
    { class: "Multi/Long", samples: [1], deps: [1, 2] },
    { class: "Multi/Long", samples: [0, 1], deps: [3, 4] },
    { class: "Single/Long", samples: [0, 1], deps: [5] },
    { class: "Single/Short", samples: [0, 1], deps: [6] },
  ],
};

// "3 plates, 4 rounds, two run side by side": two different rounds share column 1.
const SIDE: DagJson = {
  samples: 3, rounds: 4,
  steps: [
    { class: "Single/Short", samples: [0, 1, 2], deps: [] },
    { class: "Multi/Short", samples: [0, 1, 2], deps: [0] },
    { class: "Multi/Long", samples: [0, 1, 2], deps: [0] },
    { class: "Multi/Long", samples: [0, 1, 2], deps: [1, 2] },
    { class: "Single/Long", samples: [0, 1, 2], deps: [3] },
    { class: "Single/Short", samples: [0, 1, 2], deps: [4] },
  ],
};

describe("dependency-graph layout", () => {
  it("puts each step one column right of the deepest step it waits for", () => {
    const lvl = levels(SPLIT.steps);
    expect(lvl).toEqual([0, 1, 1, 2, 2, 3, 4, 5]);
    expect(columns(lvl)).toEqual([[0], [1, 2], [3, 4], [5], [6], [7]]);
  });

  it("labels plates as the prototype does: all, or 1-based joined", () => {
    expect(platesLabel([0, 1], 2)).toBe("all");
    expect(platesLabel([0, 2], 3)).toBe("1+3");
    expect(platesLabel([1], 3)).toBe("2");
  });

  it("tones each box by class, and refuses a class the engine never names", () => {
    expect(toneOf("Multi/Long")).toBe("ml");
    expect(toneOf("Trash")).toBe("tr");
    expect(() => toneOf("Liquid")).toThrow(/unknown instrument class "Liquid"/);
  });

  it("titles, sizes and wires the prototype's split graph", () => {
    const d = layoutDag(SPLIT);
    expect(d.title).toBe("2 plates, 3 rounds");
    expect(d.sub).toBe("8 steps, up to 2 at once");
    expect(d.h).toBe(2 * BOX.ry - (BOX.ry - BOX.h));
    expect(d.w).toBe(5 * BOX.cx + BOX.w);
    expect(d.edges).toHaveLength(10);
    // A lone box sits centred against a stacked pair; the pair stacks one row pitch apart.
    expect(d.boxes[0].y).toBe(BOX.ry / 2);
    expect(d.boxes[2].y - d.boxes[1].y).toBe(BOX.ry);
    expect(d.boxes[1]).toMatchObject({ x: BOX.cx, tone: "sl", label: "1", title: "Single/Long, plate 1" });
    expect(d.edges[0]).toBe(`M${BOX.w} ${BOX.ry / 2 + BOX.h / 2} C${(BOX.w + BOX.cx) / 2} ${BOX.ry / 2 + BOX.h / 2} ${(BOX.w + BOX.cx) / 2} ${BOX.h / 2} ${BOX.cx} ${BOX.h / 2}`);
  });

  it("says when rounds run side by side, and not when one round splits across plates", () => {
    expect(sideBySide(SPLIT.steps, columns(levels(SPLIT.steps)))).toBe(1);
    expect(layoutDag(SIDE).title).toBe("3 plates, 4 rounds, two run side by side");
  });

  it("counts rounds of one class on the same steps by how often a plate recurs", () => {
    const step = (p: number) => ({ class: "Multi/Short", samples: [p], deps: [0] });
    const three: DagJson = { samples: 2, rounds: 3, steps: [
      { class: "Single/Short", samples: [0, 1], deps: [] }, step(0), step(1), step(0), step(1), step(0), step(1),
    ] };
    expect(layoutDag(three).title).toBe("2 plates, 3 rounds, three run side by side");
  });

  it("draws the fixed workload's chain one at a time, its processing step classed like any other", () => {
    const chain: DagJson = { samples: 1, rounds: 1, steps: [
      { class: "Single/Short", samples: [0], deps: [] }, { class: "Multi/Short", samples: [0], deps: [0] },
      { class: "Single/Long", samples: [0], deps: [1] }, { class: "Single/Short", samples: [0], deps: [2] },
    ] };
    const d = layoutDag(chain);
    expect([d.title, d.sub]).toEqual(["1 plate, 1 round", "4 steps, one at a time"]);
    expect(d.boxes[1]).toMatchObject({ tone: "ms", title: "Multi/Short, every plate" });
  });
});
