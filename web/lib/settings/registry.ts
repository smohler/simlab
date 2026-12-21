// THE settings registry: every value a run takes, once. Every field of `Parameters`
// (crates/model/src/parameters/types.rs) except the deprecated `burst_size`, `service_min`, `service_max`, `step_weight_min` and `step_weight_max`, the run flags the
// command line takes beside params.json, and the three dependency-graph constants that are
// fixed in this version (crates/workload/src/paths/plan/draw.rs). Labels and descriptions are the approved
// wording (the prototype's SETTINGS table); `def` is the COMMAND-LINE default, which is what
// "changed" is measured against — the page's own starting values are in store.ts.
//
// `__tests__/unit/settings/registry.test.ts` reads the Rust sources and fails if a field is
// missing here, or if a default here disagrees with defaults.rs.
import { settingShown } from "../staticmode.js";
import type { DistValue, Group, Kind, Scope, Setting, Value } from "./types.js";

const constant = (value: number): DistValue => ({ type: "constant", params: { value } });

type Extra = Partial<Pick<Setting, "step" | "min" | "max" | "int" | "optional" | "options" | "simpleOnly" | "baked">>;

function S(group: Group, label: string, desc: string, key: string, def: Value, extra: Extra = {}, kind: Kind = "number", scope: Scope = "param"): Setting {
  const cli = scope === "flag" ? `--${key.replace(/_/g, "-")}` : key;
  return { key, group, label, desc, cli, kind, scope, def, ...extra };
}

const timing = (label: string, key: string, mean: number): Setting =>
  S("Timing", label, "Minutes or distribution", key, constant(mean), {}, "distribution");

const shape = (label: string, key: string): Setting =>
  S("Work", label, "Spread across range", key, null, { optional: true }, "distribution");

const fixed = (label: string, key: string, def: number): Setting =>
  S("Experiment graphs", label, "Fixed", key, def, {}, "number", "fixed");

const INT = { step: 1, min: 0, int: true };
const COUNT = { step: 1, min: 1, int: true };
const UNIT = { step: 0.05, min: 0, max: 1 };
const MINUTES = { step: 5, min: 0 };

