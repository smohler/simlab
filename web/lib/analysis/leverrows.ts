// The lever table's rows and the sentences above and below it, from the runs themselves: each
// lever's change in utilization and in balance (the geometric mean of execution efficiency and
// utilization, `system_efficiency`) against the lab as it stands. Nothing here is canned: the
// headline names the largest rise, the closing line the largest move either way.
import type { Group } from "../settings/types.js";
import type { Lever } from "./levers.js";
import { refused, type Outcome, type Summary } from "./protocol.js";

/** What a closing line's button does. */
export type Next =
  | { kind: "rank" }
  | { kind: "topic"; topic: "levers" | "arr" | "fail" }
  | { kind: "settings"; group: Group }
  | { kind: "sheet"; id: string }
  | { kind: "lab" }
  | { kind: "set"; patch: Record<string, number> };

export interface Closing {
  text: string;
  label: string;
  act: Next;
}

export interface LeverRow {
  id: string;
  name: string;
  change: string;
  /** Points of utilization and of balance gained (negative: lost); `null` when it did not run. */
  du: number | null;
  ds: number | null;
  /** Bar lengths, 0-100, of the half-cell each direction owns. */
  neg: number;
  pos: number;
  strong: boolean;
}

/** Bars are drawn against at least this many points, so a 0.2 change stays a sliver. */
const MIN_SPAN = 3;

/** Rounded before the sign is read, so -0.04 reads "+0.0", never "-0.0". */
function signed(x: number): string {
  const r = Math.round(x * 10) / 10;
  return `${r >= 0 ? "+" : "-"}${Math.abs(r).toFixed(1)}`;
}

/** A change of this many points or more is set in bold, either way (the approved table). */
const STRONG = 2;

/** "+0.3", "-0.5", or a dash for a lever that did not run. */
export function delta(x: number | null): string {
  return x === null ? "—" : signed(x);
}

function raw(l: Lever, o: Outcome | undefined, base: Summary): LeverRow {
  const ok = l.job && o && !refused(o);
  const du = ok ? o.facility_utilization - base.facility_utilization : null;
  const ds = ok ? o.system_efficiency - base.system_efficiency : null;
  return { id: l.id, name: l.name, change: l.change, du, ds, neg: 0, pos: 0, strong: false };
}

export function leverRows(levers: readonly Lever[], outcomes: readonly (Outcome | undefined)[], base: Summary): LeverRow[] {
  const rows = levers.map((l, i) => raw(l, outcomes[i], base));
  const span = Math.max(MIN_SPAN, ...rows.map((r) => Math.abs(r.du ?? 0)));
  for (const r of rows) {
    const w = Math.min(100, Math.round((Math.abs(r.du ?? 0) / span) * 100));
    if ((r.du ?? 0) < 0) r.neg = w;
    else r.pos = w;
    r.strong = Math.abs(r.du ?? 0) >= STRONG;
  }
  return rows;
}

/** The lever that raises utilization most, if any raises it by a tenth of a point. */
function biggestRise(rows: readonly LeverRow[]): LeverRow | null {
  let best: LeverRow | null = null;
  for (const r of rows) if (r.du !== null && r.du >= 0.1 && (!best || r.du > best.du!)) best = r;
  return best;
}

/** The headline: how far the best single change raises utilization. */
export function leverVerdict(rows: readonly LeverRow[]): string {
  const best = biggestRise(rows);
  if (!best) return "No single change here raises utilization.";
  if (best.du! < MIN_SPAN) return `No single change adds more than ${best.du!.toFixed(1)} points.`;
  return `${best.name} raises utilization the most, by ${best.du!.toFixed(1)} points.`;
}

const PHRASE: Record<string, [string, string, Next]> = {
  rule: ["The scheduling rule", "Rank all 29 rules", { kind: "rank" }],
  arrangement: ["How benches are arranged", "Compare arrangements", { kind: "topic", topic: "arr" }],
  failures: ["The failure rate", "Compare failure rates", { kind: "topic", topic: "fail" }],
  bench: ["The number of benches", "Lab settings", { kind: "settings", group: "Lab" }],
  storage: ["Storage", "Lab settings", { kind: "settings", group: "Lab" }],
  experiments: ["The number of experiments", "Work settings", { kind: "settings", group: "Work" }],
  faster: ["Instrument speed", "Timing settings", { kind: "settings", group: "Timing" }],
  transit: ["Carrying time", "Timing settings", { kind: "settings", group: "Timing" }],
};

/** The closing line: the lever that moves utilization most, either way, and where to pull it. */
export function leverClosing(rows: readonly LeverRow[]): Closing {
  let big: LeverRow | null = null;
  for (const r of rows) if (r.du !== null && (!big || Math.abs(r.du) > Math.abs(big.du!))) big = r;
  if (!big || Math.abs(big.du!) < 0.1) {
    return { text: "None of these moves utilization; the work does.", label: "Look at the work", act: { kind: "sheet", id: "work" } };
  }
  const [phrase, label, act] = PHRASE[big.id];
  return { text: `${phrase} is the biggest lever here.`, label, act };
}
