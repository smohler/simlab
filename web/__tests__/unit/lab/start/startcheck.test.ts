// Moved from __tests__/unit/lab/ into lab/start/ when that folder passed 16 files; behaviour-preserving.
// The Start view's check (apps/render/shell/startcheck.ts): the work a choice set up, shown back as
// plate lanes with its count, how it arrives and when the lab is staffed, then "Close enough".
import { beforeEach, describe, expect, it, vi } from "vitest";
import { describe_experiments } from "../../../../pkg/simlab_wasm.js";
import { getValue, resetStore, setValue } from "../../../../lib/settings/store.js";
import { EXAMPLES } from "../../../../lib/work/explist.js";
import { shortName } from "../../../../lib/work/lanes.js";
import { ADHERENT } from "../../../../lib/workflows/culture.js";
import { BRANCHES } from "../../../../lib/week/start.js";
import { labDraft, setLab } from "../../../../apps/render/editor/store.js";
import { mountStart } from "../../../../apps/render/shell/start.js";

// The Lab sheet brings in the shipped lab files, which only the bundler reads; the Start view needs
// only its "open in Exact".
vi.mock("../../../../apps/render/editor/labsheet.js", () => ({ openExactLab: vi.fn() }));
import { checkView } from "../../../../apps/render/shell/startcheck.js";
import { listedNow, startList } from "../../../../apps/render/work/listpane.js";

const described = { experiments: 1, samples: [1, 1], steps: [1, 1], last_arrival: 0 };

function change(el: HTMLInputElement | HTMLSelectElement, value: string): void {
  el.value = value;
  el.dispatchEvent(new Event("change"));
}

const select = (view: HTMLElement, label: string) => view.querySelector<HTMLSelectElement>(`select[aria-label="${label}"]`)!;

beforeEach(() => {
  resetStore();
  vi.mocked(describe_experiments).mockReturnValue(JSON.stringify(described));
});

describe("the Start view's check", () => {
  it("shows the one experiment in force as lanes, every step named, and its plates a week", () => {
    startList([ADHERENT]);
    const view = checkView(() => {});
    expect(view.querySelectorAll(".check-exp")).toHaveLength(1);
    expect(view.querySelector(".check-name")).toBeNull();
    const names = [...view.querySelectorAll(".lane-name")].map((t) => t.textContent);
    expect(names).toEqual([...ADHERENT.stages.flat().map((s) => s.name), ADHERENT.read.name].map((n) => shortName(n)));
    expect(view.querySelector(".check-count")?.textContent).toBe("plates a week");
  });

  // Before any count is written: a list someone has written in is kept by every later choice.
  it("says a run of several plates as runs, and how many plates that is", () => {
    startList([EXAMPLES[1]]);
    const view = checkView(() => {});
    const n = listedNow()[0].count;
    expect(view.querySelector(".check-count")?.textContent).toBe(`runs a week× 2 plates = ${(n * 2).toLocaleString("en-US")}`);
  });

  it("writes a count into the list, which the engine checks as a run would", () => {
    startList([ADHERENT]);
    const view = checkView(() => {});
    vi.mocked(describe_experiments).mockClear();
    change(view.querySelector<HTMLInputElement>(".check-count input")!, "300");
    expect(listedNow()[0].count).toBe(300);
    expect(describe_experiments).toHaveBeenCalledTimes(1);
  });

  it("sets how work arrives and when the lab is staffed, and shows a value set elsewhere as it is", () => {
    const view = checkView(() => {});
    expect([select(view, "Arriving").value, select(view, "Staffed").value]).toEqual(["0.5", "8-18"]);
    change(select(view, "Arriving"), "1");
    change(select(view, "Staffed"), "0-24");
    expect([getValue("burstiness"), getValue("open_hour"), getValue("close_hour")]).toEqual([1, 0, 24]);
    setValue("burstiness", 0.3);
    const again = checkView(() => {});
    expect([...select(again, "Arriving").options].map((o) => o.text)).toContain("burstiness 0.3");
    expect([select(again, "Arriving").value, select(again, "Staffed").selectedOptions[0].text]).toEqual(["0.3", "round the clock"]);
  });

  it("goes on when the work is close enough", () => {
    let done = 0;
    const view = checkView(() => done++);
    [...view.querySelectorAll("button")].find((b) => b.textContent === "Close enough")!.click();
    expect(done).toBe(1);
  });
});

// A list's work is checked on the lab it will run on: choosing it in the Start view's list starts
// from the lab for the work when there is none of one's own, so the check's run is not refused on
// the random layout, which holds no Single/Short plate reader.
describe("the Start view's check of a list", () => {
  it("runs on the lab for the work from the moment it is shown", () => {
    setLab(null);
    const host = document.createElement("div");
    document.body.append(host);
    mountStart(host);
    const click = (text: string) => [...host.querySelectorAll<HTMLButtonElement>("button.q")].find((b) => b.querySelector(".q-title")?.textContent === text)!.click();
    click(BRANCHES[0].title);
    click(BRANCHES[0].choices[0].title);
    expect(host.querySelector(".start-title")?.textContent).toBe("Is this your experiment?");
    expect(labDraft()?.lab.name).toBe("A lab for this work");
    host.remove();
  });
});
