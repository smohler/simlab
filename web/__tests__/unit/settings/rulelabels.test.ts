// The Rules picker's one-line labels against the command line's (crates/analysis/src/report/descs.rs).
// Both say what each rule does today rather than what its name promises, so the two copies
// must read the same: a label fixed in one and not the other would put the old claim back.
// descs.rs has 29: exactly the offered rules (greedy and critical are load-only aliases).
import { describe, it, expect } from "vitest";
import { readFileSync } from "fs";
import { resolve } from "path";
import { SCHEDULER_NAMES, ruleLabel } from "../../../lib/settings/schedulers.js";

function rustLabels(): Map<string, string> {
  const src = readFileSync(resolve(__dirname, "../../../../crates/analysis/src/report/descs.rs"), "utf8");
  const table = src.slice(src.indexOf("const SCHEDULER_DESCS"));
  return new Map([...table.matchAll(/\(\s*"([a-z]+)",\s*"((?:[^"\\]|\\.)*)",?\s*\)/g)].map((m) => [m[1], m[2]]));
}

describe("rule labels", () => {
  it("label every rule exactly as the command line does", () => {
    const rust = rustLabels();
    expect(rust.size).toBe(29);
    const differ = SCHEDULER_NAMES.filter((n) => ruleLabel(n) !== rust.get(n));
    expect(differ, `labels that differ from descs.rs: ${differ.join(", ")}`).toEqual([]);
  });

  // Every one of the 29 rules runs as its algorithm (or its stated
  // simlab heuristic) on the event core, so no label may hedge with "Not yet" or "Today:".
  const GENUINE = SCHEDULER_NAMES;

  it("state what every rule does, with no 'not yet' and no 'today'", () => {
    const hedged = GENUINE.filter((n) => /Not yet|Today: /.test(ruleLabel(n)));
    expect(hedged).toEqual([]);
  });
});
