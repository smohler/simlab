// Moved from __tests__/unit/lab/ into lab/start/ when that folder passed 16 files; behaviour-preserving.
// The Start view's check with several experiments in force (apps/render/shell/startcheck.ts): each
// can be switched off, kept in the list and left out of the week, but never the last one running;
// more can be added, from nothing or from any experiment the Start view knows. A file of its own:
// the list is the Work sheet's module state, and a written list is kept by every later choice.
import { beforeEach, describe, expect, it, vi } from "vitest";
import { describe_experiments } from "../../../../pkg/simlab_wasm.js";
import { resetStore } from "../../../../lib/settings/store.js";
import { LABS } from "../../../../lib/workflows/index.js";
import { checkView } from "../../../../apps/render/shell/startcheck.js";
import { listedNow, startList } from "../../../../apps/render/work/listpane.js";

const culture = LABS.find((c) => c.id === "culture")!;
const listOf = culture.setup.kind === "list" ? culture.setup.list : [];
const described = { experiments: 1, samples: [1, 1], steps: [1, 1], last_arrival: 0 };

/** The names in the file the engine was last given. */
function inFile(): string[] {
  const calls = vi.mocked(describe_experiments).mock.calls;
  return JSON.parse(String(calls[calls.length - 1][1])).experiments.map((e: { name: string }) => e.name);
}

const ticks = (view: HTMLElement) => [...view.querySelectorAll<HTMLInputElement>(".check-head input[type=checkbox]")];

function untick(box: HTMLInputElement): void {
  box.checked = false;
  box.dispatchEvent(new Event("change"));
}

beforeEach(() => {
  resetStore();
  vi.mocked(describe_experiments).mockReturnValue(JSON.stringify(described));
});

describe("the Start check with several experiments", () => {
  it("names each, runs each, and leaves one switched off out of the week but in the list", () => {
    startList(listOf);
    const view = checkView(() => {});
    expect([...view.querySelectorAll(".check-name")].map((h) => h.textContent)).toEqual(listOf.map((e) => e.name));
    expect(ticks(view).map((t) => [t.checked, t.disabled])).toEqual(listOf.map(() => [true, false]));
    untick(ticks(view)[1]);
    expect(listedNow().map((e) => !!e.off)).toEqual([false, true, false]);
    expect(inFile()).toEqual([listOf[0].name, listOf[2].name]);
  });

  it("never switches off the last one running", () => {
    untick(ticks(checkView(() => {}))[0]);
    const view = checkView(() => {});
    expect(ticks(view).map((t) => [t.checked, t.disabled])).toEqual([[false, false], [false, false], [true, true]]);
    untick(ticks(view)[2]);
    expect(listedNow()[2].off).toBeFalsy();
    expect(inFile()).toEqual([listOf[2].name]);
  });

  it("adds one the Start view knows, or one from nothing, to the list and the week", () => {
    const view = checkView(() => {});
    const add = [...view.querySelectorAll<HTMLButtonElement>(".check-add > .link")][0];
    const rows = view.querySelector<HTMLElement>(".check-add .q-list")!;
    expect(rows.hidden).toBe(true);
    add.click();
    expect(rows.hidden).toBe(false);
    const names = [...rows.querySelectorAll(".q-title")].map((t) => t.textContent);
    expect(names[0]).toBe("New experiment");
    expect(names).not.toContain(listOf[0].name);
    [...rows.querySelectorAll<HTMLButtonElement>(".q")][1].click();
    expect(listedNow().map((e) => e.name)).toEqual([...listOf.map((e) => e.name), names[1]]);
    expect(inFile()).toContain(names[1]);
  });
});
