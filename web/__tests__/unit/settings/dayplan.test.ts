// A planned day on the page (issue #83): the rule's name carries the planner and the repair, as
// the command line takes it; CP-SAT only where the desktop app's server has it, and its runs go
// to that server; the plan's figures beside what happened, opened from the results strip.
import { describe, it, expect, afterEach } from "vitest";
import { readFileSync } from "fs";
import { resolve } from "path";
import { hasCpSat, isKnownRule, needsServer, ruleOf, splitRule } from "../../../lib/settings/dayplan.js";
import { FORM_LABELS } from "../../../lib/settings/planlabels.js";
import { readParamsFile } from "../../../lib/settings/paramsfile.js";
import { ruleLabel, ruleName } from "../../../lib/settings/schedulers.js";
import { settingShown } from "../../../lib/staticmode.js";
import { computeRoute } from "../../../apps/render/computeroute.js";
import { strip } from "../../../lib/week/strip.js";
import type { Results } from "../../../lib/types.js";

const app = (cpsat: boolean): void => void ((globalThis as { simlabCpSat?: boolean }).simlabCpSat = cpsat);
afterEach(() => delete (globalThis as { simlabCpSat?: boolean }).simlabCpSat);

describe("a planned day's name", () => {
  it("splits into its planner and repair and composes back", () => {
    expect(splitRule("srtf")).toEqual({ rule: "srtf", planner: "none", repair: "shift" });
    expect(splitRule("planned:edf")).toEqual({ rule: "edf", planner: "rule", repair: "shift" });
    expect(splitRule("replanned:cpsat", "heft")).toEqual({ rule: "heft", planner: "cpsat", repair: "replan" });
    expect(splitRule("reinserted:ldr")).toEqual({ rule: "ldr", planner: "rule", repair: "insert" });
    expect(splitRule("planned-nd:ldr")).toEqual({ rule: "ldr", planner: "rule", repair: "shift-nd" });
    expect(splitRule("reinserted-nd:cpsat", "edf")).toEqual({ rule: "edf", planner: "cpsat", repair: "insert-nd" });
    const names = ["srtf", "planned:edf", "replanned:heft", "reinserted:prw", "planned:cpsat", "replanned:cpsat", "reinserted:cpsat", "planned-nd:sjf", "reinserted-nd:ewr", "planned-nd:cpsat", "reinserted-nd:cpsat"];
    for (const name of names) expect(ruleOf(splitRule(name))).toBe(name);
    expect(ruleOf({ rule: "srtf", planner: "none", repair: "replan" })).toBe("srtf");
  });

  it("offers CP-SAT only where the app's server has it, and sends its runs there", () => {
    expect(hasCpSat()).toBe(false);
    expect([isKnownRule("replanned:srtf"), isKnownRule("reinserted:srtf"), isKnownRule("planned:cpsat"), isKnownRule("reinserted:nosuch")]).toEqual([true, true, false, false]);
    expect([isKnownRule("planned-nd:srtf"), isKnownRule("reinserted-nd:srtf"), isKnownRule("replanned-nd:srtf"), isKnownRule("reinserted-nd:cpsat")]).toEqual([true, true, false, false]);
    expect(settingShown("plan_objective") || settingShown("plan_budget")).toBe(false);
    app(true);
    expect(isKnownRule("planned:cpsat") && settingShown("plan_budget")).toBe(true);
    const light = { total_experiments: 100, bpa_num: 5, ipb_num: 5 };
    expect([needsServer("planned:srtf"), needsServer("replanned:cpsat")]).toEqual([false, true]);
    expect(computeRoute({ ...light, scheduler_type: "planned:srtf" })).toBe("wasm");
    expect(computeRoute({ ...light, scheduler_type: "planned:cpsat" })).toBe("server");
  });

  it("is read from a params.json as the command line reads it, CP-SAT refused on the web page", () => {
    expect(readParamsFile('{ "scheduler_type": "replanned:srtf" }')).toMatchObject({ patch: { scheduler_type: "replanned:srtf" } });
    const out = readParamsFile('{ "scheduler_type": "planned:cpsat" }');
    expect("error" in out && out.error).toContain("CP-SAT plans only in the desktop app and the command line");
  });

  it("is named and labelled as the command line labels it", () => {
    expect([ruleName("planned:srtf"), ruleName("replanned:cpsat"), ruleName("reinserted:srtf"), ruleName("srtf")]).toEqual(["SRTF, planned", "CP-SAT, re-planned", "SRTF, repaired by insertion", "SRTF"]);
    expect([ruleName("planned-nd:srtf"), ruleName("reinserted-nd:cpsat")]).toEqual(["SRTF, planned, non-delay", "CP-SAT, repaired by insertion, non-delay"]);
    const rust = readFileSync(resolve(__dirname, "../../../../crates/analysis/src/report/descs.rs"), "utf8");
    const desc = (c: string) => JSON.parse(`"${rust.match(new RegExp(`const ${c}: &str = "((?:[^"\\\\]|\\\\.)*)";`))![1]}"`);
    expect(FORM_LABELS).toEqual({
      "planned:": desc("PLANNED_DESC"), "replanned:": desc("REPLANNED_DESC"),
      "planned:cpsat": desc("PLANNED_CPSAT_DESC"), "replanned:cpsat": desc("REPLANNED_CPSAT_DESC"),
      "reinserted:": desc("REINSERTED_DESC"), "reinserted:cpsat": desc("REINSERTED_CPSAT_DESC"),
      "planned-nd:": desc("PLANNED_ND_DESC"), "reinserted-nd:": desc("REINSERTED_ND_DESC"),
    });
    expect([ruleLabel("planned-nd:srtf"), ruleLabel("reinserted-nd:cpsat")]).toEqual([desc("PLANNED_ND_DESC"), desc("REINSERTED_ND_DESC")]);
    expect([ruleLabel("planned:srtf"), ruleLabel("replanned:cpsat"), ruleLabel("reinserted:edf")]).toEqual([desc("PLANNED_DESC"), desc("REPLANNED_CPSAT_DESC"), desc("REINSERTED_DESC")]);
  });
});

function results(patch: Partial<Results> = {}): Results {
  return {
    total: 900, completed: 900, rerouted: 20, avg_time: 640, avg_idle_time: 500, avg_backlog_time: 0, sim_span: 2200,
    execution_efficiency: 60, facility_utilization: 40, avg_complexity: 4, experiments: [], failures: [], timeline: [],
    avg_result_time: 642.1, makespan: 1717.5, ...patch,
  };
}

describe("the plan beside what happened", () => {
  it("is a chip that opens the plan's figures and the run's", () => {
    const plan = { planner: "srtf", result_time: 619.9, makespan: 1570.5, replans: 3 };
    const chip = strip(results({ plan })).chips.find((c) => c.key === "plan")!;
    expect(chip.say).toBe("Planned by SRTF at the start of the day, and planned again 3 times at failures.");
    const repaired = strip(results({ plan: { ...plan, repair: "insertion" } })).chips.find((c) => c.key === "plan")!;
    expect(repaired.say).toBe("Planned by SRTF at the start of the day, and repaired by insertion 3 times at failures.");
    expect(chip.table).toEqual({
      head: ["", "Planned", "Happened"],
      rows: [["Time to result, mean", "10.3 h", "10.7 h"], ["Makespan", "26.2 h", "28.6 h"]],
      more: "",
    });
  });

  it("says when a figure is missing, and is absent for a rule that decides as it goes", () => {
    const plan = { planner: "cpsat", result_time: null, makespan: null, replans: 1 };
    const chip = strip(results({ plan, makespan: undefined })).chips.find((c) => c.key === "plan")!;
    expect(chip.say).toContain("Planned by CP-SAT");
    expect(chip.say).toContain("once");
    expect(chip.table.rows[1]).toEqual(["Makespan", "none", "none"]);
    expect(strip(results()).chips.some((c) => c.key === "plan")).toBe(false);
  });
});
