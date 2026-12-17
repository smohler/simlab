// The Lab sheet's hours, in both its views: round the clock, or a working day whose opening and
// closing are the same two settings All settings edits (`open_hour`, `close_hour`). Outside them
// no new experiment starts; one under way runs on (crates/engine/src/engine/core/dispatch.rs).
import { setting } from "../../../lib/settings/registry.js";
import { getValue, onStoreChange, setValues } from "../../../lib/settings/store.js";
import { alwaysOpen } from "../../../lib/settings/summary.js";
import { controlFor } from "../settings/controls.js";
import { el } from "./dom.js";

const WORKDAY = { open_hour: 8, close_hour: 18 };
const ALL_DAY = { open_hour: 0, close_hour: 24 };

const open = (): boolean => alwaysOpen(getValue("open_hour") as number, getValue("close_hour") as number);

function segment(text: string, act: () => void): HTMLButtonElement {
  const b = el("button", "seg", text);
  b.type = "button";
  b.addEventListener("click", act);
  return b;
}

export function mountHours(): HTMLElement {
  const row = el("div", "sheet-hours");
  const group = el("div", "seg-group");
  group.setAttribute("role", "group");
  group.setAttribute("aria-label", "Lab hours");
  const all = segment("24/7", () => setValues(ALL_DAY));
  const day = segment("Working hours", () => open() && setValues(WORKDAY));
  group.append(all, day);
  const fields = el("span", "range-pair");
  const controls = ["open_hour", "close_hour"].map((k) => controlFor(setting(k)!));
  fields.append(controls[0].el, " to ", controls[1].el);
  row.append(group, fields);
  const paint = (origin?: unknown): void => {
    all.classList.toggle("active", open());
    day.classList.toggle("active", !open());
    fields.hidden = open();
    controls.forEach((c) => c.sync(origin));
  };
  onStoreChange((keys, origin) => keys.some((k) => k === "open_hour" || k === "close_hour") && paint(origin));
  paint();
  return row;
}
