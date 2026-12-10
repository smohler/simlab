import { it, expect, vi, beforeEach } from "vitest";
import { mountCanvas } from "../../../apps/tracker/panel.js";
import { fitHeight } from "../../../apps/tracker/flowdiagram.js";
import { fitBacking } from "../../../utils/canvas.js";
import type { Outcome, SimOutput } from "../../../lib/types.js";

// #13: the flow diagram's backing store was its CSS size, so a high-density screen upscaled it
// and it looked grainy. It is now the CSS size times devicePixelRatio, with the context scaled
// back so the drawing stays in CSS pixels, as the main canvas does.
const exp = { path: { dots: [{ steps: [0, 1, 2], arrivals: [0, 10, 20], departures: [5, 15, 25] }] } } as unknown as Outcome;
const data = { graph: { nodes: [], edges: [] } } as unknown as SimOutput;

// Any method the drawing calls is a spy; the one under test is setTransform.
let ctx: Record<string, ReturnType<typeof vi.fn>>;
beforeEach(() => {
  ctx = {};
  const fake = new Proxy(ctx, { get: (t, k: string) => (t[k] ??= vi.fn()), set: () => true });
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(fake as unknown as RenderingContext);
});

// happy-dom has no layout, so the column's width is stated outright. It stands alone, so the
// diagram takes its natural height (fitHeight with no container).
function column(width: number): HTMLElement {
  const host = document.createElement("div");
  Object.defineProperty(host, "clientWidth", { value: width });
  return host;
}

it("gives the flow diagram a store of twice its CSS size at DPR 2, drawn in CSS pixels", () => {
  const h = fitHeight(exp, null);
  const canvas = mountCanvas(column(240), exp, data, 0, 2);
  expect([canvas.width, canvas.height]).toEqual([480, 2 * h]);
  expect([canvas.style.width, canvas.style.height]).toEqual(["240px", `${h}px`]);
  expect(ctx.setTransform).toHaveBeenCalledWith(2, 0, 0, 2, 0, 0);
});

it("keeps the store at the CSS size at DPR 1", () => {
  const canvas = mountCanvas(column(240), exp, data, 0, 1);
  expect(canvas.width).toBe(240);
  expect(ctx.setTransform).toHaveBeenCalledWith(1, 0, 0, 1, 0, 0);
});

it("rounds a fractional density to whole device pixels and never compounds the scale", () => {
  const c = document.createElement("canvas");
  fitBacking(c, 101, 50, 1.5);
  fitBacking(c, 101, 50, 1.5);
  expect([c.width, c.height]).toEqual([152, 75]);
  expect(ctx.setTransform).toHaveBeenLastCalledWith(1.5, 0, 0, 1.5, 0, 0);
  expect(ctx.scale).toBeUndefined();
});
