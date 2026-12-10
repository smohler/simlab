import { describe, it, expect, beforeEach } from "vitest";
import {
  activeExperimentFile, experimentFile, fileScale, fileSentence, noteSaved, onWorkChange, resetWorkFile,
  savedCaveats, savedSentence, setExperimentFile, setWorkSource, workSource, type Described,
} from "../../../lib/work/expfile.js";
import { workSummary } from "../../../lib/settings/summary.js";
import { getValue } from "../../../lib/settings/store.js";

const WEEK: Described = { experiments: 900, samples: [2, 3], steps: [3, 5], last_arrival: 10010.5 };

describe("the experiment file in force", () => {
  beforeEach(resetWorkFile);

  it("runs only while it is loaded and chosen", () => {
    let heard = 0;
    onWorkChange(() => heard++);
    setExperimentFile({ name: "week.json", text: "{}", described: WEEK });
    expect([workSource(), activeExperimentFile()?.name]).toEqual(["file", "week.json"]);
    setWorkSource("pattern");
    expect([activeExperimentFile(), experimentFile()?.name]).toEqual([null, "week.json"]);
    setWorkSource("pattern");
    expect(heard).toBe(2);
  });

  it("says what a file holds, as the prototype's loaded state does", () => {
    expect(fileSentence(WEEK)).toBe("900 experiments across 7 days, each 2 to 3 plates and 3 to 5 processing steps.");
    expect(fileSentence({ experiments: 1, samples: [4, 4], steps: [6, 6], last_arrival: 0 })).toBe(
      "1 experiment, arriving at the start, with 4 plates and 6 processing steps.",
    );
    expect(fileScale(WEEK)).toEqual({ total_experiments: 900, samples_max: 3, steps_max: 5 });
  });

  it("knows a saved week when it comes back, and what the format could not carry", () => {
    expect(savedCaveats("x")).toBeNull();
    noteSaved("x", []);
    expect(savedSentence(savedCaveats("x"))).toBe("The generated week, saved: results match exactly.");
    noteSaved("y", ["No shares."]);
    expect(savedSentence(savedCaveats("y"))).toBe("The generated week, saved. No shares.");
    expect(savedSentence(savedCaveats("x"))).toBe("");
  });

  it("puts the file in the spec column's work line", () => {
    expect(workSummary(getValue, { name: "screens-week.json", experiments: 900 })).toEqual({
      title: "Work", mode: "From a file", text: "900 experiments from screens-week.json.",
    });
  });
});
