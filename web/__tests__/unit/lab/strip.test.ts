// The results strip: the week as ONE row of numbers, each opening the sentence that explains it,
// replacing the sentences that used to sit under the lab at rest (user, 2026-11-29).
import { describe, it, expect, beforeEach } from "vitest";
import type { Results, SimOutput } from "../../../lib/types.js";
import { strip } from "../../../lib/week/strip.js";
import { deadlinesLine, explain, inputsLine, stepsLine } from "../../../lib/week/sentences.js";
import { mountWeek, paintWeek } from "../../../apps/render/shell/week.js";
import type { RenderState } from "../../../apps/render/state.js";

// The prototype's week (week.test.ts): avg 2723.0, idle 2009.7, rerouted 132 of 900, util 38.2%.
function results(patch: Partial<Results> = {}): Results {
  return {
    total: 900, completed: 900, rerouted: 132, avg_time: 2723.0, avg_idle_time: 2009.7, avg_backlog_time: 4783.8,
    sim_span: 24813, execution_efficiency: 68.4, facility_utilization: 38.2, avg_complexity: 16.7,
    experiments: [], failures: [], timeline: [], ...patch,
  };
}

const values = (r: Results | null) => strip(r).figures.map((f) => [f.key, f.value, f.label]);

describe("what the strip says", () => {
  it("shows the four key numbers of the prototype's week", () => {
    expect(values(results())).toEqual([
      ["avg", "45.4 h", "average"],
      ["wait", "73.8%", "waiting"],
      ["busy", "38.2%", "busy"],
      ["exec", "68.4%", "efficient"],
      ["rerouted", "14.7%", "rerouted"],
    ]);
    expect(strip(results()).note).toBe("");
  });

  it("opens each number on its own sentence", () => {
    const said = explain(results());
    expect(strip(results()).figures.map((f) => f.say)).toEqual([said.avg, said.wait, said.busy, said.exec, said.rerouted]);
  });

  // Balance was cut from the strip (#11); Compare still plots it.
  it("never shows balance, even when the run carries it, and lists each class under busy", () => {
    const r = results({ system_efficiency: 51.1, class_use: [
      { class: "Single/Long", instruments: 20, busy_pct: 15.1 }, { class: "Multi/Short", instruments: 10, busy_pct: 60 } ] });
    const f = strip(r).figures;
    expect(f.map((x) => x.key)).toEqual(["avg", "wait", "busy", "exec", "rerouted"]);
    expect(f.find((x) => x.key === "busy")!.lines).toEqual(["Single/Long: 20 instruments, 15.1% busy", "Multi/Short: 10 instruments, 60.0% busy"]);
  });

  it("lists a typed class by its types, and leaves the others as they were", () => {
    const r = results({
      class_use: [{ class: "Single/Long", instruments: 11, busy_pct: 30 }, { class: "Multi/Short", instruments: 1, busy_pct: 60 }],
      type_use: [{ class: "Single/Long", type: "Incubator", instruments: 8, busy_pct: 15.1 }, { class: "Single/Long", type: "Plate reader", instruments: 1, busy_pct: 93 },
        { class: "Single/Long", type: null, instruments: 2, busy_pct: 4 }, { class: "Multi/Short", type: null, instruments: 1, busy_pct: 60 }],
    });
    expect(strip(r).figures.find((x) => x.key === "busy")!.lines).toEqual([
      "Incubator: 8 instruments, 15.1% busy", "Plate reader: 1 instrument, 93.0% busy", "Other Single/Long: 2 instruments, 4.0% busy", "Multi/Short: 1 instrument, 60.0% busy",
    ]);
  });

  const entry = (name: string, avg: number, withDue = 0) => ({
    entry: 0, name, experiments: 400, avg_result_time: avg, p90_result_time: 2 * avg, avg_wait_time: avg / 4,
    deadlines: { with: withDue, met: withDue / 2, missed: withDue / 2, max_lateness: 1 },
  });

  it("offers each experiment's own figures only when the week names any", () => {
    expect(strip(results({ by_experiment: [] })).chips).toEqual([]);
    const chip = strip(results({ by_experiment: [entry("Viability", 100, 400), entry("Prep", 1200)] })).chips[0];
    expect(chip.label).toBe("by experiment");
    expect(chip.table).toEqual({
      head: ["Experiment", "Count", "Average", "90% within", "Waiting", "On time"], more: "",
      rows: [["Viability", "400", "100.0 min", "200.0 min", "25.0%", "200/400"], ["Prep", "400", "20.0 h", "40.0 h", "25.0%", ""]],
    });
    const many = strip(results({ by_experiment: Array.from({ length: 15 }, (_, i) => entry(`E${i}`, 10)) })).chips[0].table!;
    expect([many.rows.length, many.more, many.head.includes("On time")]).toEqual([12, "and 3 more", false]);
  });

  it("says a refusal in place of figures, never beside an old lab's numbers", () => {
    const s = strip(results(), "the lab has no Multi/Long instrument");
    expect(s.figures).toEqual([]);
    expect(s.note).toBe("the lab has no Multi/Long instrument");
  });

  it("says the average in hours only once it is long, as the sentences do", () => {
    const avg = (avg_time: number) => strip(results({ avg_time })).figures[0].value;
    expect(avg(164.6)).toBe("164.6 min");
    expect(avg(599.9)).toBe("599.9 min");
    expect(avg(600)).toBe("10.0 h");
  });

  it("adds deadlines as N/M on time only when the week has them", () => {
    expect(values(results()).map(([k]) => k)).not.toContain("deadlines");
    const r = results({ deadlines: { with: 1200, met: 1150, missed: 50, max_lateness: 31.25 } });
    const d = strip(r).figures.at(-1)!;
    expect([d.key, d.value, d.label]).toEqual(["deadlines", "1,150/1,200", "on time"]);
    expect(d.say).toBe(deadlinesLine(r));
    expect(values(results({ deadlines: { with: 0, met: 0, missed: 0, max_lateness: 0 } })).map(([k]) => k)).not.toContain("deadlines");
  });

  it("says inputs supplied and time-sensitive steps as chips that open their full line", () => {
    expect(strip(results()).chips).toEqual([]);
    const note = "tickets: drawn from [1, 100) for 900 of 900 experiments";
    const r = results({
      inputs: [{ input: "tickets", source: "drawn", experiments: 900, of: 900, note }],
      time_sensitive: { steps: 12, late: 3, worst_lateness: 7.25 }, abandoned: 2,
    });
    expect(strip(r).chips).toEqual([
      { key: "inputs", label: "1 input supplied", say: inputsLine(r) },
      { key: "steps", label: "3 late steps, 2 visits given up", say: stepsLine(r) },
    ]);
    expect(strip(results({ time_sensitive: { steps: 4, late: 0, worst_lateness: 0 } })).chips[0].label).toBe("4 time-sensitive steps");
  });

  it("says why there are no numbers when there are none", () => {
    expect(strip(null)).toEqual({ note: "No week has run yet.", figures: [], chips: [] });
    const none = strip(results({ completed: 0 }));
    expect(none.note).toBe("No experiment finished this week.");
    expect(none.figures.map((f) => f.key)).toEqual(["busy"]);
  });

  it("never shows NaN for a null figure off the wire", () => {
    const r = results({ avg_idle_time: null as unknown as number, facility_utilization: null as unknown as number });
    expect(JSON.stringify(strip(r))).not.toMatch(/NaN|null/);
  });
});

