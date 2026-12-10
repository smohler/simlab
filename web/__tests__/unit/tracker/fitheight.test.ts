import { it, expect } from "vitest";
import { fitHeight } from "../../../apps/tracker/flowdiagram.js";
import type { Outcome } from "../../../lib/types.js";

// fitHeight is what stops the flow diagram sitting below the fold: it asks for
// the height the graph wants, then gives back whatever the sidebar's text left
// over. A fixed 280x600 canvas always scrolled.
function exp(steps: number[]): Outcome {
  return { path: { dots: [{ steps }] } } as unknown as Outcome;
}

// happy-dom reports 0 for clientHeight and for every getBoundingClientRect, so the
// column's height and the height its rows already ate are both stated outright.
function host(clientHeight: number, used: number): HTMLElement {
  const el = document.createElement("div");
  Object.defineProperty(el, "clientHeight", { value: clientHeight });
  const rows = document.createElement("div");
  rows.getBoundingClientRect = () => ({ height: used }) as DOMRect;
  el.appendChild(rows);
  return el;
}

const FOUR_LAYERS = [0, 1, 2, 3];
const NATURAL = 2 * 24 + 3 * 60; // PAD*2 + (layers-1)*STEP_MAX

it("flow diagram takes its natural height, never more", () => {
  expect(fitHeight(exp(FOUR_LAYERS), null)).toBe(NATURAL);
  expect(fitHeight(exp(FOUR_LAYERS), host(2000, 100))).toBe(NATURAL);
});

it("flow diagram shrinks to the room the rows above it left", () => {
  // 400 tall, 200 of rows, minus PAD = 176 of usable room.
  expect(fitHeight(exp(FOUR_LAYERS), host(400, 200))).toBe(176);
});

// Below this the layout would draw layers past the bottom edge, because
// layoutNodes refuses to compress a hop under STEP_MIN.
it("flow diagram floors at the STEP_MIN layout rather than clipping", () => {
  expect(fitHeight(exp(FOUR_LAYERS), host(200, 190))).toBe(2 * 24 + 3 * 20);
  expect(fitHeight(exp([0, 1, 2, 3, 4, 5, 6]), host(200, 190))).toBe(2 * 24 + 6 * 20);
});
