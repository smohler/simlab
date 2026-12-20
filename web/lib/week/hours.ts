// The run hour by hour, for the chart under the lab (apps/render/stage/hourchart.ts): what arrived in
// each hour and how busy each instrument type, or class, was in it (`Results.timeline`, the engine's
// own hourly shares). Nothing is recomputed here; hours are only pooled into the columns that fit.
import type { ClassId } from "../labsheet/classes.js";
import type { MetricSample, Results } from "../types.js";
import { alwaysOpen } from "../settings/summary.js";
import { DAY, hourlyCounts } from "../work/arrivals.js";
import { busyRows, type BusyRow } from "./typerows.js";

/** Rows the chart's band can hold and still be told apart. */
export const MOST_ROWS = 7;

export interface HourRow {
  id: ClassId;
  /** Its type, when the row is one; "" for a class. */
  name: string;
  /** Busy share, 0 to 1, one per column. */
  busy: number[];
}

export interface HourChart {
  span: number;
  /** Arrivals per column, as a share of the busiest column. */
  arrivals: number[];
  rows: HourRow[];
  /** When the lab was closed, as [from, to) in minutes of the run. */
  closed: [number, number][];
}

const IDS: Readonly<Record<string, ClassId>> = {
  Storage: "st", "Single/Short": "ss", "Single/Long": "sl", "Multi/Short": "ms", "Multi/Long": "ml", "Trash/Short": "tr", "Trash/Long": "tr", Trash: "tr",
};

/** `values` pooled into at most `most` columns, each the mean of its hours. */
export function pool(values: readonly number[], most: number): number[] {
  const per = Math.max(1, Math.ceil(values.length / Math.max(1, most)));
  const out: number[] = [];
  for (let i = 0; i < values.length; i += per) {
    const part = values.slice(i, i + per);
    out.push(part.reduce((a, b) => a + b, 0) / part.length);
  }
  return out;
}

/** The closed spells of a run `span` minutes long; none for a lab open round the clock. */
export function closedSpells(hours: Results["hours"], span: number): [number, number][] {
  if (!hours || alwaysOpen(hours.open / 60, hours.close / 60)) return [];
  const out: [number, number][] = [];
  for (let day = -DAY; day < span; day += DAY) {
    const from = day + hours.close;
    const to = from + ((hours.open - hours.close + DAY) % DAY);
    if (to > 0 && from < span) out.push([Math.max(0, from), Math.min(span, to)]);
  }
  return out;
}

function arrivalShares(r: Results, span: number, most: number): number[] {
  const counts = pool(hourlyCounts(r.experiments.map((e) => e.requested), span), most);
  const peak = Math.max(...counts, 0);
  return counts.map((c) => (peak > 0 ? c / peak : 0));
}

/** A row's share of one hour, 0 to 100; `c` is its class's place in `class_use`. */
function shareIn(s: MetricSample, row: BusyRow, c: number): number {
  if (!row.of) return s.classes[c];
  const n = row.of.reduce((sum, p) => sum + p.instruments, 0);
  return row.of.reduce((sum, p) => sum + (s.types?.[p.at] ?? 0) * p.instruments, 0) / n;
}

/** The chart in at most `most` columns, or null when the run has no hours to show. */
export function hourChart(r: Results, most: number): HourChart | null {
  const series = r.timeline;
  if (!series.length || !series[0].classes) return null;
  const span = series[series.length - 1].t;
  const classes = (r.class_use ?? []).map((c) => c.class);
  const rows = busyRows(r, MOST_ROWS).flatMap((row) => {
    const id = IDS[row.class];
    const c = classes.indexOf(row.class);
    return id ? [{ id, name: row.name, busy: pool(series.map((s) => Math.min(1, shareIn(s, row, c) / 100)), most) }] : [];
  });
  return rows.length ? { span, arrivals: arrivalShares(r, span, most), rows, closed: closedSpells(r.hours, span) } : null;
}
