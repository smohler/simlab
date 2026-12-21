// The lab editor's model: a declared lab as the page holds it, and every edit the page can
// make to it. The shape IS `lab_manifest::Manifest` in JSON — the TOML file's own fields —
// so the page hands it to `simulate_lab` / `lab_to_toml` untranslated (wasm/src/lab.rs).
//
// Pure on purpose: no DOM, no WASM. Every edit returns a NEW lab and refuses (returns a
// reason) rather than produce one the engine cannot walk, so a lab on screen always runs.
import { instrumentNames } from "./labsheet/classes.js";
import { followRename, measureRefusal } from "./labsheet/measure.js";
import type { Graph, NodeTraits } from "./types.js";
import type { DistValue } from "./settings/types.js";

export type Capacity = "single" | "multi" | "trash" | "storage";
export type Duration = "short" | "long";
/** Minutes, or `{ distribution, ...params }` in the manifest's parameterization. */
export type Timing = number | ({ distribution: string } & Record<string, number | string>);

export interface Instrument {
  name: string;
  capacity: Capacity;
  duration?: Duration;
  processing_time?: Timing;
  /** What kind it is within its class ("Incubator"): a step that names a type runs only on it. */
  type?: string;
  // How it operates (crates/lab-manifest/src/model.rs `Instrument`). The page has no control
  // for these; it keeps them through every edit, and drops one a new class cannot have.
  hours?: string;
  finish_in_hours?: boolean;
  fail_rate?: number;
  mtbf?: number;
  repair?: Timing;
  setup?: { minutes: number; items?: number; lasts?: number; until_close?: boolean };
  batch?: number;
  batch_wait?: number;
  load?: number;
  unload?: number;
  holds?: number;
}
export interface Bench {
  name: string;
  instruments: Instrument[];
  /** A pod: an experiment of the zone uses only its benches and those in none. */
  zone?: string;
}
export interface Lab {
  /** `[lab]`: its name, and the instrument types that measure a generated experiment (`measure`). */
  lab: { name?: string; measure?: string[] };
  transit: { within_bench?: number; between_benches?: number };
  bench: Bench[];
  /** The people who load and unload attended instruments. */
  operators?: { count: number; hours?: string };
  /** `[[zone]]`: a zone built `copies` times over, at most `batches` experiments in progress in one copy. */
  zone?: { name: string; copies?: number; batches?: number }[];
}
/** An instrument's place: which bench, which slot on it. */
export interface Ref {
  bench: number;
  index: number;
}
export type Edit = { lab: Lab; ref: Ref } | { refused: string };

/** The timed class keys: storage, and the four of the 2x2 (Single/Short, Single/Long, Multi/Short, Multi/Long). */
export type ClassKey = "st" | "ss" | "sl" | "ms" | "ml";

const CAPACITY: Record<string, Capacity> = { singlesample: "single", multisample: "multi", trash: "trash", storage: "storage" };

/** Storage and trash work on no plate, so neither takes a duration (`lab-manifest` refuses one). */
const takesNoDuration = (c: Capacity): boolean => c === "trash" || c === "storage";

export function classOf(traits: NodeTraits): Pick<Instrument, "capacity" | "duration"> {
  const capacity = CAPACITY[traits.capacity as string];
  if (takesNoDuration(capacity)) return { capacity };
  return { capacity, duration: (traits.duration as string) === "longduration" ? "long" : "short" };
}

/** "Single/Short", "Storage", "Trash": the class as the canvas legend writes it. */
export function className(i: Pick<Instrument, "capacity" | "duration">): string {
  const up = (s: string) => s[0].toUpperCase() + s.slice(1);
  return takesNoDuration(i.capacity) ? up(i.capacity) : `${up(i.capacity)}/${up(i.duration ?? "short")}`;
}

export function classKey(i: Instrument): ClassKey | null {
  if (i.capacity === "trash") return null;
  if (i.capacity === "storage") return "st";
  return `${i.capacity === "single" ? "s" : "m"}${i.duration === "long" ? "l" : "s"}` as ClassKey;
}

