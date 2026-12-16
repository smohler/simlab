// The plate-lane drawing (apps/render/widgets/lanes.ts): what the layout says, drawn in SVG with the
// class icons, at its own size and with no style of its own.
import { describe, it, expect } from "vitest";
import { EXAMPLES } from "../../../lib/work/explist.js";
import { MINI, layoutLanes } from "../../../lib/work/lanes.js";
import { lanesSvg } from "../../../apps/render/widgets/lanes.js";

const timeCourse = EXAMPLES[1];

describe("the plate-lane drawing", () => {
  it("draws a line per lane, a plate and an end on each, and an icon of its class at every step", () => {
    const d = layoutLanes(timeCourse, MINI), svg = lanesSvg(timeCourse);
    expect(svg.querySelectorAll(".lane-line")).toHaveLength(d.lanes.length);
    expect(svg.querySelectorAll(".lane-plate")).toHaveLength(d.lanes.length);
    const tones = [...svg.querySelectorAll(".class-icon-art")].map((g) => g.getAttribute("class")?.split(" ")[1]);
    expect(tones).toEqual([...d.lanes.map(() => "icon-ss"), ...d.nodes.map((n) => `icon-${n.tone}`)]);
    expect([...svg.querySelectorAll(".lane-stop title")].map((t) => t.textContent)).toEqual([...d.lanes.map(() => "Storage"), ...d.nodes.map((n) => n.type)]);
  });

  it("ends a discarded plate in the trash", () => {
    const svg = lanesSvg({ ...timeCourse, trash: [1] });
    expect(svg.querySelectorAll(".icon-tr")).toHaveLength(1);
  });

  it("is sized by its own numbers and styled only by class", () => {
    const d = layoutLanes(timeCourse, MINI), svg = lanesSvg(timeCourse);
    expect([svg.getAttribute("viewBox"), svg.getAttribute("width"), svg.getAttribute("height")]).toEqual([`0 0 ${d.w} ${d.h}`, String(d.w), String(d.h)]);
    expect(svg.querySelectorAll("[style]")).toHaveLength(0);
  });
});
