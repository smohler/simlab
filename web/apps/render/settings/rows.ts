// A setting as a row: its name and what it means, its control, how the command line names it,
// and a dot when it differs from the command-line default. All settings shows every row; the
// Lab and Work sheets show their own groups' rows, built the same way.
//
// The name links into the parameter reference (`data-doc`, apps/docs) and carries its hover
// line (`data-tip`, lib/tooltips.ts), so the reference stays one click from every control.
import { docForKey } from "../../../lib/docs/index.js";
import { ruleLabel } from "../../../lib/settings/schedulers.js";
import { getValue, isChanged, lockReason, onStoreChange } from "../../../lib/settings/store.js";
import { valueText } from "../../../lib/settings/summary.js";
import type { Setting } from "../../../lib/settings/types.js";
import { controlFor } from "./controls.js";

export interface Row {
  setting: Setting;
  el: HTMLElement;
  sync(origin?: unknown): void;
}

function span(cls: string, text = ""): HTMLSpanElement {
  const el = document.createElement("span");
  el.className = cls;
  el.textContent = text;
  return el;
}

function nameCell(s: Setting): [HTMLElement, HTMLSpanElement] {
  const cell = span("set-name");
  const label = span("set-label", s.label);
  const doc = docForKey(s.key);
  if (doc) {
    label.dataset.doc = doc.id;
    label.dataset.tip = doc.tip;
  }
  const desc = span("set-desc", describe(s));
  cell.append(label, desc);
  return [cell, desc];
}

/** Descriptions that only repeat what their row's name or value already shows: kept for the
 * search and the row's hover, not printed under every name. */
const QUIET = new Set(["Random layout", "Class shares", "Minutes or distribution", "Spread across range", "Arrivals", "Per experiment", "Processing rounds", "Fixed", "Added to the week", "Same seed, same week", "Share", "One of 29"]);

/** What stands under a row's name at rest. */
function describe(s: Setting): string {
  return QUIET.has(s.desc) ? "" : s.desc;
}

/** Said on hover: the scheduling rule's row says what the rule in use does, any other its desc. */
function hover(s: Setting): string {
  return s.kind === "scheduler" ? ruleLabel(getValue(s.key) as string) || s.desc : s.desc;
}

function settingRow(s: Setting): Row {
  const el = document.createElement("div");
  el.className = s.baked ? "set-row set-baked" : "set-row";
  el.dataset.key = s.key;
  const [name, desc] = nameCell(s);
  const control = controlFor(s);
  const holder = span("set-control");
  holder.appendChild(control.el);
  const dot = span("set-dot");
  el.append(name, holder, span("set-cli", s.cli), dot);
  const sync = (origin?: unknown) => {
    control.sync(origin);
    desc.textContent = lockReason(s.key) ?? describe(s);
    el.title = hover(s);
    const changed = s.scope !== "fixed" && isChanged(s.key);
    dot.classList.toggle("on", changed);
    dot.title = changed ? `Changed from ${valueText(s.def)}` : "";
  };
  sync();
  return { setting: s, el, sync };
}

/** Rows for `settings`, appended to `host` and kept in step with the store. */
export function mountRows(host: HTMLElement, settings: readonly Setting[]): Row[] {
  const rows = settings.map(settingRow);
  host.append(...rows.map((r) => r.el));
  const byKey = new Map(rows.map((r) => [r.setting.key, r]));
  onStoreChange((keys, origin) => keys.forEach((k) => byKey.get(k)?.sync(origin)));
  return rows;
}