/** The facility on screen, as a lab to edit: same benches, same instruments, each named for its
 * class and numbered (`instrumentNames`), each timed by its class's default until edited, and
 * measured where its lab measures (`[lab] measure`; the random layout names none). */
export function fromGraph(graph: Graph): Lab {
  const benches = Math.max(...graph.nodes.map((n) => n.bench)) + 1;
  const bench: Bench[] = Array.from({ length: benches }, (_, b) => ({ name: `Bench ${b + 1}`, instruments: [] }));
  const names = instrumentNames(graph);
  for (const node of graph.nodes) bench[node.bench].instruments.push({ name: names.get(node.id)!, ...classOf(node.traits), ...(node.type ? { type: node.type } : {}) });
  const measure = graph.lab?.measure?.length ? { measure: [...graph.lab.measure] } : {};
  return { lab: { name: "Browser lab", ...measure }, transit: {}, bench };
}

/** How many times a bench is built: its zone's `copies` (`[[zone]]`), else once (`graph/copies.rs`). */
function copiesOf(lab: Lab, bench: Bench): number {
  return lab.zone?.find((z) => z.name === bench.zone)?.copies ?? 1;
}

/** Node ids are the instruments bench by bench, in order, each bench once per copy of its zone —
 * `Graph::from_lab`'s numbering. Every copy's node is the one instrument of the file. */
export function refOf(lab: Lab, nodeId: number): Ref | null {
  let id = nodeId;
  for (let b = 0; b < lab.bench.length; b++) {
    const n = lab.bench[b].instruments.length;
    const built = n * copiesOf(lab, lab.bench[b]);
    if (id < built) return { bench: b, index: id % n };
    id -= built;
  }
  return null;
}

/** The file's bench that built bench `built` (`Node::bench`, every copy of a zone counted) is a
 * copy of: the canvas and the bench grid count built benches, an edit counts the file's. */
export function benchOf(lab: Lab, built: number): number | null {
  let at = built;
  for (let b = 0; b < lab.bench.length; b++) {
    at -= copiesOf(lab, lab.bench[b]);
    if (at < 0) return b;
  }
  return null;
}

/** How many benches the lab is built with, every copy counted (`graph::lab::apply`'s `bpa_num`). */
export function builtBenches(lab: Lab): number {
  return lab.bench.reduce((n, b) => n + copiesOf(lab, b), 0);
}

/** The node of `ref`, on the first copy of its bench. */
export function nodeIdOf(lab: Lab, ref: Ref): number {
  return lab.bench.slice(0, ref.bench).reduce((s, b) => s + b.instruments.length * copiesOf(lab, b), 0) + ref.index;
}

export function instrumentAt(lab: Lab, ref: Ref): Instrument | undefined {
  return lab.bench[ref.bench]?.instruments[ref.index];
}

function copy(lab: Lab): Lab {
  return structuredClone(lab);
}

/** Every walk starts and ends at a storage instrument (`capacity = "storage"`; a Single/Short one is a
 * processing instrument, not storage), and a lab has trash (`graph/lab.rs` `walkable`); an edit
 * removing the last of either is refused, and so is one leaving a type the lab measures at
 * (`[lab] measure`) with no instrument (`labsheet/measure.ts`). A Single/Long is not required here:
 * only measured work needs one, and the engine refuses a run whose work does (by the experiment). */
export function walkable(lab: Lab): string | null {
  const all = lab.bench.flatMap((b) => b.instruments);
  if (!all.some((i) => i.capacity === "storage")) return "a lab needs a Storage instrument: every experiment starts and ends at one";
  if (!all.some((i) => i.capacity === "trash")) return "a lab needs a Trash instrument";
  return measureRefusal(lab);
}

function commit(lab: Lab, ref: Ref): Edit {
  const why = walkable(lab);
  return why ? { refused: why } : { lab, ref };
}

