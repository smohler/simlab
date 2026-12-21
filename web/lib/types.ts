export interface Node {
  id: number;
  bench: number;
  traits: NodeTraits;
  /** A declared lab's instrument name; absent on the random layout. */
  name?: string;
  /** Its type within its class, when the lab gives it one. */
  type?: string;
  /** How it operates (`graph::NodeOps`); only what the page reads: its bench's zone, and which
   * copy of that zone it is on, from 1, when the zone is built more than once. */
  ops?: { zone?: string; copy?: number };
}
export interface Edge {
  from: number;
  to: number;
  weight: number;
}
/** What a declared lab's graph carries beyond its nodes (`graph::LabInfo`). */
export interface LabInfo {
  name?: string;
  benches: string[];
  defaulted: number[];
  /** The `[[zone]]` tables: each zone's copies and batch limit. */
  zones?: { name: string; copies: number; batches?: number }[];
  /** `[lab] measure`: the types a generated experiment is measured at; absent when it names none. */
  measure?: string[];
}
export interface Graph {
  nodes: Node[];
  edges: Edge[];
  lab?: LabInfo;
}

enum NodeCapacity {
  SingleSample = "singlesample",
  MultiSample = "multisample",
  Trash = "trash",
  Storage = "storage",
}

enum NodeDuration {
  ShortDuration = "shortduration",
  LongDuration = "longduration",
}

export interface NodeTraits {
  capacity: NodeCapacity;
  duration: NodeDuration;
}
export interface DotPath {
  dot_id: number;
  steps: number[];
  arrivals: number[];
  departures: number[];
  /** Per-visit wait, parallel to `arrivals`: minutes the plate stood there before the instrument
   * took it (`DotPath.idles`). Optional because a fixture or an older server may omit it. */
  idles?: number[];
  measured: boolean;
  trashed: boolean;
}
export interface Path {
  experiment_id: number;
  dots: DotPath[];
  total_time: number;
  total_idle_time: number;
  overhead_pct: number;
  rerouted: boolean;
  samples: number;
  steps: number;
  failures: Failure[];
}
export interface Outcome {
  path: Path;
  requested: number;
  arrival: number;
  finish: number;
  backlog_time: number;
  /** The experiment's priority label; null when it has none (rebuild slice 3). */
  priority: number | null;
  /** The copy of its workcell zone the engine placed it in, from 1; absent when it had none. */
  copy?: number;
}
export interface Failure {
  node: number;
  time: number;
  end: number;
}
/** One hour of the run, ending at `t`: that hour's own busy share, whole and by class. */
export interface MetricSample {
  t: number;
  utilization: number;
  /** In `class_use`'s order. */
  classes: number[];
  /** In `type_use`'s order; absent on a lab that types nothing. */
  types?: number[];
}
export interface Results {
  total: number;
  completed: number;
  rerouted: number;
  avg_time: number;
  /** Minutes a plate stood at an instrument waiting for it, per experiment on average. */
  avg_idle_time: number;
  /** Minutes an experiment waited for room in storage before it started, on average. */
  avg_backlog_time: number;
  sim_span: number;
  execution_efficiency: number;
  facility_utilization: number;
  /** Geometric mean of the two above, 0-100 (shown as "balance"); optional for old fixtures. */
  system_efficiency?: number;
  avg_complexity: number;
  experiments: Outcome[];
  failures: Failure[];
  timeline: MetricSample[];
  /** What the rule ranked on that the person did not provide: a stream the run switched on
   * for it, or a stand-in where a label was missing (crates/workload/src/inputs/report.rs).
   * Optional because a fixture or an older server may omit it; empty means none. */
  inputs?: Supplied[];
  /** How the week fared against its deadlines (`Results.deadlines`, rebuild slice 7a): the
   * experiments that carry one, how many finished by it, how many after it, and the worst
   * lateness in minutes. Optional because a fixture or an older server may omit it. */
  deadlines?: Deadlines;
  /** Steps that declare `max_wait` (`Results.time_sensitive`): how many started, how many later
   * than it allows, the worst lateness in minutes. Optional like `deadlines`. */
  time_sensitive?: TimeSensitive;
  /** Planned visits given up on after repeated failures (`Results.abandoned`). */
  abandoned?: number;
  /** Planned visits skipped because they had not started by their step's `expires`. */
  expired?: number;
  /** Derived experiments never released: a plate of their parent step was not performed. */
  cancelled?: number;
  /** The operators on shift, when the lab states them: attended minutes, their share, waits. */
  operators?: { count: number; busy_minutes: number; busy_pct: number; waits: number } | null;
  /** Each batch instrument's runs and how full they were on average, 0-100. */
  batch_fill?: { node: number; name: string | null; runs: number; fill_pct: number }[];
  /** Breakdowns of instruments that fail by the clock (`mtbf`): which node, down from when to when. */
  breakdowns?: { node: number; start: number; end: number }[];
  /** Busy share of each instrument class the lab holds (`Results.class_use`, slice 3), in the
   * engine's class order; their instrument-weighted mean is `facility_utilization`. Optional
   * because a fixture or an older server may omit it. */
  class_use?: ClassUse[];
  /** The same by instrument type within each class; empty on a lab that types nothing. */
  type_use?: TypeUse[];
  /** How each entry of the experiment file fared, one row per name; empty on a generated week. */
  by_experiment?: EntryResult[];
  /** How each named step fared across the run (`Results.by_step`). */
  by_step?: StepResult[];
  /** The hours the lab was staffed, in minutes of the day (`Results.hours`). */
  hours?: { open: number; close: number };
  /** Mean minutes from submission to result, the wait for storage room included. */
  avg_result_time?: number;
  /** A day batch's minutes from its submission to its last result; absent otherwise. */
  makespan?: number;
  /** A planned day's plan, beside what happened (`Results.plan`, issue #83); absent for a rule
   * that decides as it goes. */
  plan?: PlanFigures;
}
/** What the plan a day started from said it would take (`engine::DayPlan`): `null` when the plan
 * names no starts. */