function state(r: Results | null): RenderState {
  const simData = r ? ({ graph: { nodes: [], edges: [] }, results: r } as SimOutput) : null;
  return { simData, layout: null, simTime: 0, speed: 10, playing: false, lastFrame: 0, viewMode: "2d", nodeR: 7, dotR: 4, owner: "local" };
}

describe("the strip on the page", () => {
  let host: HTMLElement;
  beforeEach(() => {
    document.body.replaceChildren();
    document.body.click();
    host = document.body.appendChild(document.createElement("div"));
    mountWeek(host);
  });

  const figs = () => [...host.querySelectorAll<HTMLButtonElement>("button.fig")];

  it("is one row of figure buttons, each closed at rest and opening its sentence on click", () => {
    paintWeek(state(results()));
    expect(figs().map((b) => b.querySelector(".fig-val")!.textContent)).toEqual(["45.4 h", "73.8%", "38.2%", "68.4%", "14.7%"]);
    // No sentence is on the page until it is asked for.
    expect(host.querySelectorAll(".pop-panel:not([hidden])")).toHaveLength(0);
    const wait = figs()[1];
    expect(wait.getAttribute("aria-expanded")).toBe("false");
    wait.click();
    expect(wait.getAttribute("aria-expanded")).toBe("true");
    const panel = document.getElementById(wait.getAttribute("aria-controls")!)!;
    expect(panel.hidden).toBe(false);
    expect(panel.textContent).toBe(explain(results()).wait);
    document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
    expect(panel.hidden).toBe(true);
    expect(document.activeElement).toBe(wait);
  });

  it("shows the inputs-supplied chip, expanding to the full line", () => {
    const note = "tickets: drawn from [1, 100) for 900 of 900 experiments";
    const r = results({ inputs: [{ input: "tickets", source: "drawn", experiments: 900, of: 900, note }] });
    paintWeek(state(r));
    const chip = host.querySelector<HTMLButtonElement>("button.chip")!;
    expect(chip.textContent).toBe("1 input supplied");
    chip.click();
    expect(document.getElementById(chip.getAttribute("aria-controls")!)!.textContent).toBe(inputsLine(r));
  });

  it("opens the by-experiment table from its chip", () => {
    const deadlines = { with: 0, met: 0, missed: 0, max_lateness: 0 };
    paintWeek(state(results({ by_experiment: [{ entry: 0, name: "Viability", experiments: 4, avg_result_time: 100, p90_result_time: 180, avg_wait_time: 25, deadlines }] })));
    const chip = host.querySelector<HTMLButtonElement>("button.chip")!;
    chip.click();
    const panel = document.getElementById(chip.getAttribute("aria-controls")!)!;
    expect([...panel.querySelectorAll("td")].map((c) => c.textContent)).toEqual(["Viability", "4", "100.0 min", "180.0 min", "25.0%"]);
  });

  it("lists each class in the busy panel and swaps old figures for a refusal", () => {
    const r = results({ class_use: [{ class: "Multi/Long", instruments: 4, busy_pct: 12.5 }] });
    paintWeek(state(r));
    const busy = figs()[2];
    busy.click();
    expect(document.getElementById(busy.getAttribute("aria-controls")!)!.textContent).toContain("Multi/Long: 4 instruments, 12.5% busy");
    const refused = { ...state(null), runError: "the lab has no Multi/Long instrument: add one or set its step mix weight (class_mix) to 0" };
    paintWeek(refused);
    expect(figs()).toHaveLength(0);
    expect(host.querySelector(".strip-note")!.textContent).toBe(refused.runError);
  });

  it("says no run on the Start card, only why one was refused; the preview keeps its line", () => {
    const preview = document.body.appendChild(Object.assign(document.createElement("p"), { id: "preview-line" }));
    const card = document.body.appendChild(Object.assign(document.createElement("p"), { id: "start-refusal", hidden: true }));
    paintWeek(state(results()));
    expect([card.hidden, card.textContent]).toEqual([true, ""]);
    expect(preview.textContent).toBe("2,723.0 min per experiment, 2,009.7 of it waiting.");
    const why = "the lab has no Multi/Long instrument";
    paintWeek({ ...state(null), runError: why });
    expect([card.hidden, card.textContent, preview.textContent]).toEqual([false, why, why]);
    paintWeek(state(results()));
    expect([card.hidden, card.textContent]).toEqual([true, ""]);
  });

  it("says there is no week yet before one runs, and no suggestion line without one", () => {
    paintWeek(state(null));
    expect(host.querySelector(".strip-note")!.textContent).toBe("No week has run yet.");
    expect(figs()).toHaveLength(0);
    expect(host.querySelector<HTMLElement>(".week-tip")!.hidden).toBe(true);
  });
});
