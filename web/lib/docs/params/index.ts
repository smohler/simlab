// THE central parameter reference. Every explanation of a simulation knob —
// hover tooltip, docs panel body, default and range — comes from here, so the
// web UI and the docs can never disagree about what a parameter is.
//
// Adding a param: add one entry to the matching group file, done. The tooltip
// appears on the panel label whose text equals `label`, the docs panel grows a
// section anchored at `doc-<id>`, and the label grows a link into it.
// `__tests__/unit/paramdocs.test.ts` fails if a label, an anchor, a see-also
// reference or a sim param field goes unmatched.
import type { DocGroup, ParamDoc } from "../types.js";
import { docShown } from "../../staticmode.js";
import { TIMING_DOCS, LAYOUT_DOCS } from "./facility.js";
import { RELIABILITY_DOCS, DEMAND_DOCS, WORKLOAD_DOCS } from "./demand.js";
import { STREAM_DOCS, SCHEDULER_DOCS, RUN_DOCS } from "./scheduling.js";
import { CLOUD_DOCS, FILE_DOCS, GRAPH_DOCS } from "./flags.js";

export type { DocGroup, ParamDoc };

/** Display order of the groups: the 7 param tabs, then the nav run controls. */
export const DOC_GROUPS: readonly DocGroup[] = [
  "Timing", "Layout", "Reliability", "Demand", "Workload", "Streams", "Scheduler", "Run",
] as const;

export const PARAM_DOCS: readonly ParamDoc[] = [
  ...TIMING_DOCS,
  ...LAYOUT_DOCS,
  ...RELIABILITY_DOCS,
  ...DEMAND_DOCS,
  ...WORKLOAD_DOCS,
  ...STREAM_DOCS,
  ...SCHEDULER_DOCS,
  ...RUN_DOCS,
  ...FILE_DOCS,
  ...GRAPH_DOCS,
  ...CLOUD_DOCS,
].filter((d) => docShown(d.id));

const BY_ID = new Map(PARAM_DOCS.map((d) => [d.id, d]));
const BY_LABEL = new Map(PARAM_DOCS.map((d) => [d.label, d]));

export function docById(id: string): ParamDoc | undefined {
  return BY_ID.get(id);
}

/** Looked up by the exact control-label text the panel renders. */
export function docByLabel(label: string): ParamDoc | undefined {
  return BY_LABEL.get(label);
}

export function docsInGroup(group: DocGroup): ParamDoc[] {
  return PARAM_DOCS.filter((d) => d.group === group);
}

/** DOM id of an entry's docs-panel section — the one link target in the app. */
export function anchorId(id: string): string {
  return `doc-${id}`;
}

/** Param fields a doc entry covers, with the ratio array index stripped. */
export function docFields(doc: ParamDoc): string[] {
  return doc.fields.map((f) => f.replace(/\[\d+\]$/, ""));
}

/** The entry that documents a settings-registry key: the one writing that field, else the
 * entry whose id is the key in kebab case (`seed`, `time-factor`, `max-fanout`). */
export function docForKey(key: string): ParamDoc | undefined {
  return PARAM_DOCS.find((d) => docFields(d).includes(key)) ?? BY_ID.get(key.toLowerCase().replace(/_/g, "-"));
}
