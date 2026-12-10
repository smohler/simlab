// The Start view's second click: after what the lab runs, which one. A choice sets the week up,
// either as a list of experiments (lib/work/explist.ts, the Work sheet's "Experiments") or as
// values for the random week in the params store. DOM-free; apps/render/shell/start.ts applies it.
import type { ListExperiment } from "../work/explist.js";
import type { Value } from "../settings/types.js";

export type Setup =
  | { kind: "list"; list: readonly ListExperiment[] }
  | { kind: "pattern"; values: Readonly<Record<string, Value>> };

export interface Choice {
  id: string;
  title: string;
  /** Said in the tip under the row. */
  detail: string;
  setup: Setup;
}

/** A choice whose week is these experiments. */
export const listed = (id: string, title: string, detail: string, list: readonly ListExperiment[]): Choice =>
  ({ id, title, detail, setup: { kind: "list", list } });
