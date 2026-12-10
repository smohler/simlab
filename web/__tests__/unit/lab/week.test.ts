import { describe, it, expect, beforeEach } from "vitest";
import type { Results } from "../../../lib/types.js";
import { deadlinesLine, explain, figures, inputsLine, minutes, oneLine, stepsLine } from "../../../lib/week/sentences.js";
import { suggestion, type SuggestInput } from "../../../lib/week/suggest.js";
import { RULES_STATUS } from "../../../lib/settings/schedulers.js";
import { configKey, onRanking, publishRanking, rankingFor, rankingKey, refusalsFor, resetRankings } from "../../../lib/week/ranking.js";

// The approved prototype's "screens on the random layout, greedy" week, a real CLI run (seed 42):
// Avg time 2723.0, Avg idle time 2009.7, Rerouted 132 (14.7%), Facility util 38.2%.
function results(patch: Partial<Results> = {}): Results {
  return {
    total: 900, completed: 900, rerouted: 132, avg_time: 2723.0, avg_idle_time: 2009.7, avg_backlog_time: 4783.8,
    sim_span: 24813, execution_efficiency: 68.4, facility_utilization: 38.2, avg_complexity: 16.7,
    experiments: [], failures: [], timeline: [], ...patch,
  };
}

// The sentences are no longer printed at rest: each is what opens from its figure in the results
// strip (strip.test.ts). Their wording is pinned here, one per figure.
describe("this week as sentences", () => {
  it("says the prototype's sentences for the prototype's run", () => {
    expect(explain(results())).toEqual({
      avg: "All 900 experiments took 2,723.0 minutes on average, arrival to finish, about 45 hours.",
      wait: "2,009.7 of those 2,723.0 minutes were waiting for an instrument.",
      busy: "Instruments were busy 38.2% of the time.",
      rerouted: "132 experiments (14.7%) were rerouted after a failure.",
      exec: "68.4% of the time from first start to finish was work; the rest was transit and waiting.",
    });
  });

  it("says hours only from 600 minutes on", () => {
    expect(explain(results({ avg_time: 599.9 })).avg).not.toContain("hours");
    expect(explain(results({ avg_time: 600 })).avg).toContain(", about 10 hours.");
    expect(explain(results({ avg_time: 164.6, avg_idle_time: 96 })).avg).not.toContain("hours");
  });

  it("takes the reroute share over completed experiments, as the CLI prints it", () => {
    expect(figures(results({ completed: 600, rerouted: 60 })).reroutedPct).toBe(10);
    expect(explain(results({ completed: 600 })).avg).toMatch(/^The 600 of 900 experiments that finished took/);
  });

  it("is grammatical at one and at none", () => {
    expect(explain(results({ rerouted: 1 })).rerouted).toMatch(/^1 experiment \(0\.1%\) was rerouted/);
    expect(explain(results({ rerouted: 0 })).rerouted).toMatch(/^No experiment was rerouted/);
    expect(explain(results({ completed: 0 })).avg).toBe("No experiment finished this week.");
    expect(explain(results({ completed: 0 })).busy).toBe("Instruments were busy 38.2% of the time.");
  });

  it("never prints NaN: a null figure off the wire reads as zero", () => {
    const r = results({ avg_idle_time: null as unknown as number });
    expect(Object.values(explain(r)).join(" ")).not.toMatch(/NaN|null/);
  });

  it("says what the run supplied for its rule, and nothing when it supplied nothing", () => {
    expect(inputsLine(results())).toBe("");
    expect(inputsLine(results({ inputs: [] }))).toBe("");
    const note = "tickets: drawn from [1, 100) for 900 of 900 experiments, because lottery ranks on tickets and the run set none";
    const r = results({ inputs: [{ input: "tickets", source: "drawn", experiments: 900, of: 900, note }] });
    expect(inputsLine(r)).toBe(`Inputs supplied: ${note}.`);
  });

  it("says how many deadlines the week met, and nothing when none carries one", () => {
    expect(deadlinesLine(results())).toBe("");
    expect(deadlinesLine(results({ deadlines: { with: 0, met: 0, missed: 0, max_lateness: 0 } }))).toBe("");
    expect(deadlinesLine(results({ deadlines: { with: 40, met: 40, missed: 0, max_lateness: 0 } }))).toBe("40 of 40 experiments finished by their deadline.");
    const some = results({ deadlines: { with: 1200, met: 1150, missed: 50, max_lateness: 31.25 } });
    expect(deadlinesLine(some)).toBe("1,150 of 1,200 experiments finished by their deadline; 50 missed it, the worst by 31.3 minutes.");
  });

  it("says how many time-sensitive steps ran late and how many visits were given up, and nothing otherwise", () => {
    expect(stepsLine(results())).toBe("");
    expect(stepsLine(results({ time_sensitive: { steps: 0, late: 0, worst_lateness: 0 }, abandoned: 0 }))).toBe("");
    const late = results({ time_sensitive: { steps: 12, late: 3, worst_lateness: 7.25 }, abandoned: 2 });
    expect(stepsLine(late)).toBe("12 time-sensitive steps started, 3 later than max_wait, the worst by 7.3 minutes. 2 visits were given up after repeated failures.");
    expect(stepsLine(results({ time_sensitive: { steps: 4, late: 0, worst_lateness: 0 } }))).toBe("4 time-sensitive steps started, none later than its max_wait.");
  });

  it("has a one-line variant for the Start card and the preview", () => {
    expect(oneLine(results())).toBe("2,723.0 min per experiment, 2,009.7 of it waiting.");
    expect(oneLine(null)).toBe("No week has run yet.");
    expect(minutes(75.25)).toBe("75.3");
  });
});

