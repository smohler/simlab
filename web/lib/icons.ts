// The instrument classes and storage as icons: the ONE place their shapes are written. The canvases draw
// them through utils/canvas.ts `drawIcon`, the DOM and SVG through apps/render/widgets/classicon.ts.
//
// An icon says the class's cross product and nothing else: one flask or several (capacity), with a
// bolt or a clock in it (duration); Storage, a role and no class, is a rack of plates, and Trash a
// bin. Never a lab kind such as a reader or an
// incubator, because a class is not one. `body` is the silhouette and `glyph` what is cut into it,
// so a solid icon paints the glyph in the ground's colour and a hollow one strokes the body.
import { DESIGN } from "./design-tokens.js";
import type { NodeTraits } from "./types.js";
import type { ClassId } from "./labsheet/classes.js";

/** Every path below is drawn in a box this wide and high. */
export const ICON_BOX = 24;

export interface IconShape {
  body: string;
  glyph: string;
}

const ONE = "M8.5 1.5h7v2h-1v5.2l6.6 10.6a2 2 0 0 1-1.7 3.2H4.6a2 2 0 0 1-1.7-3.2L9.5 8.7V3.5h-1z";
const SEVERAL =
  "M6 3.5h6v1.8h-.9v4.4l5.4 9.6a2 2 0 0 1-1.7 3.2H3.2a2 2 0 0 1-1.7-3.2l5.4-9.6V5.3H6z" +
  "M13 1h5.5v1.8h-.9v5l5.2 9.3a1.8 1.8 0 0 1-1.6 2.7h-2.4l-.1-1.6-5.2-9.2V5.3h.5V2.8H13z";
/** Three plates on a rack's shelves, the uprights either side. */
const RACK = "M3 1.5h2.4v21H3zM18.6 1.5H21v21h-2.4zM6.4 3.5h11.2v4H6.4zM6.4 10h11.2v4H6.4zM6.4 16.5h11.2v4H6.4z";
const BIN = "M9 1.5h6l1 2h5v2.4H3V3.5h5zM4.6 7.5h14.8l-1.2 13.2a2 2 0 0 1-2 1.8H7.8a2 2 0 0 1-2-1.8z";

const bolt = (x: number): string => `M${x + 0.8} 10.5l-4.2 5.6h2.8l-.6 4.4 4.2-5.6h-2.8z`;
/** A clock's face with its two hands left out of it, so it reads at 10px. */
const clock = (x: number): string =>
  `M${x - 4} 16.2a4 4 0 1 0 8 0a4 4 0 1 0-8 0z M${x - 0.9} 13.2v4.2h3.6v-1.6h-1.9v-2.6z`;

export const ICONS: Readonly<Record<ClassId, IconShape>> = {
  st: { body: RACK, glyph: "M8 5h8v1H8zM8 11.5h8v1H8zM8 18h8v1H8z" },
  ss: { body: ONE, glyph: bolt(12) },
  sl: { body: ONE, glyph: clock(12) },
  ms: { body: SEVERAL, glyph: bolt(9) },
  ml: { body: SEVERAL, glyph: clock(9) },
  tr: { body: BIN, glyph: "M9 10.5l.5 8.5h1.6l-.4-8.5zM15 10.5h-1.7l-.4 8.5h1.6z" },
};

/** Each class's hue on a canvas (icons.css has the DOM's). */
export const CLASS_COLORS: Readonly<Record<ClassId, string>> = {
  st: DESIGN.colors.nodeStorage, ss: DESIGN.colors.nodeSingleShort, sl: DESIGN.colors.nodeSingleLong, ms: DESIGN.colors.nodeMultiShort,
  ml: DESIGN.colors.nodeMultiLong, tr: DESIGN.colors.nodeTrash,
};

export function classIdOf(t: NodeTraits): ClassId {
  if (t.capacity === "trash") return "tr";
  if (t.capacity === "storage") return "st";
  return `${t.capacity === "singlesample" ? "s" : "m"}${t.duration === "shortduration" ? "s" : "l"}` as ClassId;
}
