// The params store and what is derived from it: change subscriptions, per-source locks, the
// run's params blob, params.json, the command line, and the spec column's sentences.
import { describe, it, expect, beforeEach } from "vitest";
import {
  PAGE_DEFAULTS, getValue, isChanged, lockOf, lockReason, onStoreChange, resetStore, setLock, setValue, setValues,
} from "../../../lib/settings/store.js";
import { lockBaked } from "../../../lib/baked.js";
import { commandLine, loadParamsFile, paramsFile, runParams } from "../../../lib/settings/params.js";
import { clockText, failureSentence, labSummary, valueText, workSummary } from "../../../lib/settings/summary.js";
import { SETTINGS } from "../../../lib/settings/registry.js";
import { normalizeRatios } from "../../../lib/settings/ratios.js";

beforeEach(() => resetStore());

describe("the store", () => {
  it("starts at the page defaults: the command line's, but a small lab and routine work it copes with", () => {
    expect(PAGE_DEFAULTS).toEqual({
      bpa_num: 5, ipb_num: 7, node_type_ratios: [0.15, 0.3, 0.15, 0.25, 0.15, 0],
      total_experiments: 800, samples_min: 1, samples_max: 2, steps_min: 2, steps_max: 3,
    });
    for (const s of SETTINGS) if (!(s.key in PAGE_DEFAULTS)) expect(getValue(s.key), s.key).toEqual(s.def);
    expect(getValue("single_short_time")).toEqual({ type: "constant", params: { value: 5 } });
    expect(getValue("samples_distribution")).toBeNull();
  });

  // S-166: the page's boot config must be one Parameters::validate accepts — a bench of fewer
  // slots than the ratios ask for types is refused by name.
  it("ships a lab whose bench can hold every class the ratios ask for", () => {
    const asked = (getValue("node_type_ratios") as number[]).filter((r) => r > 0).length;
    expect(asked).toBe(5);
    expect(getValue("ipb_num") as number).toBeGreaterThanOrEqual(asked);
  });

  it("tells listeners which keys moved and who moved them, once per write", () => {
    const heard: [string[], unknown][] = [];
    const off = onStoreChange((keys, origin) => heard.push([keys, origin]));
    setValues({ bpa_num: 6, ipb_num: 7, fail_rate: 0.1 }, "me");
    setValue("bpa_num", 6);
    off();
    setValue("bpa_num", 7);
    expect(heard).toEqual([[["bpa_num", "fail_rate"], "me"]]);
  });

  it("hands out copies, so a caller cannot edit a value behind the store's back", () => {
    (getValue("node_type_ratios") as number[])[0] = 9;
    expect((getValue("node_type_ratios") as number[])[0]).toBe(0.15);
  });

  it("refuses a key it does not hold", () => {
    expect(() => setValue("burst_size", 3)).toThrow(/burst_size/);
  });

  it("holds a lock per source, so freeing one leaves the other", () => {
    setLock("fleet", ["bpa_num", "fail_rate"], "fleet is up");
    setLock("lab", ["bpa_num"], "set by the lab");
    setLock("fleet", ["bpa_num", "fail_rate"], null);
    expect(lockReason("bpa_num")).toBe("set by the lab");
    expect(lockReason("fail_rate")).toBeNull();
  });

  // S-180: the one-click writers (Use <rule>, a ranking row, a Compare closing) write here, not
  // through a disabled control, so the store itself refuses a key a deployed fleet holds.
  it("refuses a locked key, whoever writes it, and writes the rest", () => {
    lockBaked(true);
    expect(setValues({ scheduler_type: "sjf", samples_max: 4 })).toEqual(["scheduler_type"]);
    expect([getValue("scheduler_type"), getValue("samples_max")]).toEqual(["fcfs", 4]);
    lockBaked(false);
    expect(setValue("scheduler_type", "sjf")).toEqual([]);
    expect(getValue("scheduler_type")).toBe("sjf");
    expect(lockOf(["samples_max", "scheduler_type"])).toBeNull();
  });

  it("measures a change against the command-line default, not the page's", () => {
    expect(isChanged("bpa_num")).toBe(true);
    expect(isChanged("fail_rate")).toBe(false);
  });
});

// docs/ARCHITECTURE.md: deadlines are live at default config (slack 60 < 480); tickets, service
// times, priority and periodic recurrence default OFF (`*_max <= *_min`).
it("starts every scheduler-input stream OFF except deadlines", () => {
  for (const s of ["priority", "ticket"])
    expect(getValue(`${s}_max`) as number, s).toBeLessThanOrEqual(getValue(`${s}_min`) as number);
  expect([getValue("deadline_slack_min"), getValue("deadline_slack_max")]).toEqual([60, 480]);
  expect(getValue("periodic_experiments")).toBe(0);
});

