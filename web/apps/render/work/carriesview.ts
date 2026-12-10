// "Each experiment carries": one checkbox per stream (lib/work/carries.ts), written to the
// stream parameters in the params store and repainted from them in place (focus stays where
// it is), so All settings' Experiment attributes and this list can never disagree.
import { carries, carryPatch, type CarryId } from "../../../lib/work/carries.js";
import { getValue, onStoreChange, setValues } from "../../../lib/settings/store.js";

interface Row {
  box: HTMLInputElement;
  detail: HTMLSpanElement;
}

function row(id: CarryId, name: string, rows: Map<CarryId, Row>): HTMLLabelElement {
  const line = document.createElement("label");
  line.className = "carry-row";
  const box = document.createElement("input");
  box.type = "checkbox";
  box.addEventListener("change", () => setValues(carryPatch(id, box.checked, getValue)));
  const label = document.createElement("span");
  label.className = "carry-name";
  label.textContent = name;
  const detail = document.createElement("span");
  line.append(box, label, detail);
  rows.set(id, { box, detail });
  return line;
}

export function mountCarries(): HTMLElement {
  const list = document.createElement("div");
  list.className = "carry-list";
  const rows = new Map<CarryId, Row>();
  const now = () => carries(getValue, getValue("scheduler_type") as string);
  list.append(...now().map((c) => row(c.id, c.name, rows)));
  const paint = () => {
    for (const c of now()) {
      const r = rows.get(c.id)!;
      r.box.checked = c.on;
      r.detail.className = c.on ? "carry-detail" : "carry-detail off";
      r.detail.textContent = c.detail;
    }
  };
  onStoreChange(paint);
  paint();
  return list;
}
