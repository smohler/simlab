// A 0-1 setting as a labelled slider with words at both ends, bound to the params store: the
// Lab sheet's spread across benches, the Work sheet's daily rhythm and arrivals. The store
// holds the fraction; the slider runs 0-100. Like every store-bound control it writes with
// itself as the origin and `sync` skips repainting its own edit.
import { lockReason, num, setValue } from "../../../lib/settings/store.js";

export type Sync = (origin?: unknown) => void;

function make<K extends keyof HTMLElementTagNameMap>(tag: K, cls: string, text = ""): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  e.className = cls;
  e.textContent = text;
  return e;
}

/** `[field, sync]`: a `.sheet-field` label holding the slider and its two end words. */
export function unitSlider(key: string, label: string, ends: [string, string]): [HTMLLabelElement, Sync] {
  const range = make("input", "sheet-range");
  range.type = "range";
  range.min = "0";
  range.max = "100";
  range.setAttribute("aria-label", label);
  range.addEventListener("input", () => setValue(key, range.valueAsNumber / 100, range));
  const scale = make("span", "sheet-scale");
  scale.append(make("span", "", ends[0]), make("span", "", ends[1]));
  const field = make("label", "sheet-field sheet-field-wide", label);
  field.append(range, scale);
  const sync: Sync = (origin) => {
    if (origin !== range) range.value = String(Math.round(num(key) * 100));
    range.disabled = lockReason(key) !== null;
    range.title = lockReason(key) ?? "";
  };
  return [field, sync];
}