export interface PlanFigures {
  planner: string;
  result_time: number | null;
  makespan: number | null;
  replans: number;
  /** How a failure was met: `right-shift`, `re-plan` or `insertion` (absent from an older run). */
  repair?: string;
}
/** One entry of `Results.class_use`: `busy_pct` is 0-100 over the active span. */
export interface ClassUse {
  class: string;
  instruments: number;
  busy_pct: number;
}
/** One entry of `Results.type_use`; `type` is null for a class's instruments of no type. */
export interface TypeUse extends ClassUse {
  type: string | null;
}
/** One entry of `Results.by_experiment`: times are minutes from submission to result. */
export interface EntryResult {
  entry: number;
  name: string;
  experiments: number;
  avg_result_time: number;
  p90_result_time: number;
  /** Of the average, the minutes spent waiting: for storage room, then for instruments. */
  avg_wait_time: number;
  deadlines: Deadlines;
}
/** One entry of `Results.by_step`: plate-visits, and the wait from the step's release. */
export interface StepResult {
  name: string;
  visits: number;
  done: number;
  expired: number;
  avg_wait: number;
  late_starts: number;
  late_finishes: number;
  worst_lateness: number;
  on_time: number;
}
export interface TimeSensitive {
  steps: number;
  late: number;
  worst_lateness: number;
}
export interface Deadlines {
  with: number;
  met: number;
  missed: number;
  max_lateness: number;
}
/** One entry of `Results.inputs`. `note` is the sentence the CLI summary prints. */
export interface Supplied {
  input: "deadline" | "priority" | "tickets" | "period";
  source: "drawn" | "stand_in";
  experiments: number;
  of: number;
  note: string;
}
/** The fleet's own report from a `cloud` run (S-52). Absent for a `local` run,
 * because there are no containers to count; `startup_secs` is REAL seconds. */
export interface Fleet {
  containers_up: number;
  startup_secs: number;
}
export interface SimOutput {
  graph: Graph;
  results: Results;
  fleet?: Fleet;
}
export interface Pt {
  x: number;
  y: number;
}
export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}
export interface Layout {
  benches: Rect[];
  pos: Map<number, Pt>;
  /** The bench each rect draws, when it is not the rect's own index: a drill-in lays out one
   * bench, so its single rect is that bench (apps/render/layout.ts). */
  benchIds?: number[];
}
export type Ctx = CanvasRenderingContext2D;

import { getNodeColor } from "./design-tokens";

export function nodeColor(traits: NodeTraits): string {
  return getNodeColor(traits.capacity, traits.duration);
}
