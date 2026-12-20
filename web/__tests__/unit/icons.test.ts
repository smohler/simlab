// The class icons (lib/icons.ts): one shape per class, saying its capacity and its duration and
// nothing else, and the same shape on a canvas as in the DOM.
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { ICON_BOX, ICONS, classIdOf } from "../../lib/icons.js";
import { CLASS_ROWS } from "../../lib/labsheet/classes.js";
import type { NodeTraits } from "../../lib/types.js";
import { classIcon } from "../../apps/render/widgets/classicon.js";
import { drawNode } from "../../apps/render/drawing.js";

const traits = (capacity: string, duration: string) => ({ capacity, duration }) as NodeTraits;

describe("the class icons", () => {
  it("draw capacity as the body and duration as the glyph, and Storage and Trash as their own", () => {
    expect(ICONS.ss.body).toBe(ICONS.sl.body);
    expect(ICONS.ms.body).toBe(ICONS.ml.body);
    expect(new Set([ICONS.st.body, ICONS.ss.body, ICONS.ms.body, ICONS.tr.body]).size).toBe(4);
    expect(new Set(CLASS_ROWS.map((c) => ICONS[c.id].body + ICONS[c.id].glyph)).size).toBe(6);
  });

  it("map every engine class", () => {
    expect(classIdOf(traits("storage", "shortduration"))).toBe("st");
    expect(classIdOf(traits("singlesample", "shortduration"))).toBe("ss");
    expect(classIdOf(traits("singlesample", "longduration"))).toBe("sl");
    expect(classIdOf(traits("multisample", "shortduration"))).toBe("ms");
    expect(classIdOf(traits("multisample", "longduration"))).toBe("ml");
    expect(classIdOf(traits("trash", "shortduration"))).toBe("tr");
  });

  it("are decorative in the DOM, in the shared box", () => {
    const svg = classIcon("ml");
    expect(svg.getAttribute("aria-hidden")).toBe("true");
    expect(svg.getAttribute("viewBox")).toBe(`0 0 ${ICON_BOX} ${ICON_BOX}`);
    expect([...svg.querySelectorAll("path")].map((p) => p.getAttribute("d"))).toEqual([ICONS.ml.body, ICONS.ml.glyph]);
  });
});

describe("an instrument on the canvas", () => {
  beforeEach(() => vi.stubGlobal("Path2D", class { constructor(public d: string) {} }));
  afterEach(() => vi.unstubAllGlobals());

  it("is its class's icon, not a disc", () => {
    const filled: string[] = [];
    const ctx = { save() {}, restore() {}, translate() {}, scale() {}, stroke() {}, arc: vi.fn(), fill: (p: { d: string }) => filled.push(p.d) };
    drawNode(ctx as never, { x: 10, y: 10 }, traits("multisample", "longduration"), false, 8);
    expect(filled).toEqual([ICONS.ml.body, ICONS.ml.glyph]);
    expect(ctx.arc).not.toHaveBeenCalled();
  });
});
