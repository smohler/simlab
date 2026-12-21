// params.json in and out of All settings, and the command line that runs the same thing.
// Import is all or nothing: a partial file changes only what it names, a distribution may be
// minutes or {"type","params"}, and one bad value refuses the whole file with a message
// naming it. Export then import gives back the same store.
import { describe, it, expect, beforeEach } from "vitest";
import { readParamsFile } from "../../../lib/settings/paramsfile.js";
import { buildCommand, importMessage, loadParamsFile, paramsFile } from "../../../lib/settings/params.js";
import { allValues, getValue, resetStore, setLock, setValues } from "../../../lib/settings/store.js";
import type { Value } from "../../../lib/settings/types.js";

beforeEach(() => resetStore());

const error = (text: string): string => {
  const out = readParamsFile(text);
  if (!("error" in out)) throw new Error(`accepted ${text}`);
  return out.error;
};

describe("reading a params.json", () => {
  // Single/Short is the step mix's fourth weight (`parameters/mix.rs`): three read with it at 0.
  it("reads a step mix of three weights with Single/Short at 0, and one of four as written", () => {
    const mix = (text: string) => (readParamsFile(text) as { patch: Record<string, Value> }).patch.class_mix;
    expect(mix('{ "class_mix": [1, 2, 3] }')).toEqual([1, 2, 3, 0]);
    expect(mix('{ "class_mix": [1, 0, 0, 2] }')).toEqual([1, 0, 0, 2]);
    expect(error('{ "class_mix": [1, 2, 3, 4, 5] }')).toContain("three or four numbers");
  });

  it("applies a partial file and leaves every other value where it was", () => {
    const before = allValues();
    const out = loadParamsFile('{ "bpa_num": 7, "fail_rate": 0.05 }');
    expect(out).toEqual({ applied: ["bpa_num", "fail_rate"], ignored: [], kept: [], renamed: [] });
    expect(allValues()).toEqual({ ...before, bpa_num: 7, fail_rate: 0.05 });
  });

  // Rebuild slice 1: greedy was renamed random. An old file still loads, as the rule it now is,
  // and the import line says so. critical (merged into heft, slice 10) loads the same way.
  it("reads the old name greedy as random and says so", () => {
    const out = loadParamsFile('{ "scheduler_type": "greedy" }');
    expect(out).toEqual({ applied: ["scheduler_type"], ignored: [], kept: [], renamed: ['scheduler_type "greedy" as "random"'] });
    expect(getValue("scheduler_type")).toBe("random");
    expect(importMessage(out).text).toBe('Imported 1 setting; read scheduler_type "greedy" as "random", its new name.');
  });

  it("reads the old name critical as heft, the rule it was merged into, and says so", () => {
    const out = loadParamsFile('{ "scheduler_type": "critical" }');
    expect(out).toEqual({ applied: ["scheduler_type"], ignored: [], kept: [], renamed: ['scheduler_type "critical" as "heft"'] });
    expect(getValue("scheduler_type")).toBe("heft");
    expect(importMessage(out).text).toBe('Imported 1 setting; read scheduler_type "critical" as "heft", its new name.');
  });

  it("takes a distribution as minutes or as {type, params}, and an optional one as null", () => {
    loadParamsFile(JSON.stringify({
      single_short_time: 7,
      multi_short_time: { type: "normal", params: { mean: 15, std_dev: 3.75 } },
      samples_distribution: { type: "beta", params: { alpha: 2, beta: 5, min: 1, max: 4 } },
      steps_distribution: null,
    }));
    expect(getValue("single_short_time")).toEqual({ type: "constant", params: { value: 7 } });
    expect(getValue("multi_short_time")).toEqual({ type: "normal", params: { mean: 15, std_dev: 3.75 } });
    expect(getValue("samples_distribution")).toEqual({ type: "beta", params: { alpha: 2, beta: 5, min: 1, max: 4 } });
    expect(getValue("steps_distribution")).toBeNull();
  });

  // Storage got its own time (#129): a file without it times storage by single_short_time, the bin
  // the two shared, as the engine reads it; a file with both keeps each.
  it("reads an older file's single_short_time as storage's time too, and keeps a stated storage_time", () => {
    loadParamsFile('{ "single_short_time": 7 }');
    expect(getValue("storage_time")).toEqual({ type: "constant", params: { value: 7 } });
    loadParamsFile('{ "storage_time": 2, "single_short_time": 9 }');
    expect([getValue("storage_time"), getValue("single_short_time")]).toEqual([
      { type: "constant", params: { value: 2 } }, { type: "constant", params: { value: 9 } },
    ]);
  });

  // Single/Short is the instrument mix's sixth share (`parameters/ratios.rs`): five read it as 0.
  it("reads five instrument shares with Single/Short at 0, and takes a sixth", () => {
    loadParamsFile('{ "node_type_ratios": [0.4, 0.2, 0.2, 0.1, 0.1] }');
    expect(getValue("node_type_ratios")).toEqual([0.4, 0.2, 0.2, 0.1, 0.1, 0]);
    loadParamsFile('{ "node_type_ratios": [0.3, 0.2, 0.2, 0.1, 0.1, 0.1] }');
    expect(getValue("node_type_ratios")).toEqual([0.3, 0.2, 0.2, 0.1, 0.1, 0.1]);
  });

  // A day batch (#75) is a minute, or none: the arrivals spread. Only an optional number takes null.
  it("takes the day batch as a minute or as null, and no other number as null", () => {
    loadParamsFile('{ "day_batch": 480 }');
    expect(getValue("day_batch")).toBe(480);
    loadParamsFile('{ "day_batch": null }');
    expect(getValue("day_batch")).toBeNull();
    expect(error('{ "day_batch": "8am" }')).toBe('day_batch is "8am", not a number');
    expect(error('{ "warmup": null }')).toBe("warmup is null, not a number");
  });

  it("reads the help topic's own example", () => {
    const text = '{\n  "bpa_num": 5,\n  "ipb_num": 5,\n  "samples_min": 2,\n  "samples_max": 3,\n  "multi_short_time": {\n    "type": "normal",\n    "params": { "mean": 15, "std_dev": 3.75 } },\n  "scheduler_type": "balanced"\n}';
    expect(loadParamsFile(text)).toMatchObject({ applied: ["bpa_num", "ipb_num", "samples_min", "samples_max", "multi_short_time", "scheduler_type"] });
  });

  it("ignores, and names, keys a run does not read from params.json", () => {
    const out = loadParamsFile('{ "burst_size": 4, "seed": 9, "lab": "x.toml", "fail_rate": 0.1 }');
    expect(out).toEqual({ applied: ["fail_rate"], ignored: ["burst_size", "seed", "lab"], kept: [], renamed: [] });
    expect(getValue("seed")).toBe(42);
  });

  it("keeps a value a lock holds, and says so", () => {
    setLock("lab", ["bpa_num"], "set by the lab");
    const out = loadParamsFile('{ "bpa_num": 9, "ipb_num": 6 }');
    expect(out).toEqual({ applied: ["ipb_num"], ignored: [], kept: ["bpa_num"], renamed: [] });
    expect(getValue("bpa_num")).toBe(5);
    expect(importMessage(out).text).toBe("Imported 1 setting; kept bpa_num, which the lab or a deployed fleet sets.");
  });
});

