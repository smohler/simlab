// Shared test inputs for the analysis modules: a base configuration at the command-line
// defaults that matter here, and a run summary built from a few figures.
import type { Base } from "../../../lib/analysis/levers.js";
import type { Summary } from "../../../lib/analysis/protocol.js";

export function base(patch: Partial<Base> = {}, params: Record<string, unknown> = {}): Base {
  return {
    params: {
      bpa_num: 5, ipb_num: 5, total_experiments: 900, storage_capacity: 50, fail_rate: 0.02, dist_balance: 0,
      i2i_time: 0.5, b2b_time: 2.5, scheduler_type: "random",
      storage_time: { type: "constant", params: { value: 5 } },
      single_short_time: { type: "constant", params: { value: 5 } },
      single_long_time: { type: "constant", params: { value: 30 } },
      multi_short_time: { type: "normal", params: { mean: 15, std_dev: 3.75 } },
      multi_long_time: 45,
      ...params,
    },
    lab: null,
    experiments: null,
    seed: 42,
    ...patch,
  };
}

export function summary(s: Partial<Summary> = {}): Summary {
  return {
    total: 900, completed: 900, rerouted: 0, avg_time: 100, avg_idle_time: 10, avg_backlog_time: 0, avg_result_time: 100,
    execution_efficiency: 70, facility_utilization: 40, system_efficiency: 52.9, total_instruments: 25, ...s,
  };
}