const base: SuggestInput = { samplesMax: 3, stepsMax: 5, avg: 2723.0, wait: 2009.7, simpleAvg: 164.6, rule: "random", ranking: null };
const simpleWork = { samplesMax: 1, stepsMax: 1 };

// At most one suggestion, and only one worth acting on: a short line, its action, and the
// reasoning kept in `detail` for the info control beside it.
describe("the suggestion", () => {
  it("offers simple assays with the counterfactual when the work is heavier", () => {
    const s = suggestion(base)!;
    expect(s.label).toBe("Try simple assays");
    expect(s.text).toBe("Simple assays average 164.6 min, not 2,723.0.");
    expect(s.detail).toBe("Mostly waiting, and the work is why. With simple assays (1 plate, 1 step) this lab averages 164.6 minutes.");
    expect(s.act).toEqual({ kind: "simple" });
  });

  it("says nothing of simple assays when the work already is, before the extra run is back, or when they are no faster", () => {
    expect(suggestion({ ...base, samplesMax: 1, stepsMax: 2 })?.label).toBe("Try simple assays");
    expect(suggestion({ ...base, ...simpleWork })).toBeNull();
    expect(suggestion({ ...base, simpleAvg: null })).toBeNull();
    expect(suggestion({ ...base, simpleAvg: 3000 })).toBeNull();
    // Within 1% is not worth acting on.
    expect(suggestion({ ...base, simpleAvg: 2700 })).toBeNull();
  });

  it("leaves out the waiting clause when waiting is not most of the time", () => {
    expect(suggestion({ ...base, wait: 100 })!.detail).toMatch(/^With simple assays/);
  });

  it("suggests the fastest rule when it beats the current one by more than 1%, ahead of simple assays", () => {
    const ranking = { random: 2723.0, balanced: 2571.7, lcfs: 23991.4 };
    const s = suggestion({ ...base, ranking })!;
    expect(s.text).toBe("Balanced averages 2,571.7 min, not 2,723.0.");
    expect(s.detail).toBe(`Of the 29 scheduling rules, Balanced is fastest here: 2,571.7 minutes against 2,723.0 with Random. ${RULES_STATUS}`);
    expect(s.label).toBe("Use Balanced");
    expect(s.act).toEqual({ kind: "use-rule", rule: "balanced" });
  });

  it("suggests no rule when nothing beats the current one by more than 1%", () => {
    expect(suggestion({ ...base, ...simpleWork, ranking: { random: 2723.0, balanced: 2700.0 } })).toBeNull();
    expect(suggestion({ ...base, ...simpleWork, ranking: { random: 2500, balanced: 2700 } })).toBeNull();
    // ...and with no rule to suggest, simple assays still may be.
    expect(suggestion({ ...base, ranking: { random: 2500, balanced: 2700 } })?.act).toEqual({ kind: "simple" });
  });

  // S-180: a deployed fleet bakes the rule in, so a faster rule is nothing to act on.
  it("suggests no rule while the rule is locked", () => {
    const ranking = { random: 2723.0, balanced: 2571.7 };
    const ruleLock = "Baked into the deployed fleet; tear it down to change this";
    expect(suggestion({ ...base, ...simpleWork, ranking, ruleLock })).toBeNull();
    expect(suggestion({ ...base, ranking, ruleLock })?.act).toEqual({ kind: "simple" });
  });

  // A file refuses a rule whose required input it lacks; the detail's fastest is then of the
  // rules that ran, and it names the ones that did not.
  it("says its fastest covers only the rules that ran when a file refused some", () => {
    const ranking = { random: 2723.0, balanced: 2571.7 };
    const s = suggestion({ ...base, ranking, refused: ["edf", "lottery"] })!;
    expect(s.detail).toBe(
      `Of the 27 rules that ran (EDF, Lottery did not run), Balanced is fastest here: 2,571.7 minutes against 2,723.0 with Random. ${RULES_STATUS}`,
    );
    expect(s.label).toBe("Use Balanced");
  });

  it("picks the fastest rule, first on a tie, ignoring a missing figure", () => {
    const ranking = { random: 3000, fcfs: 2000, lcfs: 2000, sjf: Number.NaN };
    expect(suggestion({ ...base, ranking })!.act).toEqual({ kind: "use-rule", rule: "fcfs" });
  });
});

