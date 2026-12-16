// Moved from __tests__/unit/lab/ into lab/start/ when that folder passed 16 files; behaviour-preserving.
import { describe, it, expect } from "vitest";
import type { Instrument, Lab } from "../../../../lib/labmodel.js";
import { BRANCHES, labSketch, levelAt, moreText, tipText, TOP, type At } from "../../../../lib/week/start.js";

const ss: Instrument = { name: "Hotel", capacity: "single", duration: "short" };
const sl: Instrument = { name: "Reader", capacity: "single", duration: "long" };
const ms: Instrument = { name: "Handler", capacity: "multi", duration: "short" };
const tr: Instrument = { name: "Waste", capacity: "trash" };

function lab(benches: Instrument[][]): Lab {
  return { lab: { name: "Test lab" }, transit: {}, bench: benches.map((instruments, i) => ({ name: `Bench ${i + 1}`, instruments })) };
}

describe("the Start view's questions", () => {
  it("asks what the lab runs, then which one", () => {
    expect(BRANCHES.map((b) => [b.title, b.ask])).toEqual([
      ["One experiment, many times", "Which experiment?"],
      ["A few different experiments", "What kind of lab?"],
      ["Something different every time", "What shape is the work?"],
    ]);
    for (const b of BRANCHES) {
      expect(b.choices.length, b.id).toBeGreaterThanOrEqual(3);
      expect(b.choices.length, b.id).toBeLessThanOrEqual(8);
      expect(new Set(b.choices.map((c) => c.id)).size, b.id).toBe(b.choices.length);
    }
  });

  // The approved Start redesign draws each experiment beside its name, so people can see whether
  // it is theirs; a kind of lab or a shape sets up more than one, and is named alone.
  it("draws the one experiment a choice sets up beside it, and nothing beside a choice of several", () => {
    const [one, few, many] = BRANCHES;
    const rows = (b: typeof one) => levelAt({ branch: b, choice: null }).rows;
    expect(rows(one).map((r) => r.preview?.name)).toEqual(one.choices.map((c) => (c.setup.kind === "list" ? c.setup.list[0].name : undefined)));
    expect(rows(one).every((r) => r.preview)).toBe(true);
    expect([...rows(few), ...rows(many)].some((r) => r.preview)).toBe(false);
  });

  it("puts one level between what the lab runs and the questions, and steps back one at a time", () => {
    const top = levelAt(TOP);
    expect([top.heading, top.up, top.rows.map((r) => r.title)]).toEqual(["What does your lab run?", null, BRANCHES.map((b) => b.title)]);
    for (const b of BRANCHES) {
      const pick = top.rows.find((r) => r.id === b.id)!.act as { to: At; sets?: unknown };
      expect(pick.sets, b.id).toBeUndefined();
      const which = levelAt(pick.to);
      expect([which.heading, which.crumb, which.up], b.id).toEqual([b.ask, `← ${b.title}`, TOP]);
      expect(which.rows.map((r) => r.title)).toEqual(b.choices.map((c) => c.title));
      for (const [i, c] of b.choices.entries()) {
        const chose = which.rows[i].act as { to: At; sets?: unknown };
        expect(chose.sets, c.id).toBe(c);
        // Whatever it set up, a list or a shape, is shown back to be checked first.
        const check = levelAt(chose.to);
        expect([check.heading, check.view, check.rows, check.up], c.id).toEqual([b.id === "one" ? "Is this your experiment?" : "Is this your work?", "work", [], { branch: b, choice: null }]);
        // Then whether there is a lab: planning one opens the labs of every size; having one, it is checked.
        const lab = levelAt({ ...chose.to, checked: true });
        expect([lab.heading, lab.view, lab.rows.map((r) => r.title)], c.id).toEqual(["Do you have a lab yet?", "rows", ["Not yet, I'm planning one", "Yes"]]);
        // Planning: the labs of every size measured in place, then what to ask of them next.
        const plan = levelAt((lab.rows[0].act as { to: At }).to);
        expect([plan.heading, plan.view, plan.up], c.id).toEqual(["What lab does this work need?", "plan", { ...chose.to, checked: true }]);
        expect(plan.rows.map((r) => [r.title, r.act]), c.id).toEqual([["What if the work grows?", { go: { kind: "compare", topic: "load" } }], ["What if instruments fail?", { go: { kind: "compare", topic: "fail" } }]]);
        const yours = levelAt((lab.rows[1].act as { to: At }).to);
        expect([yours.heading, yours.view], c.id).toEqual(["Is this your lab?", "lab"]);
        const asked = levelAt({ ...chose.to, checked: true, have: true, labChecked: true });
        expect([asked.heading, asked.crumb, asked.view], c.id).toEqual(["What do you want to know?", `← ${c.title}`, "rows"]);
        expect(asked.rows.map((r) => r.act), c.id).toEqual(b.questions.map((q) => ({ go: q.to })));
        // Back from the questions steps back through each: the lab, the question, the work, the choices, the top.
        const backs = [yours.heading, lab.heading, check.heading, b.ask, top.heading];
        const seen: string[] = [];
        for (let at = asked.up; at; at = levelAt(at).up) seen.push(levelAt(at).heading);
        expect(seen, c.id).toEqual(backs);
      }
    }
  });

  it("then asks what fits it: setting it up, then the two questions of size, and at most eight", () => {
    for (const b of BRANCHES) {
      expect(b.questions[0].to, b.id).toEqual({ kind: "work" });
      expect(b.questions.length, b.id).toBeLessThanOrEqual(8);
      expect(b.questions.slice(1, 3).map((q) => q.to), b.id).toEqual([{ kind: "compare", topic: "need" }, { kind: "compare", topic: "load" }]);
      expect(new Set(b.questions.map((q) => q.title)).size, b.id).toBe(b.questions.length);
    }
    const asks = (id: string) => BRANCHES.find((b) => b.id === id)!.questions.map((q) => q.to.kind);
    expect(asks("one")).not.toContain("rank");
    expect(asks("many")).toContain("rank");
  });

  it("writes a tip as the detail, then where it goes", () => {
    expect(tipText(BRANCHES[0].questions[4])).toBe("Change one thing at a time, or sweep a lever. Opens a comparison.");
  });
});

