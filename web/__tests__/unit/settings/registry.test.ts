// The registry against the Rust sources it describes. It reads the .rs files rather than a
// copy of them, so a field added to `Parameters`, or a default changed in defaults.rs, fails
// here instead of leaving All settings quietly incomplete or wrong.
import { describe, it, expect } from "vitest";
import { readFileSync } from "fs";
import { resolve } from "path";
import { BAKED_KEYS, PARAM_KEYS, SETTINGS, fitNumber, setting } from "../../../lib/settings/registry.js";
import { GROUPS, type DistValue } from "../../../lib/settings/types.js";
import { SCHEDULER_GROUPS, SCHEDULER_NAMES, ruleName } from "../../../lib/settings/schedulers.js";

const rust = (path: string): string => readFileSync(resolve(__dirname, "../../../../", path), "utf8");

function parametersFields(): string[] {
  const src = rust("crates/model/src/parameters/types.rs");
  const body = src.slice(src.indexOf("pub struct Parameters {"), src.indexOf("impl Parameters"));
  return [...body.matchAll(/^\s*pub (\w+):/gm)].map((m) => m[1]);
}

// `DEFAULT_X` constants and `default_x()` bodies, each reduced to the literal it stands for.
function rustDefaults(): Map<string, string> {
  const src = rust("crates/model/src/parameters/defaults.rs");
  const out = new Map<string, string>();
  for (const m of src.matchAll(/pub const (\w+): [^=]+= ([^;]+);/g)) out.set(m[1], m[2].trim());
  for (const m of src.matchAll(/pub fn (\w+)\(\) -> [^{]+\{\s*([^}]+?)\s*\}/g)) out.set(m[1], m[2].trim());
  return out;
}

function literal(defaults: Map<string, string>, text: string): unknown {
  if (defaults.has(text)) return literal(defaults, defaults.get(text)!);
  if (text === "None") return null;
  const str = text.match(/^"(.*)"\.to_string\(\)$/);
  if (str) return str[1];
  return JSON.parse(text);
}

function rustDefault(defaults: Map<string, string>, key: string): unknown {
  const name = defaults.has(`default_${key}`) ? `default_${key}` : `DEFAULT_${key.toUpperCase()}`;
  expect(defaults.has(name), `no Rust default for ${key}`).toBe(true);
  return literal(defaults, defaults.get(name)!);
}

