// Give a lab the instruments its experiments name: every class's instruments are shared out among
// the types its steps ask for, in proportion to the minutes asked of each and at least one apiece,
// and dealt across the benches so no bench gets all of one. A class no step names a type of is
// left alone. Classes, times, benches and counts are untouched.
import { classKey, type ClassKey, type Instrument, type Lab } from "../labmodel.js";
import { exampleName } from "../labsheet/classes.js";
import { meanMinutes } from "../labtiming.js";
import { platesOf, readClass, type ListExperiment, type StepClass } from "./explist.js";

const key = (type: string): string => type.trim().toLowerCase();
/** A class of one plate at a time: Single/Short or Single/Long. */
const single = (cls: StepClass): boolean => cls === "ss" || cls === "sl";

interface Asked {
  type: string;
  minutes: number;
}

/** Minutes a class is asked for, by the type asked, as first spelled. */
export function asked(list: readonly ListExperiment[]): Map<ClassKey, Asked[]> {
  const out = new Map<ClassKey, Asked[]>();
  const add = (cls: ClassKey, type: string, minutes: number): void => {
    if (!type.trim()) return;
    const of = out.get(cls) ?? out.set(cls, []).get(cls)!;
    const had = of.find((a) => key(a.type) === key(type));
    if (had) had.minutes += minutes;
    else of.push({ type: type.trim(), minutes });
  };
  for (const e of list) {
    // A single-plate instrument (Single/Short or Single/Long) takes a step's plates one at a time, a batch takes them together.
    for (const s of e.stages.flat()) add(s.cls, s.type, e.count * Math.max(1, meanMinutes(s.minutes)) * (single(s.cls) ? platesOf(s, e.plates).length : 1));
    const cls = readClass(e.read);
    add(cls, e.read.type, e.count * Math.max(1, e.read.minutes) * (single(cls) ? e.plates : 1));
  }
  return out;
}

/** The class an instrument type is short of, when a lab has fewer of it than types asked. */
function short(lab: Lab, want: Map<ClassKey, Asked[]>): string | null {
  for (const [cls, types] of want) {
    const held = lab.bench.flatMap((b) => b.instruments).filter((i) => classKey(i) === cls).length;
    if (held < types.length) return `needs ${types.map((t) => t.type).join(", ")}, and the lab has ${held} ${exampleName(cls).toLowerCase()} instrument${held === 1 ? "" : "s"} for them`;
  }
  return null;
}

/** `n` instruments among the types: at least one each, the rest to whichever is asked most per one. */
export function share(types: readonly Asked[], n: number): number[] {
  const got = types.map(() => 1);
  for (let i = types.length; i < n; i++) {
    const worst = types.reduce((w, t, j) => (t.minutes / got[j] > types[w].minutes / got[w] ? j : w), 0);
    got[worst]++;
  }
  return got;
}

/** The types in the order instruments take them: spread out, so neighbours differ. */
function deal(types: readonly Asked[], n: number): string[] {
  const got = share(types, n);
  const slots = types.flatMap((t, j) => Array.from({ length: got[j] }, (_, i) => ({ type: t.type, at: (i + 0.5) / got[j] })));
  return slots.sort((a, b) => a.at - b.at).map((s) => s.type);
}

/** The lab with its instruments typed and named for `list`, or why it cannot be. */
export function typeLab(lab: Lab, list: readonly ListExperiment[]): Lab | { refused: string } {
  const want = asked(list);
  const why = short(lab, want);
  if (why) return { refused: why };
  const all = lab.bench.flatMap((b) => b.instruments);
  const queues = new Map([...want].map(([cls, types]) => [cls, deal(types, all.filter((i) => classKey(i) === cls).length)]));
  const counts = new Map<string, number>();
  const typed = (i: Instrument): Instrument => {
    const type = queues.get(classKey(i) as ClassKey)?.shift();
    if (!type) return { ...i };
    const n = (counts.get(type) ?? 0) + 1;
    counts.set(type, n);
    return { ...i, name: `${type} ${n}`, type };
  };
  return { ...lab, bench: lab.bench.map((b) => ({ ...b, instruments: b.instruments.map(typed) })) };
}

/** What keeps a lab's instruments from being the ones the experiments name, as a sentence; "" when
 * nothing does. A class asked for one type alone may stay untyped: nothing is there to confuse it with. */
export function mismatch(lab: Lab | null, list: readonly ListExperiment[]): string {
  const all = lab?.bench.flatMap((b) => b.instruments) ?? [];
  for (const [cls, types] of asked(list)) {
    const held = all.filter((i) => classKey(i) === cls);
    const untyped = held.some((i) => !i.type?.trim());
    const missing = untyped ? undefined : types.find((t) => !held.some((i) => key(i.type!) === key(t.type)));
    if (missing) return `Your lab has no ${missing.type}.`;
    if (untyped && types.length > 1) return "Your lab can't tell these instruments apart: any serves any step of its class.";
  }
  return "";
}