describe("rankings by configuration", () => {
  beforeEach(resetRankings);

  it("files one ranking for every rule on the same week, whatever the key order", () => {
    const a = rankingKey({ scheduler_type: "random", bpa_num: 5, ipb_num: 5 }, null, 42);
    const b = rankingKey({ ipb_num: 5, bpa_num: 5, scheduler_type: "heft" }, null, 42);
    expect(a).toBe(b);
    expect(a).not.toBe(rankingKey({ scheduler_type: "random", bpa_num: 6, ipb_num: 5 }, null, 42));
    expect(a).not.toBe(rankingKey({ scheduler_type: "random", bpa_num: 5, ipb_num: 5 }, null, 43));
    expect(configKey({ scheduler_type: "random" }, null, 1)).not.toBe(configKey({ scheduler_type: "heft" }, null, 1));
  });

  it("hands a published ranking to whoever reads that configuration", () => {
    const key = rankingKey({ bpa_num: 5 }, { bench: [] }, 42);
    let heard = 0;
    onRanking(() => heard++);
    expect(rankingFor(key)).toBeNull();
    publishRanking(key, { random: 10 });
    expect(rankingFor(key)).toEqual({ random: 10 });
    expect(refusalsFor(key)).toEqual({});
    expect(heard).toBe(1);
  });

  it("files the rules left out beside the ranking they were left out of", () => {
    const key = rankingKey({ bpa_num: 5 }, null, 42);
    publishRanking(key, { fcfs: 10 }, { edf: "edf needs a deadline on every experiment" });
    expect(refusalsFor(key)).toEqual({ edf: "edf needs a deadline on every experiment" });
  });
});
