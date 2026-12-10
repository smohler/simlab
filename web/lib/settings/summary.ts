// The Lab view's spec column, one tight line each from the store: what the lab is, what work
// runs through it, and how often things fail ("5 benches of 5 · mixed"). Pure
// text — the column (apps/render/shell/) only places it, on one line, its title the whole.
import { getValue } from "./store.js";
import type { DistValue, Setting, Value } from "./types.js";

type Get = (key: string) => Value;

/** A declared lab's own shape, when one is in force (apps/render/editor/). */
export interface DeclaredLab {
  name?: string;
  benches: number;
  instruments: number;
  /** The benches' names, in file order. */
  benchNames?: string[];
}

export interface Summary {
  title: string;
  mode: string;
  text: string;
}

const plural = (n: number, one: string, many = `${one}s`): string => `${n.toLocaleString("en-US")} ${n === 1 ? one : many}`;

/** `dist_balance` as a word: 0 mixes every type on every bench, 1 gives each bench one type. */
function spread(balance: number): string {
  if (balance <= 0) return "mixed";
  if (balance >= 1) return "specialized";
  return "partly specialized";
}

function listed(names: string[]): string {
  return names.length < 2 ? names.join("") : `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
}

/** ": Prep, Incubation and Readout" for a few benches named by the lab; nothing for many, or
 * for the editor's "Bench 3", which says nothing the count did not. */
function benchList(names: string[] = []): string {
  const own = names.length > 0 && names.length <= 4 && names.every((n) => n.trim() && !/^Bench \d+$/.test(n));
  return own ? `: ${listed(names)}` : "";
}

/** "9", "9:30": an hour of the day. */
function hourText(h: number): string {
  const m = Math.round((h % 1) * 60);
  return m ? `${Math.floor(h)}:${String(m).padStart(2, "0")}` : String(Math.floor(h));
}

/** Whether the lab runs round the clock (`Hours::always_open`, crates/model/src/parameters/hours.rs). */
export function alwaysOpen(open: number, close: number): boolean {
  return open === close || (open <= 0 && close >= 24);
}

/** " · 8–18", after a lab's line; nothing when it runs round the clock. */
function hoursText(get: Get): string {
  const [open, close] = [get("open_hour") as number, get("close_hour") as number];
  return alwaysOpen(open, close) ? "" : ` · ${hourText(open)}–${hourText(close)}`;
}

export function labSummary(lab: DeclaredLab | null, get: Get = getValue): Summary {
  if (lab) {
    const text = `${plural(lab.benches, "bench", "benches")}, ${plural(lab.instruments, "named instrument")}${benchList(lab.benchNames)}${hoursText(get)}`;
    return { title: lab.name || "Declared lab", mode: "Exact", text };
  }
  const benches = get("bpa_num") as number;
  const text = `${plural(benches, "bench", "benches")} of ${get("ipb_num") as number} · ${spread(get("dist_balance") as number)}${hoursText(get)}`;
  return { title: "Random layout", mode: "Approximate", text };
}

function range(lo: number, hi: number, one: string, many: string): string {
  return lo === hi ? plural(lo, one, many) : `${lo}–${hi} ${many}`;
}

function across(minutes: number): string {
  if (minutes === 10080) return "a week";
  const days = minutes / 1440;
  return Number.isInteger(days) ? `over ${plural(days, "day")}` : `over ${plural(minutes, "minute")}`;
}

/** A loaded experiment file in force: its name and how many experiments it holds. */
export interface FileWork {
  name: string;
  experiments: number;
  /** The list of experiments in one line, when that is the week. */
  list?: string;
}

export function workSummary(get: Get = getValue, file: FileWork | null = null): Summary {
  if (file?.list) return { title: "Work", mode: "Experiments", text: file.list };
  if (file) return { title: "Work", mode: "From a file", text: `${plural(file.experiments, "experiment")} from ${file.name}.` };
  const plates = range(get("samples_min") as number, get("samples_max") as number, "plate", "plates");
  const steps = range(get("steps_min") as number, get("steps_max") as number, "step", "steps");
  const n = (get("total_experiments") as number).toLocaleString("en-US");
  return { title: "Work", mode: "Generated", text: `${n} ${across(get("sim_duration") as number)} · ${plates} · ${steps}` };
}

/** Minutes as a reader would say them: "an hour", "90 minutes", "2 hours". */
export function duration(minutes: number): string {
  if (minutes === 60) return "an hour";
  if (minutes > 60 && minutes % 60 === 0) return plural(minutes / 60, "hour");
  return plural(minutes, "minute");
}

function percent(rate: number): string {
  const p = rate * 100;
  return `${Number.isInteger(p) ? p : p.toFixed(1)}%`;
}

export function failureSentence(get: Get = getValue): string {
  const rate = get("fail_rate") as number;
  if (rate <= 0) return "No failures";
  return `${percent(rate)} fail, down ${duration(get("downtime") as number)}`;
}

/** A simulated minute as the header's clock: day of the run (from 1) and time of day. */
export function clockText(minute: number): string {
  const m = Math.max(0, Math.floor(minute));
  const pad = (n: number): string => String(n).padStart(2, "0");
  return `Day ${Math.floor(m / 1440) + 1}, ${pad(Math.floor((m % 1440) / 60))}:${pad(m % 60)}`;
}

/** Any setting's value as a short line of text, for a tooltip or a button face. */
export function valueText(v: Value): string {
  if (v === null) return "None";
  if (Array.isArray(v)) return v.map((x) => +x.toFixed(3)).join(", ");
  if (typeof v !== "object") return String(v);
  const fields = Object.entries(v.params).map(([k, x]) => `${k} ${+x.toFixed(3)}`);
  return `${v.type[0].toUpperCase()}${v.type.slice(1)}, ${fields.join(", ")}`;
}

/** The face of a setting's button in All settings: "Constant, 5 min" for a time, "Evenly" for
 * a count shape that is not set (the range is then drawn evenly), else the value itself. */
export function valueFace(s: Setting, v: Value): string {
  if (s.kind !== "distribution") return valueText(v);
  if (v === null) return "Evenly";
  const d = v as DistValue;
  const minutes = s.group === "Timing" ? " min" : "";
  return d.type === "constant" ? `Constant, ${+d.params.value.toFixed(3)}${minutes}` : valueText(v);
}