describe("what leaves the page", () => {
  it("posts every Parameters field but the two only --simple reads", () => {
    const p = runParams();
    expect(p).not.toHaveProperty("samples");
    expect(p).not.toHaveProperty("seed");
    expect(p.bpa_num).toBe(5);
    expect(p.samples_distribution).toBeNull();
  });

  it("round-trips params.json, ignoring what simlab -p would not read", () => {
    setValues({ fail_rate: 0.3, scheduler_type: "edf" });
    const text = paramsFile();
    expect(JSON.parse(text)).not.toHaveProperty("samples_distribution");
    resetStore();
    const out = loadParamsFile(text.replace("{", '{ "burst_size": 4, "seed": 9,'));
    expect(out).toMatchObject({ ignored: ["burst_size", "seed"] });
    expect(getValue("fail_rate")).toBe(0.3);
    expect(getValue("scheduler_type")).toBe("edf");
    expect(loadParamsFile("[1]")).toBe("a settings file is one JSON object, { ... }");
  });

  it("writes the command line with the seed always and other flags only when changed", () => {
    expect(commandLine()).toBe("simlab -p params.json --seed 42");
    setValues({ seed: 7, lab: "small.toml", time_factor: 1 });
    expect(commandLine()).toBe("simlab -p params.json --seed 7 --lab small.toml");
  });
});

describe("the spec column's one-liners", () => {
  // One tight line each (user, 2026-11-29: "keep that mindset on what is statically displayed").
  it("describes the random layout, the work and the failures in a line each", () => {
    // Staffed 08:00 to 18:00 by default, so the line says so.
    expect(labSummary(null).text).toBe("5 benches of 7 · mixed · 8–18");
    expect(workSummary().text).toBe("800 a week · 1–2 plates · 2–3 steps");
    expect(failureSentence()).toBe("2% fail, down an hour");
  });

  it("says the hours of a lab that closes", () => {
    setValues({ open_hour: 8.5, close_hour: 18 });
    expect(labSummary(null).text).toBe("5 benches of 7 · mixed · 8:30–18");
    setValues({ close_hour: 8.5 });
    expect(labSummary(null).text).toBe("5 benches of 7 · mixed");
  });

  it("follows the store", () => {
    setValues({ dist_balance: 1, samples_min: 1, samples_max: 1, steps_min: 3, steps_max: 3, sim_duration: 4320, fail_rate: 0.005, downtime: 120 });
    expect(labSummary(null).text).toBe("5 benches of 7 · specialized · 8–18");
    expect(workSummary().text).toBe("800 over 3 days · 1 plate · 3 steps");
    expect(failureSentence()).toBe("0.5% fail, down 2 hours");
    setValues({ dist_balance: 0.5, fail_rate: 0 });
    expect(labSummary(null).text).toBe("5 benches of 7 · partly specialized · 8–18");
    expect(failureSentence()).toBe("No failures");
  });

  it("writes any value as a short line", () => {
    expect(valueText(null)).toBe("None");
    expect(valueText([0.2, 0.2, 0.6])).toBe("0.2, 0.2, 0.6");
    expect(valueText({ type: "normal", params: { mean: 15, std_dev: 3.75 } })).toBe("Normal, mean 15, std_dev 3.75");
    expect(valueText("random")).toBe("random");
  });

  it("tells the time of the run as a day and a clock", () => {
    expect(clockText(0)).toBe("Day 1, 00:00");
    expect(clockText(3 * 1440 + 9 * 60 + 10.7)).toBe("Day 4, 09:10");
  });

  it("describes a declared lab by its own count", () => {
    const s = labSummary({ name: "Small Screening Lab", benches: 3, instruments: 13 });
    expect(s).toEqual({ title: "Small Screening Lab", mode: "Exact", text: "3 benches, 13 named instruments · 8–18" });
  });

  it("names a declared lab's few benches, as the prototype's card does", () => {
    const lab = { name: "Small Screening Lab", benches: 3, instruments: 13 };
    expect(labSummary({ ...lab, benchNames: ["Prep", "Incubation", "Readout"] }).text).toBe(
      "3 benches, 13 named instruments: Prep, Incubation and Readout · 8–18",
    );
    expect(labSummary({ ...lab, benchNames: ["Bench 1", "Bench 2", "Bench 3"] }).text).toBe("3 benches, 13 named instruments · 8–18");
    const five = ["A", "B", "C", "D", "E"];
    expect(labSummary({ ...lab, benches: 5, benchNames: five }).text).toBe("5 benches, 13 named instruments · 8–18");
  });
});

describe("normalizeRatios", () => {
  const sum = (a: number[]) => a.reduce((x, y) => x + y, 0);

  it("scales any vector to sum 1, treating negatives and NaN as zero", () => {
    const r = normalizeRatios([-5, 1, NaN, 3, 0]);
    expect(sum(r)).toBeCloseTo(1, 9);
    expect(r.slice(0, 4)).toEqual([0, 0.25, 0, 0.75]);
  });

  it("falls back to an even split when all zero", () => {
    expect(normalizeRatios([0, 0, 0, 0, 0])).toEqual([0.2, 0.2, 0.2, 0.2, 0.2]);
  });
});