describe("refusing a params.json", () => {
  it("refuses text that is not JSON, or JSON that is not one object", () => {
    expect(error("{ bpa_num: 5 }")).toMatch(/^this is not valid JSON \(/);
    expect(error("[1, 2]")).toBe("a settings file is one JSON object, { ... }");
    expect(error("null")).toBe("a settings file is one JSON object, { ... }");
  });

  it("names the setting and what is wrong with its value", () => {
    expect(error('{ "fail_rate": "high" }')).toBe('fail_rate is "high", not a number');
    expect(error('{ "bpa_num": 2.5 }')).toBe("bpa_num is 2.5, not a whole number of 0 or more");
    expect(error('{ "ipb_num": -1 }')).toBe("ipb_num is -1, not a whole number of 0 or more");
    expect(error('{ "priority_max": 300 }')).toBe("priority_max is 300, more than 255");
    expect(error('{ "scheduler_type": "fastest" }')).toBe('scheduler_type is "fastest", not one of the 34 rule names, planned:<rule>, replanned:<rule>, reinserted:<rule>, planned-nd:<rule> or reinserted-nd:<rule>');
    expect(error('{ "node_type_ratios": [0.5, 0.5] }')).toBe("node_type_ratios must be five or six numbers: Storage, Single/Long, Multi/Short, Multi/Long, Trash, then Single/Short (0 if left out)");
    expect(error('{ "node_type_ratios": [0.5, 0.5, 0.5, 0, 0] }')).toBe("node_type_ratios must add up to 1, not 1.5");
  });

  it("names an unknown distribution, a missing field, and a null where one is required", () => {
    expect(error('{ "single_long_time": { "type": "weibull", "params": {} } }'))
      .toBe('single_long_time has distribution type "weibull"; it can be constant, normal, lognormal, beta, uniform, exponential, gamma');
    expect(error('{ "single_long_time": { "type": "beta", "params": { "min": 1, "max": 2 } } }'))
      .toBe('single_long_time needs a number for "alpha" in a beta distribution (it takes alpha, beta, min, max)');
    expect(error('{ "single_long_time": null }')).toBe("single_long_time is null, not minutes or a distribution");
  });

  it("changes nothing when any one value is bad", () => {
    const before = allValues();
    const out = loadParamsFile('{ "bpa_num": 8, "fail_rate": 0.3, "scheduler_type": "nope" }');
    expect(importMessage(out)).toEqual({ text: 'Nothing was imported: scheduler_type is "nope", not one of the 34 rule names, planned:<rule>, replanned:<rule>, reinserted:<rule>, planned-nd:<rule> or reinserted-nd:<rule>.', error: true });
    expect(allValues()).toEqual(before);
  });
});

describe("exporting params.json", () => {
  it("writes Parameters fields only, leaving out a distribution that is not set", () => {
    const file = JSON.parse(paramsFile());
    expect(file).not.toHaveProperty("seed");
    expect(file).not.toHaveProperty("lab");
    expect(file).not.toHaveProperty("MAX_FANOUT");
    expect(file).not.toHaveProperty("samples_distribution");
    expect(file.single_short_time).toEqual({ type: "constant", params: { value: 5 } });
  });

  it("round-trips: export, reset, import gives back the same values", () => {
    const edits: Record<string, Value> = {
      bpa_num: 6, fail_rate: 0.07, scheduler_type: "heft", node_type_ratios: [0.4, 0.2, 0.2, 0.1, 0.05, 0.05],
      single_long_time: { type: "gamma", params: { shape: 4, scale: 7.5 } },
      steps_distribution: { type: "uniform", params: { min: 2, max: 6 } },
    };
    setValues(edits);
    const want = allValues();
    const text = paramsFile();
    resetStore();
    expect(loadParamsFile(text)).toMatchObject({ ignored: [], kept: [], renamed: [] });
    expect(allValues()).toEqual(want);
  });
});

describe("the command line", () => {
  const run = (over: Record<string, Value>, changed: string[] = []) => {
    const values: Record<string, Value> = { seed: 42, lab: null, experiments: null, fidelity: "local", time_factor: 1, time_budget: 0, ...over };
    return buildCommand((k) => values[k], (k) => changed.includes(k));
  };

  it("always states the seed", () => {
    expect(run({})).toBe("simlab -p params.json --seed 42");
    expect(run({ seed: 7 })).toBe("simlab -p params.json --seed 7");
  });

  it("adds the lab file and the experiment file when either is set", () => {
    expect(run({ lab: "small.toml", experiments: "screens-week.json" }))
      .toBe("simlab -p params.json --seed 42 --lab small.toml --experiments screens-week.json");
  });

  it("states the cloud, and its clock flags only there and only when changed", () => {
    expect(run({ time_factor: 5 }, ["time_factor"])).toBe("simlab -p params.json --seed 42");
    expect(run({ fidelity: "cloud" })).toBe("simlab -p params.json --seed 42 --fidelity cloud");
    expect(run({ fidelity: "cloud", time_factor: 5, time_budget: 120 }, ["time_factor", "time_budget"]))
      .toBe("simlab -p params.json --seed 42 --fidelity cloud --time-factor 5 --time-budget 120");
  });

  it("quotes a file name a shell would split", () => {
    expect(run({ lab: "my lab's file.toml" })).toBe("simlab -p params.json --seed 42 --lab 'my lab'\\''s file.toml'");
  });
});
