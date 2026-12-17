// The batch worker's figures made finite (lib/analysis/protocol.ts `clean`): Rust NaN reaches JSON
// as null and becomes 0, while the lists a summary carries (busy shares, each experiment's time to
// result) cross untouched, for the Start view's answer draws them.
import { describe, expect, it } from "vitest";
import { clean, type Summary } from "../../../lib/analysis/protocol.js";
import { summary } from "./fixtures.js";

describe("a batch run's figures, made finite", () => {
  it("turns a figure the engine could not compute into 0 and keeps every list as it came", () => {
    const lists = { class_use: [{ class: "Single/Long", instruments: 2, busy_pct: 40 }], type_use: [{ class: "Single/Long", type: "Incubator", instruments: 2, busy_pct: 40 }], result_times: [30, 60] };
    const out = clean({ ...summary(), avg_idle_time: null as never, avg_backlog_time: Number.NaN, ...lists }) as Summary;
    expect([out.avg_idle_time, out.avg_backlog_time, out.avg_time]).toEqual([0, 0, 100]);
    expect([out.class_use, out.type_use, out.result_times]).toEqual([lists.class_use, lists.type_use, lists.result_times]);
  });

  it("passes a refusal through", () => {
    expect(clean({ error: "no trash" })).toEqual({ error: "no trash" });
  });
});
