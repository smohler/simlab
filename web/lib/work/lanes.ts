// One listed experiment (explist.ts) as plate lanes: a line per group of plates, left to right.
// Plates that take the same steps and end the same way travel as ONE line, counted (×3); a line
// splits only where plates go different ways, and a step that takes several lines sits between
// them, so the lines join at it. Each line starts at a plate and ends in storage, or in the trash
// for a plate the experiment discards; the measurement is the last stop of every plate it reads.
// Pure numbers and strings, like daglayout.ts: apps/render/widgets/lanes.ts draws them as SVG.
import { STEP_CLASSES, platesOf, readClass, type ListExperiment, type StepClass } from "./explist.js";
import { levels, toneOf, type DagJson } from "./daglayout.js";
import { minutesText } from "./stepmins.js";

/** Column pitch, row pitch, the margin above and below, the room before the first step (the
 * plate) and after the last (the end), in px. */
export interface LaneMetrics {
  col: number;
  row: number;
  pad: number;
  lead: number;
  tail: number;
  /** Each step's name above it and its minutes below, and ×n before a line of several plates. */
  labels: boolean;
}

/** The small drawing beside a choice on the Start view. */
export const MINI: LaneMetrics = { col: 24, row: 15, pad: 8, lead: 20, tail: 16, labels: false };

/** The experiment checked on its own on the Start view, every step named. */
export const BIG: LaneMetrics = { col: 124, row: 78, pad: 36, lead: 64, tail: 40, labels: true };

/** A name that fits its column; the whole of it goes in the step's tooltip. */
export function shortName(name: string, most = 15): string {
  return name.length > most ? `${name.slice(0, most - 1).trimEnd()}…` : name;
}

export interface Lane {
  /** Its plates, from 0. */
  plates: number[];
  y: number;
  /** Discarded after its last step, so it ends in the trash rather than storage. */
  trash: boolean;
}

export interface LaneNode {
  x: number;
  y: number;
  name: string;
  /** The instrument type it needs ("Incubator"), or "" for any of its class. */
  type: string;
  /** Its class's tone (`ss`, `sl`, `ms`, `ml`), the measurement's as well as a step's. */
  tone: string;
  /** Its minutes as the Work sheet writes them ("15", "10–20"); "" for the instrument's own time. */
  minutes: string;
}

export interface LaneDrawing {
  w: number;
  h: number;
  lanes: Lane[];
  nodes: LaneNode[];
  /** SVG path data, one per lane, through every step it takes. */
  paths: string[];
  /** Where the plates start and where they end, on every lane. */
  startX: number;
  endX: number;
}

interface Stop {
  name: string;
  type: string;
  tone: string;
  minutes: string;
  plates: number[];
}

const minutesOf = (t: Parameters<typeof minutesText>[0]): string => (t === 0 ? "" : minutesText(t));

const trashOf = (e: ListExperiment): Set<number> => new Set((e.trash ?? []).filter((p) => p >= 0 && p < e.plates));

/** Every stage's stops, then the measurement on the plates that are kept, when any is. */
export function stopsOf(e: ListExperiment): Stop[][] {
  const trash = trashOf(e);
  const stages = e.stages.map((g) => g.map((s) => ({ name: s.name, type: s.type, tone: s.cls, minutes: minutesOf(s.minutes), plates: platesOf(s, e.plates) })));
  const read = Array.from({ length: e.plates }, (_, p) => p).filter((p) => !trash.has(p));
  return read.length ? [...stages, [{ name: e.read.name, type: e.read.type, tone: readClass(e.read), minutes: minutesOf(e.read.minutes), plates: read }]] : stages;
}

/** Plates grouped by what they do: the same stop in every stage, and the same end. */
export function laneGroups(e: ListExperiment): number[][] {
  const stops = stopsOf(e), trash = trashOf(e), groups = new Map<string, number[]>();
  for (let p = 0; p < e.plates; p++) {
    const key = `${stops.map((g) => g.findIndex((s) => s.plates.includes(p))).join(",")}|${trash.has(p)}`;
    groups.set(key, [...(groups.get(key) ?? []), p]);
  }
  return [...groups.values()];
}

/** A curve through the points, flat where it meets each, so lines join and part smoothly. */
export function curve(points: readonly [number, number][]): string {
  return points.map(([x, y], i) => {
    if (i === 0) return `M${x} ${y}`;
    const [px, py] = points[i - 1], m = (x - px) / 2;
    return `C${px + m} ${py} ${x - m} ${y} ${x} ${y}`;
  }).join(" ");
}

export function layoutLanes(e: ListExperiment, m: LaneMetrics): LaneDrawing {
  const groups = laneGroups(e), stops = stopsOf(e), trash = trashOf(e);
  const lanes = groups.map((plates, i) => ({ plates, y: m.pad + i * m.row, trash: trash.has(plates[0]) }));
  const laneOf = (p: number) => groups.findIndex((g) => g.includes(p));
  const startX = m.lead / 2, endX = m.lead + stops.length * m.col + m.tail / 2;
  const points = lanes.map((l): [number, number][] => [[startX, l.y]]);
  const nodes = stops.flatMap((stage, c) => stage.map((s) => {
    const on = [...new Set(s.plates.map(laneOf))];
    const node = { x: m.lead + c * m.col + m.col / 2, y: on.reduce((a, i) => a + lanes[i].y, 0) / on.length, name: s.name, type: s.type, tone: s.tone, minutes: s.minutes };
    on.forEach((i) => points[i].push([node.x, node.y]));
    return node;
  }));
  points.forEach((ps, i) => ps.push([endX, lanes[i].y]));
  return { w: m.lead + stops.length * m.col + m.tail, h: 2 * m.pad + (lanes.length - 1) * m.row, lanes, nodes, paths: points.map(curve), startX, endX };
}

/** A sampled step's class as one of the four a step may name; storage or trash between the
 * retrieval and the measurement is refused by name rather than drawn as a step it is not. */
function stepClassOf(cls: string): StepClass {
  const tone = toneOf(cls);
  if (!(STEP_CLASSES as readonly string[]).includes(tone)) throw new Error(`"${cls}" is not a processing class`);
  return tone as StepClass;
}

/** One of the engine's own experiments (WASM `sample_dags`) as a listed one, to be drawn as lanes:
 * its processing steps (between the retrieval and the measurement), each in the stage of its
 * depth and named by its class, its measurement, and the plates it throws away. */
export function fromDag(dag: DagJson): ListExperiment {
  const inner = dag.steps.slice(1, -2), at = (i: number) => i - 1;
  const lvl = levels(inner.map((s) => ({ ...s, deps: s.deps.filter((d) => d > 0).map(at) })));
  const stages: ListExperiment["stages"] = [];
  inner.forEach((s, i) => (stages[lvl[i]] ??= []).push({ name: s.class, type: "", cls: stepClassOf(s.class), minutes: Math.round(s.minutes ?? 0), plates: s.samples }));
  const read = dag.steps[dag.steps.length - 2];
  return { name: "", count: 1, plates: dag.samples, dueHours: 0, stages, trash: dag.trash ?? [], read: { name: read.class, type: "", minutes: Math.round(read.minutes ?? 0), cls: stepClassOf(read.class) } };
}