describe("the settings registry", () => {
  it("has every Parameters field except the deprecated burst_size, service_min, service_max, step_weight_min and step_weight_max, and no other", () => {
    const fields = parametersFields().filter((f) => !["burst_size", "service_min", "service_max", "step_weight_min", "step_weight_max"].includes(f));
    expect(fields.length).toBeGreaterThan(35);
    expect([...PARAM_KEYS].sort()).toEqual([...fields].sort());
    expect(PARAM_KEYS).not.toContain("burst_size");
    expect(PARAM_KEYS).not.toContain("service_max");
    expect(PARAM_KEYS).not.toContain("step_weight_max");
  });

  it("names every key once, in a known group, with a label and a description", () => {
    expect(new Set(SETTINGS.map((s) => s.key)).size).toBe(SETTINGS.length);
    for (const s of SETTINGS) {
      expect(GROUPS, s.key).toContain(s.group);
      expect(s.label.length && s.desc.length, s.key).toBeTruthy();
    }
  });

  it("carries the run flags with their command-line names", () => {
    const flags = SETTINGS.filter((s) => s.scope === "flag").map((s) => s.cli).sort();
    expect(flags).toEqual(["--experiments", "--fidelity", "--lab", "--seed", "--time-budget", "--time-factor"]);
  });

  it("matches every Parameters default in defaults.rs", () => {
    const defaults = rustDefaults();
    for (const key of PARAM_KEYS) {
      const s = setting(key)!;
      if (key === "sim_duration") {
        // `None` means SIM_DURATION_MINUTES, 7 * 24 * 60.
        expect(rustDefault(defaults, key)).toBeNull();
        expect(rust("crates/model/src/parameters/types.rs")).toContain("SIM_DURATION_MINUTES: f64 = 7.0 * 24.0 * 60.0");
        expect(s.def).toBe(10080);
      } else if (s.kind === "distribution" && s.optional) {
        expect(s.def, key).toBeNull();
      } else if (s.kind === "distribution") {
        expect((s.def as DistValue).type).toBe("constant");
        expect((s.def as DistValue).params.value, key).toBe(rustDefault(defaults, key));
      } else {
        expect(s.def, key).toEqual(rustDefault(defaults, key));
      }
    }
  });

  it("matches the run flags' defaults in the CLI", () => {
    expect(rust("src/cli/args.rs")).toMatch(/default_value_t = 42\)\]\s*pub seed: u64/);
    expect(rust("src/cli/args.rs")).toMatch(/default_value = "local"[^\n]*\n\s*pub fidelity/);
    expect(rust("crates/workload/src/protocol/mod.rs")).toContain(`DEFAULT_TIME_FACTOR: f64 = ${setting("time_factor")!.def}.0;`);
    expect(rust("crates/workload/src/protocol/mod.rs")).toContain(`DEFAULT_TIME_BUDGET_SECS: u64 = ${setting("time_budget")!.def};`);
    for (const key of ["seed", "lab", "experiments"]) expect(setting(key)).toBeDefined();
    expect(setting("lab")!.def).toBeNull();
    expect(setting("experiments")!.def).toBeNull();
  });

  it("shows the three graph-shape constants read-only, at their values in plan/draw.rs", () => {
    const dag = rust("crates/workload/src/paths/plan/draw.rs");
    const fixed = SETTINGS.filter((s) => s.scope === "fixed");
    expect(fixed.map((s) => s.key)).toEqual(["CONCURRENT_ROUND_PROB", "CONVERGE_PROB", "MAX_FANOUT"]);
    for (const s of fixed) {
      const m = dag.match(new RegExp(`const ${s.key}: \\w+ = ([\\d.]+);`));
      expect(Number(m![1]), s.key).toBe(s.def);
    }
  });

  it("marks exactly the fleet's baked values", () => {
    expect([...BAKED_KEYS].sort()).toEqual([
      "bpa_num", "dist_balance", "downtime", "fail_rate", "ipb_num", "node_type_ratios",
      "scheduler_type", "seed", "sim_duration", "storage_capacity", "time_budget", "time_factor",
    ]);
  });
});

// docs/ARCHITECTURE.md: 35 schedulers in four registry groups, basic/priority/timing/advanced =
// 6/9/12/8 (rebuild slice 1: critical became a load-only alias; #148 added mixed). `from_name` silently falls
// back to fcfs, so a name missing or misspelled here runs fcfs without any error.
it("offers the 35 registry schedulers, unique, in the 6/9/12/8 groups, each with a name", () => {
  expect(new Set(SCHEDULER_NAMES).size).toBe(35);
  expect(Object.values(SCHEDULER_GROUPS).map((g) => g.length)).toEqual([6, 9, 12, 8]);
  const registry = rust("crates/engine/src/scheduler/registry.rs");
  for (const n of SCHEDULER_NAMES) {
    expect(registry, n).toContain(`"${n}"`);
    expect(ruleName(n), n).not.toBe(n);
  }
});

// A fractional count is not a usize: the engine refused the WHOLE params blob over one, and
// the WASM entry fell back to the command-line defaults. The controls fit a number first.
describe("fitNumber", () => {
  it("rounds a count and clamps to the setting's range", () => {
    expect(fitNumber(setting("bpa_num")!, 5.5)).toBe(6);
    expect(fitNumber(setting("bpa_num")!, 1)).toBe(2);
    expect(fitNumber(setting("samples_max")!, 2.4)).toBe(2);
    expect(fitNumber(setting("fail_rate")!, 1.7)).toBe(1);
    expect(fitNumber(setting("fail_rate")!, 0.025)).toBe(0.025);
  });
});
