// The shape of one setting in the registry (registry.ts) and of the values the page's params
// store (store.ts) holds. DOM-free on purpose: the registry, the store and everything derived
// from them (the run's params JSON, the summaries, the command line) are pure data and are
// unit-tested without a page.

/** The groups All settings shows, in the order it shows them (approved wording). */
export const GROUPS = [
  "Lab", "Timing", "Work", "Experiment graphs", "Experiment attributes", "Failures", "Scheduling", "Run",
] as const;

export type Group = (typeof GROUPS)[number];

/** A TimingDistribution as the Rust deserializer takes it (crates/model/src/distributions.rs). */
export interface DistValue {
  type: string;
  params: Record<string, number>;
}

/** What one setting holds. `null` is "none": an absent optional distribution, no file. */
export type Value = number | string | number[] | DistValue | null;

/** How the value is edited, and how it is written into params.json. */
export type Kind = "number" | "distribution" | "ratios" | "mix" | "scheduler" | "file" | "enum";

/**
 * Where the value goes:
 * - `param`: a field of `Parameters` (crates/model/src/parameters/types.rs), written into params.json;
 * - `flag`: a command-line flag (`--seed`, `--lab`, …), never in params.json;
 * - `fixed`: a constant compiled into the engine, shown read-only.
 */
export type Scope = "param" | "flag" | "fixed";

export interface Setting {
  /** Store key: the Parameters field name, the flag's name in snake case, or the constant. */
  key: string;
  group: Group;
  label: string;
  desc: string;
  /** How the command line names it: the params.json key, `--flag`, or the Rust constant. */
  cli: string;
  kind: Kind;
  scope: Scope;
  /** The command-line default (crates/model/src/parameters/defaults.rs, src/cli/args.rs). */
  def: Value;
  step?: number;
  min?: number;
  max?: number;
  /** A whole number (a `usize`/`u8` field, or the `u64` seed): params.json refuses a fraction. */
  int?: boolean;
  /** A value that may be absent: a distribution (`*_distribution`: the range is then the
   * instruction), or a number left empty (`day_batch`: none, the arrivals spread). */
  optional?: boolean;
  options?: readonly string[];
  /** Only read by `simlab --simple`; the page never runs that, so its runs do not send it. */
  simpleOnly?: boolean;
  /** Baked into a deployed fleet's containers (lib/baked.ts): changing it needs a rebuild. */
  baked?: boolean;
}
