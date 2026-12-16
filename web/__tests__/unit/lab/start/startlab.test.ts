// Moved from __tests__/unit/lab/ into lab/start/ when that folder passed 16 files; behaviour-preserving.
// The lab as the Start view edits it (apps/render/shell/startlab.ts): one lab, the editor's. Counts
// make it a declared lab; on the random layout, benches and arrangement are its own settings; a
// lab that could not run is refused and said; "Is this your lab?" starts from one for the work.
import { beforeEach, describe, expect, it, vi } from "vitest";
import { describe_experiments } from "../../../../pkg/simlab_wasm.js";
import type { Graph, NodeTraits } from "../../../../lib/types.js";
import type { Lab } from "../../../../lib/labmodel.js";
import { kindsOf } from "../../../../lib/labsheet/kinds.js";
import { getValue, resetStore } from "../../../../lib/settings/store.js";
import { setWorkSource } from "../../../../lib/work/expfile.js";
import { ADHERENT } from "../../../../lib/workflows/culture.js";
import { currentLab, labDraft, readGraphFrom, setLab } from "../../../../apps/render/editor/store.js";
import { labEditor, labView, onWorkcells, startLab } from "../../../../apps/render/shell/startlab.js";
import { startList } from "../../../../apps/render/work/listpane.js";

const traits = (capacity: string, duration: string) => ({ capacity, duration }) as unknown as NodeTraits;
const graph: Graph = { edges: [], nodes: [
  { id: 0, bench: 0, traits: traits("singlesample", "shortduration") }, { id: 1, bench: 0, traits: traits("multisample", "shortduration") },
  { id: 2, bench: 1, traits: traits("singlesample", "longduration") }, { id: 3, bench: 1, traits: traits("trash", "shortduration") }] };
const mine: Lab = { lab: { name: "Mine" }, transit: {}, bench: [{ name: "A", instruments: [
  { name: "Hotel", capacity: "single", duration: "short" }, { name: "Star", capacity: "multi", duration: "short", type: "Liquid handler" },
  { name: "Reader", capacity: "single", duration: "long" }, { name: "Bin", capacity: "trash" }] }] };

function change(el: HTMLInputElement | HTMLSelectElement, value: string): void {
  el.value = value;
  el.dispatchEvent(new Event("change"));
}

const field = (box: HTMLElement, label: string) => box.querySelector<HTMLInputElement>(`[aria-label="${label}"]`)!;

beforeEach(() => {
  resetStore();
  setLab(null);
  readGraphFrom(() => graph);
  vi.mocked(describe_experiments).mockReturnValue(JSON.stringify({ experiments: 1, samples: [1, 1], steps: [1, 1], last_arrival: 0 }));
});

describe("the Start view's lab editor", () => {
  it("lists each kind with its count, and a count makes the lab a declared one", () => {
    const box = labEditor();
    expect([...box.querySelectorAll(".lab-kind-name")].map((n) => n.textContent)).toEqual(["Plate hotel", "Incubator / reader", "Liquid handler", "Waste", "Benches"]);
    change(field(box, "Liquid handler: how many"), "3");
    expect(labDraft()).not.toBeNull();
    expect(kindsOf(currentLab()!).find((k) => k.name === "Liquid handler")?.n).toBe(3);
  });

  it("sets the random layout's benches and arrangement without declaring it", () => {
    const box = labEditor();
    change(field(box, "Benches"), "6");
    change(field(box, "Mixed or specialized benches"), "1");
    expect([getValue("bpa_num"), getValue("dist_balance"), labDraft()]).toEqual([6, 1, null]);
  });

  it("refuses a lab that could not run and says why, leaving it as it was", () => {
    setLab(structuredClone(mine));
    const box = labEditor();
    change(field(box, "Plate hotel: how many"), "0");
    expect(box.querySelector(".sheet-notice")?.textContent).toMatch(/^Not changed: a lab needs a Single\/Short instrument/);
    expect(kindsOf(currentLab()!).find((k) => k.name === "Plate hotel")?.n).toBe(1);
  });

  it("rearranges a declared lab's own benches, and a lab for the work once changed is the person's own", () => {
    startList([ADHERENT]);
    setWorkSource("list");
    startLab();
    expect(labDraft()?.lab.name).toBe("A lab for this work");
    change(field(labEditor(), "Benches"), "4");
    expect([currentLab()!.bench.length, labDraft()?.lab.name]).toEqual([4, "Your lab"]);
  });

  it("starts from your own lab when there is one, and says what the work needs that the lab lacks", () => {
    startList([ADHERENT]);
    setWorkSource("list");
    setLab(structuredClone(mine));
    startLab();
    expect(labDraft()?.lab.name).toBe("Mine");
    const view = labView(() => {});
    expect(field(view, "Start from").value).toBe("yours");
    expect(view.querySelector(".lab-lacks")?.textContent).toMatch(/^Your lab has no /);
    change(field(view, "Start from"), "work");
    expect(labDraft()?.lab.name).toBe("A lab for this work");
    change(field(labView(() => {}), "Start from"), "yours");
    expect(labDraft()?.lab.name).toBe("Mine");
  });

  it("sends a lab of workcells to the Lab sheet, which keeps its zones", () => {
    let opened = 0;
    onWorkcells(() => opened++);
    setLab({ ...structuredClone(mine), zone: [{ name: "cell" }], bench: mine.bench.map((b) => ({ ...b, zone: "cell" })) });
    const box = labEditor();
    expect(box.querySelectorAll(".lab-kind")).toHaveLength(0);
    box.querySelector<HTMLButtonElement>("button")!.click();
    expect(opened).toBe(1);
  });
});
