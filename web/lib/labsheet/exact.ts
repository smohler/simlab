// The Lab sheet's "Exact" table, as text: each instrument's time as its row
// says it, and the shape of the table, so the page rebuilds it only when that changes and never
// under a name being typed.
import { className, classKey, type ClassKey, type Instrument, type Lab, type Ref, type Timing } from "../labmodel.js";
import { meanMinutes } from "../labtiming.js";
import { TRASH_MINUTES } from "./classes.js";

export interface TimeFace {
  text: string;
  /** The instrument has a time of its own (else it takes its class default). */
  own: boolean;
}

const fig = (x: number): string => String(+x.toFixed(1));
const up = (s: string): string => s[0].toUpperCase() + s.slice(1);

/** "2 min", "Normal, 12 ± 1.5 min", "Uniform, 35 to 50 min", "Gamma, about 36 min". */
function timingText(t: Timing): string {
  if (typeof t === "number") return `${fig(t)} min`;
  const p = t as Record<string, number>;
  if (t.distribution === "normal") return `Normal, ${fig(p.mean)} ± ${fig(p.std_dev)} min`;
  if (t.distribution === "uniform") return `Uniform, ${fig(p.min)} to ${fig(p.max)} min`;
  return `${up(t.distribution)}, about ${fig(meanMinutes(t))} min`;
}

/** The row's time: its own, else its class default's mean, else Trash's fixed minute. */
export function timeFace(i: Instrument, classMean: (key: ClassKey) => number): TimeFace {
  if (i.processing_time !== undefined) return { text: timingText(i.processing_time), own: true };
  const key = classKey(i);
  if (key === null) return { text: `${TRASH_MINUTES} min`, own: false };
  return { text: `${fig(classMean(key))} min`, own: false };
}

/** "5 instruments", "1 instrument". */
export function instrumentCount(n: number): string {
  return `${n} instrument${n === 1 ? "" : "s"}`;
}

/** What the table shows, minus the names: equal means the table already shows it. */
export function tableShape(lab: Lab, selected: Ref | null, classMean: (key: ClassKey) => number): string {
  const benches = lab.bench.map((b) => b.instruments.map((i) => [className(i), i.type ?? "", timeFace(i, classMean).text]));
  return JSON.stringify([benches, selected, lab.bench.map((b) => b.zone ?? ""), lab.zone ?? [], lab.lab.measure ?? []]);
}