describe("the lab drawn on the Start card", () => {
  it("draws nothing before a lab is on screen", () => {
    expect(labSketch(null)).toEqual({ benches: [], more: 0, key: [] });
  });

  it("groups each bench's instruments by class, in the class table's order, dropping empty classes", () => {
    const s = labSketch(lab([[tr, sl, ss, ss], [ms]]));
    expect(s.benches).toEqual([
      { name: "Bench 1", lines: [["ss", "ss"], ["sl"], ["tr"]] },
      { name: "Bench 2", lines: [["ms"]] },
    ]);
    expect(s.more).toBe(0);
  });

  it("says what each icon is and how many: the lab's own name when a class has one, else the example", () => {
    const named = (name: string) => ({ ...ss, name });
    const key = (benches: Instrument[][]) => labSketch(lab(benches)).key;
    expect(key([[named("Hotel 1"), sl], [named("Hotel 2"), tr]])).toEqual([
      { id: "ss", name: "Hotel", count: 2 }, { id: "sl", name: "Reader", count: 1 }, { id: "tr", name: "Waste", count: 1 },
    ]);
    expect(key([[named("Hotel 1"), named("Fridge"), named("Hotel 2")]])).toEqual([{ id: "ss", name: "Hotel", count: 2 }, { id: "ss", name: "Fridge", count: 1 }]);
    expect(key([["A", "B", "C", "D", "E"].map(named)])).toEqual([{ id: "ss", name: "Plate hotel", count: 5 }]);
    expect(key([[named("7")]])[0].name).toBe("Plate hotel");
  });

  it("stops at nine benches and counts the rest", () => {
    const s = labSketch(lab(Array.from({ length: 12 }, () => [ss])));
    expect(s.benches).toHaveLength(9);
    expect(s.more).toBe(3);
    expect(moreText(s.more)).toBe("+3 benches");
    expect(moreText(1)).toBe("+1 bench");
    expect(moreText(0)).toBe("");
  });
});
