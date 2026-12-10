import { describe, it, expect } from "vitest";
import { PRESETS, activePreset, graphShape } from "../../../lib/work/presets.js";
import type { Value } from "../../../lib/settings/types.js";

describe("what one experiment looks like", () => {
  it("knows which starting point the ranges are, if any", () => {
    const get = (v: Record<string, number>) => (k: string): Value => v[k];
    expect(activePreset(get({ samples_min: 2, samples_max: 3, steps_min: 3, steps_max: 5 }))).toBe("screens");
    expect(activePreset(get({ samples_min: 1, samples_max: 1, steps_min: 1, steps_max: 1 }))).toBe("simple");
    expect(activePreset(get({ samples_min: 1, samples_max: 2, steps_min: 2, steps_max: 3 }))).toBe("routine");
    expect(activePreset(get({ samples_min: 1, samples_max: 2, steps_min: 1, steps_max: 1 }))).toBeNull();
    expect(PRESETS.map((p) => p.label)).toEqual(["Simple assays: 1 plate, 1 round", "Routine: 1 to 2 plates, 2 to 3 rounds", "Screens: 2 to 3 plates, 3 to 5 rounds"]);
  });

  it("states the fixed graph shape as the approved sheet does", () => {
    expect(graphShape()).toEqual([
      ["rounds run alongside the previous one", "35%"], ["plates split up", "50%"], ["widest split", "4"],
    ]);
  });
});
