// "Each experiment carries": the four scheduler-input streams the Work sheet switches on
// and off — a deadline, a priority, a share of the lab, a repeat schedule — each read from and
// written to the stream parameters (crates/workload/src/streams.rs, crates/workload/src/priorities.rs). A stream is OFF when
// its `*_max` is at or below its `*_min` (`periodic_experiments` is 0 for the repeat), which
// is the engine's own test. Switching one on uses the range S-151 measured
// (scheduler/inputs.rs `ON`); deadlines use their command-line defaults.
//
// A rule that ranks on a stream switches it on for its own runs when it is off
// (`scheduler::inputs::supply`), so an off row under such a rule says so rather than "off".
import { ruleName } from "../settings/schedulers.js";
import { duration } from "../settings/summary.js";
import type { Value } from "../settings/types.js";

type Get = (key: string) => Value;

export type CarryId = "deadline" | "priority" | "share" | "repeat";

export interface Carry {
  id: CarryId;
  name: string;
  on: boolean;
  detail: string;
}

/** The ranges `inputs::supply` switches priority and tickets on with. */
const STREAM_ON = { priority: [1, 10], tickets: [1, 100] } as const;
const DEADLINE_ON = [60, 480] as const;
const REPEAT_ON = 20;

/** Which rules switch which stream on (inputs.rs `reads`, the two it can enable here). */
const RANKS_ON: Readonly<Record<string, CarryId>> = {
  priority: "priority", multilevel: "priority", mlfq: "priority",
  lottery: "share", stride: "share", cfs: "share", wfq: "share",
};

const n = (get: Get, key: string): number => get(key) as number;

/** "1 to 8 hours" when both are whole hours, else minutes. */
export function minutesSpan(lo: number, hi: number): string {
  return lo % 60 === 0 && hi % 60 === 0 ? `${lo / 60} to ${hi / 60} hours` : `${lo} to ${hi} minutes`;
}

function deadline(get: Get): Carry {
  const [lo, hi] = [n(get, "deadline_slack_min"), n(get, "deadline_slack_max")];
  const on = hi > lo;
  const detail = on ? `Due ${minutesSpan(lo, hi)} after it arrives.` : "Off";
  return { id: "deadline", name: "A deadline", on, detail };
}

function ranged(get: Get, id: CarryId, keys: [string, string], says: [string, string], rule: string): Carry {
  const [lo, hi] = [n(get, keys[0]), n(get, keys[1])];
  const on = hi > lo;
  const [name, what] = says;
  if (on) return { id, name, on, detail: what.replace("{range}", `${lo} to ${hi}`) };
  const auto = RANKS_ON[rule] === id;
  const [a, b] = id === "priority" ? STREAM_ON.priority : STREAM_ON.tickets;
  const off = id === "priority" ? "Off" : "Off";
  return { id, name, on, detail: auto ? `Off here, but ${ruleName(rule)} ranks on it, so its runs draw ${a} to ${b}.` : off };
}

function repeat(get: Get): Carry {
  const k = n(get, "periodic_experiments");
  const detail = k > 0 ? `${k} more experiments recur every ${duration(n(get, "periodic_period"))}.` : "Off";
  return { id: "repeat", name: "A repeat schedule", on: k > 0, detail };
}

export function carries(get: Get, rule: string): Carry[] {
  return [
    deadline(get),
    ranged(get, "priority", ["priority_min", "priority_max"], ["A priority", "Priority {range}; priority serves the highest, multilevel and mlfq band by it."], rule),
    ranged(get, "share", ["ticket_min", "ticket_max"], ["A share of the lab", "{range} tickets each; lottery, stride, cfs and wfq share by them."], rule),
    repeat(get),
  ];
}

/** The values that switch one stream on or off. Off keeps the floor and drops the ceiling to
 * it, so switching back on restores the measured range rather than a stale one. */
export function carryPatch(id: CarryId, on: boolean, get: Get): Record<string, Value> {
  if (id === "deadline") {
    return on ? { deadline_slack_min: DEADLINE_ON[0], deadline_slack_max: DEADLINE_ON[1] } : { deadline_slack_max: get("deadline_slack_min") };
  }
  if (id === "priority") return on ? { priority_min: STREAM_ON.priority[0], priority_max: STREAM_ON.priority[1] } : { priority_min: 0, priority_max: 0 };
  if (id === "share") return on ? { ticket_min: STREAM_ON.tickets[0], ticket_max: STREAM_ON.tickets[1] } : { ticket_max: get("ticket_min") };
  return { periodic_experiments: on ? REPEAT_ON : 0 };
}
