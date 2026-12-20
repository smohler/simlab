// A step's minutes as a number, a range or a distribution: the list writes each as the experiment
// file's `duration`, in the form the engine reads (`lab_manifest::Timing`).
import { describe, it, expect } from "vitest";
import { EXAMPLES, copyOf, toSubmission } from "../../../lib/work/explist.js";
import { minutesText, minutesTitle, readMinutes } from "../../../lib/work/stepmins.js";
import { asked } from "../../../lib/work/typelab.js";
import { stages } from "../../../apps/render/work/stages.js";

// happy-dom has no `Option` constructor; the class picker builds its choices with one.
(globalThis as { Option?: unknown }).Option ??= function (text: string, value: string, _d: boolean, selected: boolean) {
  return Object.assign(document.createElement("option"), { text, value, selected });
};

describe("a step's minutes", () => {
  it("reads a number, a range and a spread, and nothing else", () => {
    expect(readMinutes(" 15 ")).toBe(15);
    expect(readMinutes("10-20")).toEqual({ distribution: "uniform", min: 10, max: 20 });
    expect(readMinutes("10 – 20")).toEqual({ distribution: "uniform", min: 10, max: 20 });
    expect(readMinutes("10 to 20.5")).toEqual({ distribution: "uniform", min: 10, max: 20.5 });
    expect(readMinutes("30 ± 5")).toEqual({ distribution: "normal", mean: 30, std_dev: 5 });
    expect(readMinutes("30+-5")).toEqual({ distribution: "normal", mean: 30, std_dev: 5 });
    for (const bad of ["", "abc", "10-", "-5", "1-2-3"]) expect(readMinutes(bad)).toBeUndefined();
  });

  it("shows each as it reads back, and another family by its mean", () => {
    expect(minutesText(15)).toBe("15");
    expect(minutesText({ distribution: "uniform", min: 10, max: 20 })).toBe("10–20");
    expect(minutesText({ distribution: "normal", mean: 30, std_dev: 5 })).toBe("30 ± 5");
    const gamma = { distribution: "gamma", shape: 2, scale: 18 };
    expect(minutesText(gamma)).toBe("~36");
    expect(minutesTitle(gamma)).toBe("gamma, mean 36 min");
    expect(readMinutes(minutesText({ distribution: "uniform", min: 10, max: 20 }))).toEqual({ distribution: "uniform", min: 10, max: 20 });
  });

  it("is written into the file as the engine reads a duration, with the experiment's zone", () => {
    const e = copyOf(EXAMPLES[0]);
    e.stages[0][0].minutes = readMinutes("10-20")!;
    e.zone = "cell";
    const [x] = JSON.parse(toSubmission([e])).experiments;
    expect(x.zone).toBe("cell");
    expect(x.steps[0].duration).toEqual({ distribution: "uniform", min: 10, max: 20 });
    expect(x.steps[1].duration).toBe(60);
    expect(EXAMPLES[0].stages[0][0].minutes).toBe(15);
  });

  it("is typed into a step's tile, and set to any family under its ~", () => {
    const e = copyOf(EXAMPLES[0]);
    let runs = 0;
    const [row] = stages(e, { value: () => runs++, shape: (act) => act() });
    const field = row.querySelector<HTMLInputElement>("input.exp-range")!;
    expect(field.value).toBe("15");
    field.value = "10-20";
    field.dispatchEvent(new Event("change"));
    expect(e.stages[0][0].minutes).toEqual({ distribution: "uniform", min: 10, max: 20 });
    expect([field.value, runs]).toEqual(["10–20", 1]);
    field.value = "soon";
    field.dispatchEvent(new Event("change"));
    expect([field.value, runs]).toEqual(["10–20", 1]);
    const more = row.querySelector<HTMLButtonElement>(".exp-dist-btn")!;
    more.click();
    const pick = row.querySelector<HTMLSelectElement>(".exp-dist select")!;
    expect(pick.value).toBe("uniform");
    pick.value = "gamma";
    pick.dispatchEvent(new Event("change"));
    expect((e.stages[0][0].minutes as { distribution: string }).distribution).toBe("gamma");
    expect(field.value).toBe("~15");
  });

  it("counts a range by its mean where one figure is read", () => {
    const e = { ...copyOf(EXAMPLES[0]), count: 1 };
    e.stages[0][0].minutes = { distribution: "uniform", min: 10, max: 30 };
    expect(asked([e]).get("ml")).toEqual([{ type: "Liquid handler", minutes: 20 }]);
  });
});
