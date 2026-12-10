// The lab editor's state: the declared lab (if there is one), which instrument is selected,
// and the last edit that was refused.
//
// The page starts on the RANDOM layout and stays there until the first real edit. Clicking
// an instrument only selects it — the inspector reads it from `currentLab()`, which for a
// random layout is that layout converted on the fly — and the first change made through the
// inspector or a drag is what turns it into a declared lab. So looking at a lab costs
// nothing, and the layout controls freeze only once there is something they would undo.
import { fromGraph, type Edit, type Lab, type Ref } from "../../../lib/labmodel.js";
import type { Graph } from "../../../lib/types.js";

let draft: Lab | null = null;
let selected: Ref | null = null;
let refused: string | null = null;
let graphOnScreen: () => Graph | null = () => null;

const onLab: (() => void)[] = [];
const onView: (() => void)[] = [];
const onInspectFns: ((ref: Ref) => void)[] = [];

/** Where the random layout is read from, for a lab that has not been declared yet. */
export function readGraphFrom(source: () => Graph | null): void {
  graphOnScreen = source;
}

/** The declared lab, or `null` while the page is on the random layout. */
export function labDraft(): Lab | null {
  return draft;
}

/** The lab being looked at: the declared one, else the random layout on screen as one. */
export function currentLab(): Lab | null {
  if (draft) return draft;
  const g = graphOnScreen();
  return g && g.nodes.length > 0 ? fromGraph(g) : null;
}

export function selection(): Ref | null {
  return selected;
}

export function refusal(): string | null {
  return refused;
}

/** Re-run on every change to the lab itself. */
export function onLabChange(fn: () => void): void {
  onLab.push(fn);
}

/** Redraw the inspector and the panel status on any change at all. */
export function onViewChange(fn: () => void): void {
  onView.push(fn);
}

function emit(labChanged: boolean): void {
  if (labChanged) onLab.forEach((fn) => fn());
  onView.forEach((fn) => fn());
}

export function select(ref: Ref | null): void {
  selected = ref;
  refused = null;
  emit(false);
}

/** Select an instrument because someone ASKED to look at it — clicked it on the canvas — as
 * against a selection that follows an edit or a drag. The Lab sheet opens on the first. */
export function inspect(ref: Ref): void {
  select(ref);
  onInspectFns.forEach((fn) => fn(ref));
}

export function onInspect(fn: (ref: Ref) => void): void {
  onInspectFns.push(fn);
}

/** Replace the lab outright: an import, a discard (`null`), the first edit. */
export function setLab(lab: Lab | null, ref: Ref | null = null): void {
  draft = lab;
  selected = ref;
  refused = null;
  emit(true);
}

/** Apply one edit to the lab being looked at. A refusal changes nothing but the message. */
export function edit(change: (lab: Lab) => Edit): void {
  const base = currentLab();
  if (!base) return;
  const result = change(base);
  if ("refused" in result) {
    refused = result.refused;
    emit(false);
    return;
  }
  setLab(result.lab, result.ref);
}
