// The Lab sheet's `[lab] measure`, in Exact (#130): one box per instrument type that can measure,
// ticked when a generated experiment is measured at it. What that means opens on click. None
// ticked is no `measure` at all: a generated experiment is then measured at any Single/Long
// instrument. The model keeps it valid through every other edit (lib/labsheet/measure.ts).
import { measurableTypes, measuredAt, sameType } from "../../../lib/labsheet/measure.js";
import type { Lab } from "../../../lib/labmodel.js";
import { infoButton, text } from "../widgets/popover.js";
import { el } from "./dom.js";
import { currentLab, selection, setLab } from "./store.js";

const ABOUT = [
  "A generated experiment ends with a measurement. Tick the instrument types that perform it; each measurement goes to one instrument of a ticked type, so each type measures in proportion to how many the lab has.",
  "With none ticked, any Single/Long instrument measures, an incubator included.",
  "An experiment file names its own measurement, so this changes only generated work.",
];

/** `lab` measuring at `type` too (`on`), or no longer. */
function toggled(lab: Lab, type: string, on: boolean): Lab {
  const now = (lab.lab.measure ?? []).filter((t) => !sameType(t, type));
  return measuredAt(lab, on ? [...now, type] : now);
}

function box(lab: Lab, type: string): HTMLElement {
  const label = el("label", "measure-type");
  const check = Object.assign(el("input", ""), { type: "checkbox", checked: (lab.lab.measure ?? []).some((t) => sameType(t, type)) });
  check.setAttribute("aria-label", `Measure at ${type}`);
  check.addEventListener("change", () => {
    const now = currentLab();
    if (now) setLab(toggled(now, type, check.checked), selection());
  });
  label.append(check, type);
  return label;
}

/** The row over the benches, with one ⓘ; nothing while no instrument that can measure names a type. */
export function measureRow(lab: Lab): HTMLElement[] {
  const types = measurableTypes(lab);
  if (!types.length) return [];
  const row = el("section", "measure-row");
  row.setAttribute("aria-label", "Measured at");
  const about = infoButton("What measured at means");
  about.set(ABOUT.map((s) => text(s)));
  row.append(el("span", "measure-title", "Measured at"), ...types.map((t) => box(lab, t)), about.root);
  return [row];
}
