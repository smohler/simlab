// The Lab sheet's workcells, in Exact: a zone field on each bench's head, and over the benches one
// row per zone in use with its copies and its batch limit (lib/labsheet/zones.ts). What a copy and
// a batch limit are opens on click. The first change declares the lab, as any edit does.
import { setBenchZone, setZoneTable, zonesOf, type ZoneRow } from "../../../lib/labsheet/zones.js";
import type { Lab } from "../../../lib/labmodel.js";
import { infoButton, text } from "../widgets/popover.js";
import { el } from "./dom.js";
import { currentLab, selection, setLab } from "./store.js";

const ABOUT = [
  "Copies: the zone's benches built that many times over. Each experiment of the zone runs start to end in one copy, chosen by the rule.",
  "Batches: experiments in progress in one copy at once; blank is any.",
  "An experiment joins a zone in Work.",
];

function change(edit: (lab: Lab) => Lab): void {
  const lab = currentLab();
  if (lab) setLab(edit(lab), selection());
}

/** The bench's zone, typed: a name puts it in that zone, a blank in none. */
export function zoneField(lab: Lab, b: number): HTMLInputElement {
  const input = el("input", "cell zone-cell");
  input.value = lab.bench[b].zone ?? "";
  input.placeholder = "zone";
  input.setAttribute("aria-label", `${lab.bench[b].name}: zone`);
  input.addEventListener("change", () => change((l) => setBenchZone(l, b, input.value)));
  return input;
}

/** A whole number field; `blank` is what an empty one means (null: none allowed). */
function count(value: number | null, label: string, blank: number | null, write: (v: number | null) => void): HTMLInputElement {
  const i = el("input", "num zone-num");
  i.type = "number";
  i.min = "1";
  i.step = "1";
  i.value = value === null ? "" : String(value);
  i.placeholder = blank === null ? "any" : String(blank);
  i.setAttribute("aria-label", label);
  i.addEventListener("change", () => {
    const v = Number.isFinite(i.valueAsNumber) ? Math.max(1, Math.round(i.valueAsNumber)) : blank;
    i.value = v === null ? "" : String(v);
    write(v);
  });
  return i;
}

function pair(field: HTMLElement, unit: string): HTMLElement {
  const p = el("label", "zone-pair");
  p.append(field, unit);
  return p;
}

function row(z: ZoneRow): HTMLElement {
  const r = el("div", "zone-row");
  const copies = count(z.copies, `${z.name}: copies`, 1, (v) => change((l) => setZoneTable(l, z.name, v ?? 1, z.batches)));
  const batches = count(z.batches, `${z.name}: experiments in progress in one copy`, null, (v) => change((l) => setZoneTable(l, z.name, z.copies, v)));
  r.append(el("span", "zone-name", z.name), pair(copies, "copies"), pair(batches, "per copy"));
  return r;
}

/** The rows of the zones in use, with one ⓘ; nothing at all while no bench is in a zone. */
export function zoneRows(lab: Lab): HTMLElement[] {
  const zones = zonesOf(lab);
  if (!zones.length) return [];
  const box = el("section", "zone-rows");
  box.setAttribute("aria-label", "Workcells");
  const head = el("div", "zone-head");
  const about = infoButton("What copies and batches are");
  about.set(ABOUT.map((s) => text(s)));
  head.append(el("span", "zone-title", "Workcells"), about.root);
  box.append(head, ...zones.map(row));
  return [box];
}
