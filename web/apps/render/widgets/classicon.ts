// A class's icon in the DOM (lib/icons.ts), coloured and shaped by icons.css. Decorative: wherever
// one stands, the class is also named, so it is hidden from a screen reader.
import { ICON_BOX, ICONS } from "../../../lib/icons.js";
import type { ClassId } from "../../../lib/labsheet/classes.js";
import { svgEl } from "../work/svg.js";

/** Each class's hue, spelled out so every rule in icons.css is findable by its name. */
export const ICON_TONE: Readonly<Record<ClassId, string>> = {
  st: "icon-st", ss: "icon-ss", sl: "icon-sl", ms: "icon-ms", ml: "icon-ml", tr: "icon-tr",
};

/** The icon's two paths, for a drawing that has an SVG of its own. */
export function iconPaths(id: ClassId): SVGElement[] {
  return [svgEl("path", { d: ICONS[id].body }, "icon-body"), svgEl("path", { d: ICONS[id].glyph }, "icon-glyph")];
}

export function classIcon(id: ClassId): SVGSVGElement {
  const svg = svgEl("svg", { viewBox: `0 0 ${ICON_BOX} ${ICON_BOX}`, "aria-hidden": "true" }, `class-icon ${ICON_TONE[id]}`);
  svg.append(...iconPaths(id));
  return svg;
}
