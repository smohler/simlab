import { describe, it, expect } from "vitest";
import { mountReadout, updateReadout, type Live } from "../../apps/render/readout";
import type { Results } from "../../lib/types";

function results(): Results {
  return {
    total: 900, completed: 900, rerouted: 36, avg_time: 9.6, sim_span: 10080,
    execution_efficiency: 70, facility_utilization: 55, avg_complexity: 13.7,
    experiments: [], failures: [], timeline: [],
  };
}

const live: Live = {
  done: 468, rerouted: 36, avg: 9.6, arrived: 472,
  total: 900, time: 4930, simSpan: 10080, speed: 100,
};

const readout = () => mountReadout(document.createElement("div"));

describe("readout sidebar", () => {
  it("renders metrics from results and progress from live, without recomputing", () => {
    const el = readout();
    updateReadout(el, results(), live);
    expect(el.textContent).toContain("70.0%");
    expect(el.textContent).toContain("468 / 472 / 900");
    expect(el.textContent).not.toContain("containers");
  });

  // "even if I am viewing from the web I should see more containers deployed": the
  // COUNT the fleet reported, not bpa x ipb — a fleet short of the lab is the fact.
  it("renders the fleet's own container count and startup time", () => {
    const el = readout();
    updateReadout(el, results(), live, { containers_up: 18, startup_secs: 4.25 }, 13);
    // The run's own report wins over the deploy tab's remembered count.
    expect(el.textContent).toContain("containers18");
    expect(el.textContent).not.toContain("containers13");
    expect(el.textContent).toContain("4.3 s real");
  });

  // S-163: the count must not depend on HOW the fleet got up. An adopted fleet carries
  // no `Fleet`, and nobody timed its bring-up, so 0.0 s would read as an instant fleet.
  // `containers13`, not `13`: a bare "13" also matches the complexity cell's 13.7.
  it("renders the deploy tab's count for an adopted fleet, with no startup time", () => {
    const el = readout();
    updateReadout(el, results(), live, undefined, 13);
    expect(el.textContent).toContain("containers13");
    expect(el.textContent).not.toContain("s real");
  });
});
