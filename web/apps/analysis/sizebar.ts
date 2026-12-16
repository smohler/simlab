// The controls above a question of size's curves (sizeview.ts): for "What lab do I need?", what
// grows (every kind, or one zone of the lab on hand by its copies) and the most instruments; for
// "How much can my lab do?", what the type columns mean and how entries at a fixed minute were
// scaled, each opening on click. Names and numbers at rest; every sentence is behind a popover.
import { lab_zones } from "../../wasm.js";
import type { Lab } from "../../lib/labmodel.js";
import { TYPES_NOTE } from "../../lib/analysis/sizing.js";
import { el } from "../render/editor/dom.js";
import { infoButton, popover, type Popover } from "../render/widgets/popover.js";

/** The zones of `lab` the engine can grow by their copies; none for the random layout. */
export function zonesOf(lab: Lab | null): string[] {
  if (!lab) return [];
  try {
    const out = JSON.parse(lab_zones(JSON.stringify(lab)));
    return Array.isArray(out) ? out : [];
  } catch {
    return [];
  }
}

/** Every kind (null) or one zone, as a segmented choice; nothing when the lab has no zone. */
export function growChoice(zones: readonly string[], now: string | null, choose: (zone: string | null) => void): HTMLElement[] {
  if (!zones.length) return [];
  const group = el("div", "seg-group");
  group.setAttribute("role", "group");
  group.setAttribute("aria-label", "What grows");
  const options: [string | null, string][] = [[null, "Every kind"], ...zones.map((z): [string, string] => [z, `${z} copies`])];
  group.append(...options.map(([zone, name]) => {
    const b = el("button", zone === now ? "seg active" : "seg", name);
    b.type = "button";
    b.setAttribute("aria-pressed", String(zone === now));
    b.addEventListener("click", () => choose(zone));
    return b;
  }));
  return [group];
}

export interface LoadNotes {
  els: HTMLElement[];
  /** The engine's sentence on entries at a fixed minute, or null: its trigger shows only then. */
  timed(note: string | null): void;
}

/** "Busiest" and "Short of" explained, and the fixed-minute note once a row brings one. */
export function loadNotes(): LoadNotes {
  const types = infoButton("Busiest and short of");
  types.set(TYPES_NOTE);
  const trigger = el("button", "link", "Entries at fixed minutes");
  const fixed: Popover = popover(trigger);
  fixed.root.hidden = true;
  const timed = (note: string | null): void => {
    fixed.root.hidden = !note;
    if (note) fixed.set(note);
  };
  return { els: [types.root, fixed.root], timed };
}