export const SETTINGS: readonly Setting[] = [
  S("Lab", "Lab file", "Replaces random layout", "lab", null, {}, "file", "flag"),
  S("Lab", "Benches", "Random layout", "bpa_num", 10, { step: 1, min: 2, int: true, baked: true }),
  S("Lab", "Instruments per bench", "Random layout", "ipb_num", 10, { ...COUNT, baked: true }),
  S("Lab", "Spread", "0 mixed, 1 one type per bench", "dist_balance", 0, { ...UNIT, baked: true }),
  S("Lab", "Instrument mix", "Class shares", "node_type_ratios", [0.2, 0.2, 0.2, 0.2, 0.2, 0], { baked: true }, "ratios"),
  S("Lab", "Storage capacity", "Slots per storage instrument", "storage_capacity", 50, { ...COUNT, baked: true }),
  S("Lab", "Opens", "Hour of the day", "open_hour", 8, { step: 0.5, min: 0, max: 24 }),
  S("Lab", "Closes", "Hour; same as opens: 24/7", "close_hour", 18, { step: 0.5, min: 0, max: 24 }),
  S("Run", "Warm-up", "Minutes run but not counted", "warmup", 0, MINUTES),
  timing("Storage time", "storage_time", 5),
  timing("Single/Short time", "single_short_time", 5),
  timing("Single/Long time", "single_long_time", 30),
  timing("Multi/Short time", "multi_short_time", 15),
  timing("Multi/Long time", "multi_long_time", 45),
  S("Timing", "Carry within a bench", "Minutes", "i2i_time", 0.5, { step: 0.1, min: 0 }),
  S("Timing", "Carry between benches", "Minutes", "b2b_time", 2, { step: 0.1, min: 0 }),
  S("Work", "Experiment file", "Replaces generated week", "experiments", null, {}, "file", "flag"),
  S("Work", "Experiments per week", "Arrivals", "total_experiments", 900, COUNT),
  S("Work", "Week length", "Minutes", "sim_duration", 10080, { step: 60, min: 1, baked: true }),
  S("Work", "Arrivals in bursts", "0 even, 0.5 random, 1 clumped", "burstiness", 0.5, UNIT),
  S("Work", "Arrival hours", "Arrivals: 0 flat, 1 daytime", "cyclicality", 1, UNIT),
  S("Work", "Busiest hour", "0 to 24", "peak_hour", 8, { step: 0.5, min: 0, max: 24 }),
  S("Work", "Day batch", "Minute all arrive; empty: spread", "day_batch", null, { ...MINUTES, optional: true }),
  S("Work", "Step mix", "Single/Long, Multi/Short, Multi/Long, Single/Short", "class_mix", [1, 1, 1, 0], { min: 0 }, "mix"),
  S("Work", "Fewest plates", "Per experiment", "samples_min", 1, COUNT),
  S("Work", "Most plates", "Per experiment", "samples_max", 1, COUNT),
  shape("Plate count shape", "samples_distribution"),
  S("Work", "Fewest rounds", "Processing rounds", "steps_min", 1, COUNT),
  S("Work", "Most rounds", "Processing rounds", "steps_max", 1, COUNT),
  shape("Round count shape", "steps_distribution"),
  S("Work", "Plates, simple", "--simple only", "samples", 1, { ...COUNT, simpleOnly: true }),
  S("Work", "Rounds, simple", "--simple only", "steps", 1, { ...COUNT, simpleOnly: true }),
  fixed("Rounds alongside the previous one", "CONCURRENT_ROUND_PROB", 0.35),
  fixed("Rounds that keep plates together", "CONVERGE_PROB", 0.5),
  fixed("Widest split", "MAX_FANOUT", 4),
  S("Experiment attributes", "Deadline, earliest", "Minutes after arrival", "deadline_slack_min", 60, { step: 10, min: 0 }),
  S("Experiment attributes", "Deadline, latest", "Minutes after arrival", "deadline_slack_max", 480, { step: 10, min: 0 }),
  S("Experiment attributes", "Priority, lowest", "0 to 255", "priority_min", 0, { ...INT, max: 255 }),
  S("Experiment attributes", "Priority, highest", "Off when equal", "priority_max", 0, { ...INT, max: 255 }),
  S("Experiment attributes", "Share, fewest tickets", "Lottery and share rules", "ticket_min", 1, COUNT),
  S("Experiment attributes", "Share, most tickets", "0: off", "ticket_max", 0, INT),
  S("Experiment attributes", "Recurring experiments", "Added to the week", "periodic_experiments", 0, INT),
  S("Experiment attributes", "Recurrence period", "Minutes", "periodic_period", 240, { step: 10, min: 1 }),
  S("Experiment attributes", "Longest recurrence period", "Minutes; 0: as above", "periodic_period_max", 0, { step: 10, min: 0 }),
  S("Failures", "Steps that fail", "Chance per plate per step, 0 to 1", "fail_rate", 0.02, { step: 0.01, min: 0, max: 1, baked: true }),
  S("Failures", "Down time", "Minutes out per failure", "downtime", 60, { ...MINUTES, baked: true }),
  S("Failures", "Plates thrown away", "Share", "trash_probability", 0.2, { step: 0.01, min: 0, max: 1 }),
  S("Scheduling", "Scheduling rule", "One of 34", "scheduler_type", "fcfs", { baked: true }, "scheduler"),
  S("Scheduling", "CP-SAT plans for", "Day planned by CP-SAT", "plan_objective", "time_to_result", { options: ["time_to_result", "makespan"] }, "enum"),
  S("Scheduling", "CP-SAT budget", "Solver time units per plan", "plan_budget", 5, { step: 1, min: 0.1 }),
  S("Run", "Seed", "Same seed, same week", "seed", 42, { ...INT, baked: true }, "number", "flag"),
  S("Run", "Where it runs", "local or cloud", "fidelity", "local", { options: ["local", "cloud"] }, "enum", "flag"),
  S("Run", "Time factor", "Cloud runs only", "time_factor", 1, { step: 0.5, min: 0.01, baked: true }, "number", "flag"),
  S("Run", "Time budget", "Cloud runs only, seconds", "time_budget", 0, { step: 10, min: 0, baked: true }, "number", "flag"),
];

const BY_KEY = new Map(SETTINGS.map((s) => [s.key, s]));

export function setting(key: string): Setting | undefined {
  return BY_KEY.get(key);
}

/** A number as `s` can hold it: whole for a count, and inside its min and max. A fractional
 * count is not a usize, so the engine would refuse the whole params blob over it. */
export function fitNumber(s: Setting, v: number): number {
  const whole = s.int ? Math.round(v) : v;
  return Math.min(s.max ?? Infinity, Math.max(s.min ?? -Infinity, whole));
}

/** A group's settings as All settings shows them: a static build leaves out the cloud's (#76). */
export function settingsIn(group: Group): Setting[] {
  return SETTINGS.filter((s) => s.group === group && settingShown(s.key));
}

/** The Parameters fields, i.e. what params.json holds. */
export const PARAM_KEYS: readonly string[] = SETTINGS.filter((s) => s.scope === "param").map((s) => s.key);

/** The fields a deployed fleet bakes into its containers (lib/baked.ts). */
export const BAKED_KEYS: readonly string[] = SETTINGS.filter((s) => s.baked).map((s) => s.key);
