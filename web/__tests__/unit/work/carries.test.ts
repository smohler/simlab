import { describe, it, expect } from "vitest";
import { carries, carryPatch, minutesSpan } from "../../../lib/work/carries.js";
import { setting } from "../../../lib/settings/registry.js";
import type { Value } from "../../../lib/settings/types.js";

// The command-line defaults: deadlines on (60 to 480 minutes), every other stream off.
const defaults = (patch: Record<string, Value> = {}) => (k: string): Value => (k in patch ? patch[k] : setting(k)!.def);

describe("what each experiment carries", () => {
  it("reads the prototype's four rows off the default streams", () => {
    expect(carries(defaults(), "random").map((c) => [c.name, c.on, c.detail])).toEqual([
      ["A deadline", true, "Due 1 to 8 hours after it arrives."],
      ["A priority", false, "Off"],
      ["A share of the lab", false, "Off"],
      ["A repeat schedule", false, "Off"],
    ]);
  });

  it("says when the chosen rule switches an off stream on for its own runs", () => {
    const [, priority, share] = carries(defaults(), "lottery");
    expect(priority.detail).toBe("Off");
    expect(share.detail).toBe("Off here, but Lottery ranks on it, so its runs draw 1 to 100.");
  });

  it("switches each stream on with its measured range and off by the engine's own test", () => {
    const get = defaults();
    expect(carryPatch("priority", true, get)).toEqual({ priority_min: 1, priority_max: 10 });
    expect(carryPatch("share", false, get)).toEqual({ ticket_max: 1 });
    expect(carryPatch("deadline", false, get)).toEqual({ deadline_slack_max: 60 });
    expect(carryPatch("repeat", true, get)).toEqual({ periodic_experiments: 20 });
    const on = defaults({ priority_min: 1, priority_max: 10, periodic_experiments: 20 });
    expect(carries(on, "random")[1].detail).toBe("Priority 1 to 10; priority serves the highest, multilevel and mlfq band by it.");
    expect(carries(on, "random")[3].detail).toBe("20 more experiments recur every 4 hours.");
    expect(carries(defaults({ deadline_slack_max: 60 }), "edf")[0].on).toBe(false);
  });

  it("states a span in hours only when both ends are whole hours", () => {
    expect(minutesSpan(60, 480)).toBe("1 to 8 hours");
    expect(minutesSpan(30, 480)).toBe("30 to 480 minutes");
  });
});
