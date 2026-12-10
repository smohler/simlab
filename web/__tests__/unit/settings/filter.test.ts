// What All settings shows: the group index, the search over label / command-line name /
// description, and the changed-only filter, measured against the command-line default.
import { describe, it, expect, beforeEach } from "vitest";
import { countsAsChanged, groupIndex, matchesFilter, normalizeQuery, type SettingsFilter } from "../../../lib/settings/filter.js";
import { SETTINGS, setting } from "../../../lib/settings/registry.js";
import { isChanged, resetStore, setValue } from "../../../lib/settings/store.js";

beforeEach(() => resetStore());

const shown = (f: Partial<SettingsFilter>): string[] =>
  SETTINGS.filter((s) => matchesFilter(s, { group: "all", query: "", changedOnly: false, ...f }, isChanged)).map((s) => s.key);

describe("the group index", () => {
  it("lists Everything and the eight groups with the prototype's counts", () => {
    expect(groupIndex().map((g) => [g.name, g.count])).toEqual([
      ["Everything", 50], ["Lab", 8], ["Timing", 6], ["Work", 15], ["Experiment graphs", 3],
      ["Experiment attributes", 9], ["Failures", 3], ["Scheduling", 1], ["Run", 5],
    ]);
  });
});

describe("search", () => {
  it("matches the label, the command-line name and the description, ignoring case and spaces", () => {
    expect(normalizeQuery("  PLATES ")).toBe("plates");
    expect(shown({ query: "plates" })).toEqual(["samples_min", "samples_max", "samples", "CONVERGE_PROB", "trash_probability"]);
    expect(shown({ query: "ipb_num" })).toEqual(["ipb_num"]);
    expect(shown({ query: "--time" })).toEqual(["time_factor", "time_budget"]);
    expect(shown({ query: "cloud runs only" })).toEqual(["time_factor", "time_budget"]);
  });

  it("finds nothing for a phrase no setting carries", () => {
    expect(shown({ query: "flux capacitor" })).toEqual([]);
  });

  it("narrows to one group, and searches within it", () => {
    expect(shown({ group: "Failures" })).toEqual(["fail_rate", "downtime", "trash_probability"]);
    expect(shown({ group: "Failures", query: "plates" })).toEqual(["trash_probability"]);
  });
});

describe("only changed values", () => {
  it("shows what differs from the command-line default: the page's own small lab and routine work", () => {
    expect(shown({ changedOnly: true })).toEqual(["bpa_num", "ipb_num", "node_type_ratios", "total_experiments", "samples_max", "steps_min", "steps_max"]);
  });

  it("follows an edit, and drops a value set back to its default", () => {
    setValue("fail_rate", 0.1);
    setValue("bpa_num", 10);
    expect(shown({ changedOnly: true, group: "Lab" })).toEqual(["ipb_num", "node_type_ratios"]);
    expect(shown({ changedOnly: true, group: "Failures" })).toEqual(["fail_rate"]);
  });

  it("never counts a fixed constant as changed", () => {
    expect(countsAsChanged(setting("MAX_FANOUT")!, () => true)).toBe(false);
    expect(countsAsChanged(setting("fail_rate")!, () => true)).toBe(true);
  });

  it("combines with search", () => {
    expect(shown({ changedOnly: true, query: "rounds" })).toEqual(["steps_min", "steps_max"]);
  });
});
