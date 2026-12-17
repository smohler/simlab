// A Start answer's curve (apps/render/widgets/curve.ts): the measured points to pick by click or
// arrow key, a what-if's curve dashed over them, and names that never crowd each other.
import { describe, expect, it, vi } from "vitest";
import { curveChart, type CurveSpec } from "../../../apps/render/widgets/curve.js";

const spec = (n: number, extra: Partial<CurveSpec> = {}): CurveSpec => ({
  label: "Time to result against instruments", x: "Instruments", y: "Hours",
  now: { xs: Array.from({ length: n }, (_, i) => i + 2), ys: Array.from({ length: n }, (_, i) => 10 / (i + 1)) }, ...extra,
});

describe("an answer's curve", () => {
  it("draws the points as dots while they stand apart, and the picked one larger", () => {
    const svg = curveChart(spec(5, { picked: 2 }));
    expect(svg.querySelectorAll(".answer-pt").length).toBe(5);
    expect(svg.querySelector(".answer-pt-on")?.getAttribute("r")).toBe("7");
    expect(svg.querySelector(".answer-then")).toBeNull();
  });

  it("past a crowd draws only the picked and the named points, the rest still picked on the line", () => {
    const pick = vi.fn();
    const svg = curveChart(spec(90, { picked: 40, marks: new Map([[0, "1 of each"]]), pick }));
    expect(svg.querySelectorAll(".answer-pt").length).toBe(2);
    (svg.querySelectorAll(".answer-pt-hit")[10] as SVGElement).dispatchEvent(new MouseEvent("click"));
    expect(pick).toHaveBeenCalledWith(10);
  });

  it("draws a floor under it, named at its end", () => {
    const svg = curveChart(spec(3, { floor: { xs: [2, 3, 4], ys: [1, 1, 1] }, floorName: "waiting for people" }));
    expect(svg.querySelector(".answer-floor")?.getAttribute("points")?.split(" ").length).toBe(3);
    expect([...svg.querySelectorAll("text.answer-name")].map((t) => t.textContent)).toContain("waiting for people");
  });

  it("dashes a what-if's curve over it", () => {
    const svg = curveChart(spec(4, { then: { xs: [2, 3, 4], ys: [20, 12, 8] } }));
    expect(svg.querySelector(".answer-then")?.getAttribute("points")?.split(" ").length).toBe(3);
  });

  it("names the picked point first and leaves out a name that would crowd it", () => {
    const names = (s: SVGSVGElement) => [...s.querySelectorAll("text.answer-name")].map((t) => t.textContent).filter((t) => t !== "Instruments" && t !== "Hours");
    expect(names(curveChart(spec(40, { picked: 1, marks: new Map([[0, "1 of each"], [1, "+ incubator"], [39, "short of nothing"]]) })))).toEqual(["+ incubator", "short of nothing"]);
    const ends = curveChart(spec(5, { marks: new Map([[0, "1 of each"], [2, "middle"], [4, "you"]]) }));
    expect(names(ends)).toEqual(["1 of each", "middle", "you"]);
    // At either end a name reads inwards, never cut off by the edge.
    expect([...ends.querySelectorAll("text.answer-name")].filter((t) => !["Instruments", "Hours"].includes(t.textContent!)).map((t) => t.getAttribute("text-anchor"))).toEqual(["start", "middle", "end"]);
  });

  it("is a slider to the keyboard: left and right pick the point before and after, never past the ends", () => {
    const pick = vi.fn();
    const svg = curveChart(spec(3, { picked: 0, pick, says: (i) => `point ${i}` }));
    expect([svg.getAttribute("role"), svg.getAttribute("aria-valuetext"), svg.getAttribute("tabindex")]).toEqual(["slider", "point 0", "0"]);
    svg.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight" }));
    svg.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowLeft" }));
    expect(pick.mock.calls).toEqual([[1], [0]]);
    expect(curveChart(spec(3)).getAttribute("role")).toBe("img");
  });
});
