import { describe, it, expect } from "vitest";
import { fastestRule, rankRows, rankingJobs, refusedRows, rulesThatRan, toCells, toRanking, toRefusals } from "../../../lib/analysis/rank.js";
import { SCHEDULER_NAMES } from "../../../lib/settings/schedulers.js";
import { base, summary } from "./fixtures.js";

describe("ranking all 35 rules", () => {
  it("runs the same week once under every rule", () => {
    const jobs = rankingJobs(base());
    expect(jobs.map((j) => j.params.scheduler_type)).toEqual(SCHEDULER_NAMES);
    expect(new Set(jobs.map((j) => j.seed))).toEqual(new Set([42]));
  });

  it("keeps each rule's average and leaves out a run that was refused or finished nothing", () => {
    const outs = SCHEDULER_NAMES.map((_, i) => summary({ avg_result_time: 100 + i }));
    outs[1] = { error: "no" } as never;
    outs[2] = summary({ completed: 0 });
    const r = toRanking(outs);
    expect(Object.keys(r)).toHaveLength(SCHEDULER_NAMES.length - 2);
    expect(r.random).toBe(100);
    expect("fcfs" in r).toBe(false);
  });

  // In a workcell lab nearly all the waiting is at the gate, before admission: `avg_time` is the
  // same under every rule there, and only time to result tells them apart.
  it("ranks on time to result, the gate's wait included, not on time from admission", () => {
    const outs = SCHEDULER_NAMES.map((_, i) => summary({ avg_time: 96, avg_backlog_time: 300 - i, avg_result_time: 396 - i }));
    const r = toRanking(outs);
    expect(r[SCHEDULER_NAMES[0]]).toBe(396);
    expect(fastestRule(r)).toBe(SCHEDULER_NAMES[SCHEDULER_NAMES.length - 1]);
  });

  it("carries the lab's one-batch cells from the first run that ran", () => {
    const outs = SCHEDULER_NAMES.map(() => summary({ one_batch_cells: ["cell"] }));
    outs[0] = { error: "no" } as never;
    expect(toCells(outs)).toEqual(["cell"]);
    expect(toCells(SCHEDULER_NAMES.map(() => summary({})))).toEqual([]);
  });

  // An experiment file refuses, by name, a rule whose required input it does not declare. The
  // ranking must carry that rule and the engine's message out, never just drop it.
  it("names each rule left out of the ranking with the reason it did not run", () => {
    const outs = SCHEDULER_NAMES.map((_, i) => summary({ avg_result_time: 100 + i }));
    const edf = SCHEDULER_NAMES.indexOf("edf");
    const why = "edf needs a deadline on every experiment; 2 of 4 have none (ids 1, 3); declare \"deadline\" in the file";
    outs[edf] = { error: why } as never;
    outs[2] = summary({ completed: 0 });
    const left = toRefusals(outs);
    expect(left).toEqual({ edf: why, [SCHEDULER_NAMES[2]]: "finished no experiment this week" });
    expect("edf" in toRanking(outs)).toBe(false);
    expect(refusedRows(left).find((r) => r.rule === "edf")).toEqual({ rule: "edf", name: "EDF", why });
    expect(rulesThatRan(left)).toBe("the 33 rules that ran");
  });

  it("says a ranking covers every rule only when every rule ran", () => {
    const outs = SCHEDULER_NAMES.map(() => summary({}));
    expect(toRefusals(outs)).toEqual({});
    expect(rulesThatRan({})).toBe("every rule");
    expect(toRefusals([undefined])).toEqual({});
  });

  it("lists fastest first with bars against the slowest, the rule in use marked", () => {
    const rows = rankRows({ random: 200, heft: 100, lcfs: 1000 }, "random");
    expect(rows.map((r) => [r.name, r.group, r.avg, r.pct, r.current])).toEqual([
      ["HEFT", "Advanced", "100.0 min", 10, false],
      ["Random", "Basic", "200.0 min", 20, true],
      ["LCFS", "Basic", "1,000.0 min", 100, false],
    ]);
  });

  it("breaks a tie in registry order", () => {
    expect(fastestRule({ heft: 5, fcfs: 5, lcfs: 9 })).toBe("fcfs");
    expect(fastestRule({})).toBeNull();
  });
});
