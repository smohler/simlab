// A lab as the Start view edits it: how many of each kind of instrument, on how many benches, mixed
// or specialized. A kind is an instrument type ("Incubator") within its class, or the class itself
// for instruments that name none. Rebuilding a lab from counts keeps each kind's instrument as it
// was (times, failures, setup) and only makes more or fewer of it, then deals them out to the
// benches: mixed in turn, so every bench holds a bit of everything; specialized in runs, so each
// bench holds one kind; between the two, each instrument goes one way or the other, as the
// random layout's `dist_balance` does. A lab of workcells is left to the Lab sheet.
import { classKey, type Instrument, type Lab } from "../labmodel.js";
import { CLASS_ROWS, exampleName, type ClassId } from "./classes.js";
import { measuredAt, sameType } from "./measure.js";
import { readClass, type ListExperiment, type ReadClass } from "../work/explist.js";

/** The name of the lab `labForWork` starts from, until someone changes it. */
export const WORK_LAB = "A lab for this work";

export interface Kind {
  /** What it is called: its type, else what people call one of its class. */
  name: string;
  id: ClassId;
  n: number;
  /** The instrument every one of it is a copy of. */
  like: Instrument;
}

const ORDER: ClassId[] = CLASS_ROWS.map((r) => r.id);
const idOf = (i: Instrument): ClassId => classKey(i) ?? "tr";
/** What an instrument's kind is called: its type, else what one of its class is called. */
export const nameOf = (i: Instrument): string => i.type?.trim() || exampleName(idOf(i));

/** The kinds a lab holds, in the class table's order then by name, each counted. */
export function kindsOf(lab: Lab): Kind[] {
  const kinds = new Map<string, Kind>();
  for (const i of lab.bench.flatMap((b) => b.instruments)) {
    const k = `${idOf(i)}|${nameOf(i)}`;
    const had = kinds.get(k);
    if (had) had.n++;
    else kinds.set(k, { name: nameOf(i), id: idOf(i), n: 1, like: structuredClone(i) });
  }
  return [...kinds.values()].sort(byClass);
}

/** The class table's order, then by name, so a rebuilt lab lists its kinds as before. */
const byClass = (a: Kind, b: Kind): number => ORDER.indexOf(a.id) - ORDER.indexOf(b.id) || a.name.localeCompare(b.name);

/** 0 when no bench holds one kind alone, 1 when every bench does. */
export function balanceOf(lab: Lab): number {
  const one = lab.bench.filter((b) => new Set(b.instruments.map(nameOf)).size === 1).length;
  return lab.bench.length ? one / lab.bench.length : 0;
}

/** Which bench instrument `i` of `n` stands on: dealt in turn (mixed) or in runs (specialized). */
export function benchFor(i: number, n: number, benches: number, balance: number): number {
  const golden = (i * 0.6180339887) % 1;
  return golden < balance ? Math.min(benches - 1, Math.floor((i * benches) / n)) : i % benches;
}

const instrument = (k: Kind, j: number): Instrument => ({ ...structuredClone(k.like), name: `${k.name} ${j + 1}` });

/** The lab with these counts on `benches` benches, arranged by `balance`; empty benches dropped. */
export function withKinds(lab: Lab, kinds: readonly Kind[], benches: number, balance: number): Lab {
  const all = kinds.flatMap((k) => Array.from({ length: k.n }, (_, j) => instrument(k, j)));
  const bench = Array.from({ length: benches }, (_, b) => ({ name: lab.bench[b]?.name ?? `Bench ${b + 1}`, instruments: [] as Instrument[] }));
  all.forEach((inst, i) => bench[benchFor(i, all.length, benches, balance)].instruments.push(inst));
  const { zone: _, ...rest } = lab;
  return { ...rest, bench: bench.filter((b) => b.instruments.length > 0) };
}

const CLASS: Record<ReadClass, Pick<Instrument, "capacity" | "duration">> = {
  ss: { capacity: "single", duration: "short" }, ms: { capacity: "multi", duration: "short" }, ml: { capacity: "multi", duration: "long" }, sl: { capacity: "single", duration: "long" },
};

/** A kind for a step's or a measurement's instrument: typed when it names one. */
function asked(cls: ReadClass, type: string): Kind {
  const like: Instrument = { name: "", ...CLASS[cls], ...(type.trim() ? { type: type.trim() } : {}) };
  return { name: nameOf(like), id: idOf(like), n: 1, like };
}

/** A lab to start from for this work: one of every instrument its steps and readings use, two plate
 * hotels and a trash (every lab has both), on two benches, mixed; measured at the types its readings
 * name (`[lab] measure`, #130), so a generated week on it is read where the work reads. */
export function labForWork(list: readonly ListExperiment[]): Lab {
  const want = new Map<string, Kind>();
  const on = list.filter((x) => !x.off);
  for (const e of on) {
    for (const k of [...e.stages.flat().map((s) => asked(s.cls, s.type)), asked(readClass(e.read), e.read.type)]) want.set(`${k.id}|${k.name}`, k);
  }
  const hotel: Kind = { name: exampleName("st"), id: "st", n: 2, like: { name: "", capacity: "storage" } };
  const trash: Kind = { name: exampleName("tr"), id: "tr", n: 1, like: { name: "", capacity: "trash" } };
  const kinds = [hotel, ...want.values(), trash].sort(byClass);
  const reads = on.map((e) => e.read.type.trim()).filter((t, i, all) => t && all.findIndex((o) => sameType(o, t)) === i);
  return withKinds(measuredAt({ lab: { name: WORK_LAB }, transit: {}, bench: [] }, reads), kinds, 2, 0);
}

/** One of every class, as people call it: what can always be added. */
export function everyClass(): Kind[] {
  const like: Record<ClassId, Instrument> = { st: { name: "", capacity: "storage" }, ss: { name: "", capacity: "single", duration: "short" }, sl: { name: "", capacity: "single", duration: "long" },
    ms: { name: "", capacity: "multi", duration: "short" }, ml: { name: "", capacity: "multi", duration: "long" }, tr: { name: "", capacity: "trash" } };
  return ORDER.map((id) => ({ name: exampleName(id), id, n: 1, like: like[id] }));
}
