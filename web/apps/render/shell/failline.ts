// The spec column's failure line ("2% fail, down an hour") is a button: a click opens the two
// settings it states, the chance a step fails and the time an instrument is down after one, in
// the one popover (widgets/popover.ts), compact at rest (issue #15). The fields are All
// settings' own controls (settings/controls.ts), so they write straight to the params store,
// keep the registry's bounds, and disable themselves while a deployed fleet locks them. The
// line's text is speccol.ts's, repainted from the store like every other spec line.
import { setting } from "../../../lib/settings/registry.js";
import { onStoreChange } from "../../../lib/settings/store.js";
import { controlFor, type Control } from "../settings/controls.js";
import { popover, type Popover } from "../widgets/popover.js";

const KEYS = ["fail_rate", "downtime"] as const;

function span(cls: string, text: string): HTMLSpanElement {
  const el = document.createElement("span");
  el.className = cls;
  el.textContent = text;
  return el;
}

/** One setting as a labelled field: its name, its control, and what its number is in. */
function field(key: string): [HTMLElement, Control] {
  const s = setting(key)!;
  const control = controlFor(s);
  const row = document.createElement("label");
  row.className = "fail-field";
  row.append(span("fail-name", s.label), control.el, span("fail-unit", s.desc));
  return [row, control];
}

/** Turn the `#fail-line` button into the popover's trigger, in place. */
export function mountFailLine(line: HTMLButtonElement): Popover {
  const host = line.parentNode;
  const after = line.nextSibling;
  const pop = popover(line, { className: "fail-pop" });
  host?.insertBefore(pop.root, after);
  const fields = KEYS.map(field);
  pop.set(fields.map(([row]) => row));
  const sync = (origin?: unknown): void => fields.forEach(([, c]) => c.sync(origin));
  onStoreChange((_keys, origin) => sync(origin));
  sync();
  return pop;
}