/** Change fields of one instrument. Storage and trash take no duration; a sample capacity always has one. */
export function update(lab: Lab, ref: Ref, patch: Partial<Instrument>): Edit {
  const next = copy(lab);
  const inst = { ...next.bench[ref.bench].instruments[ref.index], ...patch };
  if (takesNoDuration(inst.capacity)) delete inst.duration;
  else inst.duration ??= "short";
  if (!inst.type?.trim() || inst.capacity === "trash") delete inst.type;
  if (patch.processing_time === undefined && "processing_time" in patch) delete inst.processing_time;
  dropInvalid(inst);
  next.bench[ref.bench].instruments[ref.index] = inst;
  return commit(followRename(lab, next, lab.bench[ref.bench].instruments[ref.index], inst), ref);
}

/** Fields the instrument's class cannot have, after a change of class: a batch is a multi
 * instrument's, holds a storage one's; trash takes none of them. */
function dropInvalid(inst: Instrument): void {
  if (inst.capacity !== "multi") {
    delete inst.batch;
    delete inst.batch_wait;
  }
  if (inst.capacity !== "storage") delete inst.holds;
}

/** Move to the END of another bench. A bench left empty is removed, since a lab has none. */
export function move(lab: Lab, ref: Ref, toBench: number): Edit {
  if (toBench === ref.bench) return { lab, ref };
  const next = copy(lab);
  const [inst] = next.bench[ref.bench].instruments.splice(ref.index, 1);
  next.bench[toBench].instruments.push(inst);
  const landed = { bench: toBench, index: next.bench[toBench].instruments.length - 1 };
  return { lab: dropEmpty(next), ref: shiftFor(next, landed) };
}

export function remove(lab: Lab, ref: Ref): Edit {
  const next = copy(lab);
  next.bench[ref.bench].instruments.splice(ref.index, 1);
  const kept = dropEmpty(next);
  return commit(kept, { bench: Math.max(0, Math.min(ref.bench, kept.bench.length - 1)), index: 0 });
}

export function duplicate(lab: Lab, ref: Ref): Edit {
  const next = copy(lab);
  const list = next.bench[ref.bench].instruments;
  list.splice(ref.index + 1, 0, { ...structuredClone(list[ref.index]), name: `${list[ref.index].name} copy` });
  return { lab: next, ref: { bench: ref.bench, index: ref.index + 1 } };
}

/** A new bench, holding one storage instrument: a bench has at least one, and a new
 * one has to be visible on the canvas to be a place anything can be dragged to. */
export function addBench(lab: Lab): Edit {
  const next = copy(lab);
  const n = next.bench.length + 1;
  next.bench.push({ name: `Bench ${n}`, instruments: [{ name: `Bench ${n} Hotel`, capacity: "storage" }] });
  return { lab: next, ref: { bench: n - 1, index: 0 } };
}

/** A new storage instrument at the END of `bench`, named after the bench, to be given its
 * class and time once added. Nothing it can do makes a lab unwalkable, so it never refuses. */
export function addInstrument(lab: Lab, bench: number): Edit {
  const next = copy(lab);
  const list = next.bench[bench].instruments;
  list.push({ name: `${next.bench[bench].name} instrument ${list.length + 1}`, capacity: "storage" });
  return { lab: next, ref: { bench, index: list.length - 1 } };
}

export function renameBench(lab: Lab, bench: number, name: string): Lab {
  const next = copy(lab);
  next.bench[bench].name = name;
  return next;
}

// Where `ref` ends up once empty benches are dropped: every empty bench before it shifts it.
function shiftFor(lab: Lab, ref: Ref): Ref {
  const before = lab.bench.slice(0, ref.bench).filter((b) => b.instruments.length === 0).length;
  return { bench: ref.bench - before, index: ref.index };
}

/** Without its empty benches, and without a `[[zone]]` table no bench is in any more: the
 * manifest refuses one (`zone.rs`). */
export function dropEmpty(lab: Lab): Lab {
  const bench = lab.bench.filter((b) => b.instruments.length > 0);
  const zone = (lab.zone ?? []).filter((z) => bench.some((b) => b.zone === z.name));
  const { zone: _, ...rest } = lab;
  return { ...rest, bench, ...(zone.length ? { zone } : {}) };
}
