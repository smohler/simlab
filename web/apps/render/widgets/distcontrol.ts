// Moved from apps/render/panel/timingcontrol.ts when the ribbon went (behaviour-preserving):
// All settings, the Lab inspector and the sheets all use it. The one addition is `onChange`,
// because a control now writes the params store instead of waiting to be read.
import { makePreview, drawPreview } from "./distpreview.js";
import type { DistValue } from "../../../lib/settings/types.js";
import { VARIANT_FIELDS, VARIANTS } from "../../../lib/distributions/types.js";

export type { DistValue };

// A TimingDistribution control: a type dropdown that swaps its param inputs to
// match the selected variant, emitting the {type, params} shape the Rust
// deserializer expects. The field list per variant (VARIANT_FIELDS) is the
// contract; it lives in lib/distributions/types.ts with the params.json reader.

export interface DistControl {
  el: HTMLDetailsElement;
  value(): DistValue;
}

// "none" = no distribution (the optional samples/steps case): empty fields, and
// the caller reads value().type === "none" as null. Kept out of VARIANT_FIELDS
// so the 7-variant Rust contract stays exact.
function makeSelect(initial: string, allowNone: boolean): HTMLSelectElement {
  const sel = document.createElement("select");
  sel.className = "apollo-input";
  const opts = allowNone ? ["none", ...VARIANTS] : VARIANTS;
  for (const v of opts) {
    const opt = document.createElement("option");
    opt.value = v;
    opt.textContent = v;
    sel.appendChild(opt);
  }
  sel.value = initial;
  return sel;
}

// Every variant is seeded to the same MEAN as the constant it replaced, so
// picking a type changes the shape of the draw, not its magnitude.
//
// Fields used to fall back to 0 whenever the caller had no value for that key,
// which meant switching to exponential emitted `lambda: 0`. Rust's Exp::new(0.0)
// succeeds and draws +inf, so every duration went infinite, avg_time went inf,
// exec efficiency and facility util came back 0/0 = NaN, serde wrote them as
// JSON `null`, and the render loop died on `null.toFixed(1)`. Beta{alpha:0,
// beta:0} and Gamma{shape:0} are the same defect through other variants.
const LOGNORMAL_SIGMA = 0.3;

export function variantFields(mean: number): Record<string, Record<string, number>> {
  const m = mean > 0 && Number.isFinite(mean) ? mean : 1;
  return {
    constant: { value: m },
    normal: { mean: m, std_dev: m / 4 },
    // mu is the mean of ln(x), so it carries the -sigma^2/2 correction; without
    // it a lognormal seed lands ~4.6% above the constant it replaced.
    lognormal: { mu: Math.log(m) - LOGNORMAL_SIGMA ** 2 / 2, sigma: LOGNORMAL_SIGMA },
    beta: { alpha: 2, beta: 2, min: m / 2, max: m * 1.5 },
    uniform: { min: m / 2, max: m * 1.5 },
    exponential: { lambda: 1 / m },
    gamma: { shape: 2, scale: m / 2 },
  };
}

function makeField(key: string, value: number): HTMLElement {
  const cell = document.createElement("label");
  cell.className = "dist-field";
  const name = document.createElement("span");
  name.className = "dist-field-label";
  name.textContent = key;
  const input = document.createElement("input");
  input.type = "number";
  input.className = "apollo-input";
  input.dataset.field = key;
  input.step = "0.1";
  input.value = String(value);
  cell.append(name, input);
  return cell;
}

function renderFields(host: HTMLElement, type: string, mean: number, given?: Record<string, number>): void {
  host.replaceChildren();
  const seeds = given ?? variantFields(mean)[type] ?? {};
  for (const key of VARIANT_FIELDS[type] ?? []) {
    host.appendChild(makeField(key, seeds[key] ?? 1));
  }
}

function readFields(host: HTMLElement): Record<string, number> {
  const params: Record<string, number> = {};
  host.querySelectorAll<HTMLInputElement>("[data-field]").forEach((f) => {
    params[f.dataset.field!] = f.valueAsNumber;
  });
  return params;
}

// Collapsed by default: the <summary> shows only the current variant, so four
// stacked dist controls stay compact instead of hogging panel height (which
// shrinks the sim canvas). Click to reveal the fields + live preview. Fields
// live in the DOM even while collapsed, so value() reads them regardless.
//
// `given` starts the control at an EXISTING value's own fields (the lab inspector editing an
// instrument's time) rather than at seeds derived from `mean`; a later type switch seeds from
// `mean` as usual.
//
// `allowNone` offers "none" (no distribution) beside the seven; it defaults to whether the
// control starts at none, and an optional setting passes it so it can go back to none.
export function createDistControl(
  initial = "constant", mean = 1, given?: Record<string, number>, onChange?: (v: DistValue) => void,
  allowNone = initial === "none",
): DistControl {
  const el = document.createElement("details");
  el.className = "dist-control";
  const summary = document.createElement("summary");
  summary.className = "dist-summary";
  summary.textContent = initial;
  const sel = makeSelect(initial, allowNone);
  const fields = document.createElement("div");
  fields.className = "dist-fields";
  renderFields(fields, initial, mean, given);
  const preview = makePreview();
  const value = () => ({ type: sel.value, params: readFields(fields) });
  const refresh = () => {
    drawPreview(preview, value());
    onChange?.(value());
  };
  sel.addEventListener("change", () => {
    summary.textContent = sel.value;
    renderFields(fields, sel.value, mean);
    refresh();
  });
  fields.addEventListener("input", refresh);
  el.addEventListener("toggle", () => { if (el.open) drawPreview(preview, value()); });
  el.append(summary, sel, fields, preview);
  return { el, value };
}
