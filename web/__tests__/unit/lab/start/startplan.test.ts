// The Start view's planning answer (apps/render/shell/startplan.ts): the labs the engine grows for
// the work, as one curve to pick a lab from and three tiles of the picked one; "Show me this lab"
// puts it on screen; a what-if grows the labs again for the changed week, after the answer's own,
// and reads "now → then" until it is cleared.
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { GrowRow, Rung } from "../../../../lib/analysis/sizing.js";
import { base } from "../../analysis/fixtures.js";

type Heard = { row: (r: GrowRow) => void; end: (why?: string) => void };
const studies: { study: { kind: string; job: { params: Record<string, unknown> }; most: number }; heard: Heard }[] = [];
vi.mock("../../../../apps/analysis/client.js", () => ({ runStudy: (study: never, heard: Heard) => studies.push({ study, heard }), stopStudy: vi.fn() }));
vi.mock("../../../../apps/analysis/ranking.js", () => ({ currentBase: () => base() }));
vi.mock("../../../../apps/render/editor/store.js", () => ({ setLab: vi.fn() }));
vi.mock("../../../../apps/render/shell/router.js", () => ({ showView: vi.fn() }));
vi.mock("../../../../apps/render/shell/sheets.js", () => ({ closeSheet: vi.fn() }));

const { stopStudy } = await import("../../../../apps/analysis/client.js");
const { setLab } = await import("../../../../apps/render/editor/store.js");
const { showView } = await import("../../../../apps/render/shell/router.js");
const { planView } = await import("../../../../apps/render/shell/startplan.js");

const row = (title: string, _tip: string, _id: string, act: () => void): HTMLElement => {
  const b = document.createElement("button");
  b.className = "q-title";
  b.textContent = title;
  b.addEventListener("click", act);
  return b;
};
const rung = (instruments: number, incubators: number, avg: number, next: number | null, closed_wait = 0): Rung => ({
  instruments, next, lab: { lab: { name: `lab ${instruments}` } } as never, figures: { avg_result_time: avg, closed_wait } as never,
  kinds: [{ name: "Incubator", instruments: incubators, busy_pct: 80 / incubators }, { name: "Imager", instruments: instruments - incubators, busy_pct: 30 }],
});
const grown = (r: Rung, ended: GrowRow["row"]["ended"] = null): GrowRow => ({ goal: "time_to_result", row: { rung: r, next: null, ended } });
const tiles = (v: HTMLElement) => [...v.querySelectorAll(".answer-tile")].map((t) => t.textContent);
const click = (v: HTMLElement, title: string) => [...v.querySelectorAll<HTMLElement>(".q-title")].find((b) => b.textContent === title)!.click();

describe("the Start view's planning answer", () => {
  beforeEach(() => void (studies.length = 0));

  it("grows the labs for the work and draws them as one curve, the tiles on the newest lab until one is picked", () => {
    const view = planView(row);
    expect([studies[0].study.kind, studies[0].study.most, studies[0].study.job.params.total_experiments, "until" in studies[0].study]).toEqual(["grow", 100, 900, false]);
    expect(view.querySelector(".answer-curve")).toBeNull();
    studies[0].heard.row(grown(rung(2, 1, 600, 0)));
    expect(tiles(view)).toEqual(["2 instruments1 incubator, 1 imager", "Time to result, average10.0 h", "Busiest, share of the week80%Incubator"]);
    studies[0].heard.row(grown(rung(3, 2, 120, null), "nothing_short"));
    studies[0].heard.end();
    expect(view.querySelectorAll(".answer-pt").length).toBe(2);
    expect(tiles(view)[0]).toBe("3 instruments2 incubators, 1 imager");
    expect([...view.querySelectorAll("text.answer-name")].map((t) => t.textContent)).toContain("short of nothing");
    view.querySelectorAll<SVGElement>(".answer-pt-hit")[0].dispatchEvent(new MouseEvent("click"));
    expect(tiles(view)[0]).toBe("2 instruments1 incubator, 1 imager");
    view.querySelectorAll<SVGElement>(".answer-pt-hit")[1].dispatchEvent(new MouseEvent("click"));
    click(view, "Show me this lab");
    expect([vi.mocked(setLab).mock.calls[0][0], vi.mocked(showView).mock.calls[0][0]]).toEqual([{ lab: { name: "lab 3" } }, "lab"]);
  });

  it("grows the labs again for a what-if asked while it measured, once its own are done, and reads now → then", () => {
    const view = planView(row);
    studies[0].heard.row(grown(rung(2, 1, 600, 0)));
    click(view, "What if the work doubles?");
    expect(studies.length).toBe(1);
    expect(view.querySelector(".answer-whatif-bar")?.textContent).toBe("What if the work doubles?Clear");
    expect(tiles(view)[1]).toBe("Time to result, average10.0 h → …");
    studies[0].heard.end();
    expect([studies.length, studies[1].study.job.params.total_experiments]).toEqual([2, 1800]);
    studies[1].heard.row(grown(rung(2, 1, 900, 0)));
    expect(tiles(view)[1]).toBe("Time to result, average10.0 h → 15.0 h");
    expect(view.querySelector(".answer-then")).not.toBeNull();
    [...view.querySelectorAll<HTMLElement>(".answer-whatif-bar button")][0].click();
    expect([view.querySelector<HTMLElement>(".answer-whatif-bar")!.hidden, tiles(view)[1], vi.mocked(stopStudy).mock.calls.length]).toEqual([true, "Time to result, average10.0 h", 1]);
  });

  it("draws what of each lab's time was waiting for people under its curve, and says it of the picked lab", () => {
    const view = planView(row);
    studies[0].heard.row(grown(rung(2, 1, 600, 0, 480)));
    studies[0].heard.row(grown(rung(3, 2, 540, null, 480)));
    expect(view.querySelector(".answer-floor")?.getAttribute("points")?.split(" ").length).toBe(2);
    expect([...view.querySelectorAll("text.answer-name")].map((t) => t.textContent)).toContain("waiting for people");
    expect(tiles(view)[1]).toBe("Time to result, average9.0 h8.0 h of it waiting for people");
  });

  it("says why when the labs could not be grown", () => {
    const view = planView(row);
    studies[0].heard.end("the experiments ask for no instrument");
    expect(view.querySelector(".cmp-sub")?.textContent).toBe("The experiments ask for no instrument.");
  });
});

describe("the planning answer for work that says when it is due", () => {
  it("grows the labs until every due time is met, and names the last lab so", async () => {
    vi.resetModules();
    const due = JSON.stringify({ experiments: [{ count: 10, due_in: 120, steps: [] }] });
    vi.doMock("../../../../apps/analysis/ranking.js", () => ({ currentBase: () => base({ experiments: due }) }));
    const { planView: dueView } = await import("../../../../apps/render/shell/startplan.js");
    studies.length = 0;
    const view = dueView(row);
    expect(studies[0].study).toMatchObject({ kind: "grow", until: "on-time" });
    studies[0].heard.row(grown(rung(2, 1, 600, 0)));
    studies[0].heard.row(grown(rung(12, 6, 200, null), "on_time"));
    expect([...view.querySelectorAll("text.answer-name")].map((t) => t.textContent)).toContain("every due time met");
  });
});
