// Compare › Load and Lab size read what the engine measures and no more: each count's busiest type
// and the types it was short of, the window its arrivals were drawn over in the engine's words, how
// entries at a fixed minute were scaled (on click), and a zone of the lab grown by its copies.
import { beforeEach, describe, expect, it, vi } from "vitest";
import { lab_zones, zone_step } from "../../../pkg/simlab_wasm.js";
import { stopStudy, useWorkerFactory } from "../../../apps/analysis/client.js";
import { showSize } from "../../../apps/analysis/sizeview.js";
import { loadTable, type Figures, type Point, type Rung, type StudyRow } from "../../../lib/analysis/sizing.js";
import type { Reply, Request } from "../../../lib/analysis/protocol.js";
import { base } from "./fixtures.js";

const figures = (experiments: number): Figures => ({
  experiments, execution_efficiency: 61.5, utilization: 53.2, system_efficiency: 57.2, finish: 10224, avg_result_time: 232.3, p90_result_time: 720, waiting: 50.1,
  deadlines: { with: 0, met: 0, missed: 0, max_lateness: 0 },
});
const SHORT = [{ name: "Incubator", busy_pct: 93.14 }, { name: "Imager", busy_pct: 80 }, { name: "Hotel", busy_pct: 40 }];
const point = (multiple: number, short = SHORT): Point => ({ multiple, figures: figures(600 * multiple), busiest: { name: "Incubator", busy_pct: 93.14 }, short });
const loadRow = (multiple: number, window: string, timed: string | null = null): StudyRow => ({ goal: "throughput", row: { point: point(multiple), of: 10, window, timed } });
const cell = (n: number, next: number[] | null): StudyRow => ({
  goal: "throughput",
  row: { rung: { instruments: 3 * n + 1, figures: figures(4), next: next ? 0 : null, lab: { lab: {}, transit: {}, bench: [] }, kinds: [{ name: "cell", instruments: n, busy_pct: 80 }] } as Rung, next, ended: next ? null : "nothing_short" },
});

class FakeWorker {
  onmessage: ((e: MessageEvent<Reply>) => void) | null = null;
  posted: Request[] = [];
  postMessage(m: Request): void {
    this.posted.push(m);
  }
  reply(row: StudyRow): void {
    const id = (this.posted.filter((m) => "study" in m).at(-1) as { id: number }).id;
    this.onmessage?.({ data: { id, row } } as MessageEvent<Reply>);
  }
}

let fake: FakeWorker;
beforeEach(() => {
  stopStudy();
  fake = new FakeWorker();
  useWorkerFactory(() => fake as unknown as Worker);
  vi.mocked(lab_zones).mockReset();
});

const text = (host: HTMLElement, sel: string): string[] => [...host.querySelectorAll(sel)].map((e) => e.textContent ?? "");

describe("each count's types", () => {
  it("are columns of every row, named in full, and shortened only beside the charts", () => {
    const t = loadTable([point(1), point(2, [])], "throughput", "a week");
    expect(t.head.slice(-2)).toEqual(["Busiest", "Short of"]);
    expect(t.rows.map((r) => r.slice(-2))).toEqual([["Incubator 93.1%", "Incubator, Imager, Hotel"], ["Incubator 93.1%", "none"]]);
    expect(loadTable([point(1)], "throughput", "a week", 2).rows[0].at(-1)).toBe("Incubator, Imager +1");
  });

  it("are read on the point looked at, with what they mean behind a click", () => {
    const host = document.createElement("div");
    showSize("load", base(), host, () => {}, () => {});
    fake.reply(loadRow(1, "a week"));
    const read = [...host.querySelectorAll(".size-read .size-fig")].map((f) => [...f.children].map((c) => c.textContent).join(" ")).join(" | ");
    expect(read).toContain("Busiest Incubator 93.1%");
    expect(read).toContain("Short of Incubator, Imager +1");
    expect(text(host, ".size-table th").slice(-2)).toEqual(["Busiest", "Short of"]);
    const about = host.querySelector<HTMLButtonElement>("[aria-label='Busiest and short of']")!;
    expect(about.nextElementSibling!.hasAttribute("hidden")).toBe(true);
    about.click();
    expect(about.nextElementSibling!.textContent).toContain("greatest busy share");
    expect(host.textContent).not.toMatch(/bottleneck|best|maximum/i);
  });
});

describe("the window", () => {
  it("is the engine's: a week only when the run is one", () => {
    const host = document.createElement("div");
    showSize("load", base(), host, () => {}, () => {});
    fake.reply(loadRow(1, "in 14.0 days"));
    expect(text(host, ".sweep-axis")[0]).toBe("Experiments in 14.0 days");
    expect(text(host, ".size-table th")[0]).toBe("In 14.0 days");
    expect(host.textContent).not.toContain("a week");
  });
});

describe("entries at a fixed minute", () => {
  const NOTE = "2 entries at a fixed submit_time were scaled by repeating them at their own minutes.";

  it("are measured, and how they were scaled opens on click, never at rest", () => {
    const host = document.createElement("div");
    const said: string[] = [];
    showSize("load", base(), host, (l) => said.push(l), () => {});
    const trigger = [...host.querySelectorAll<HTMLButtonElement>("button.link")].find((b) => b.textContent === "Entries at fixed minutes")!;
    expect(trigger.parentElement!.hidden).toBe(true);
    fake.reply(loadRow(1, "a week", NOTE));
    fake.reply(loadRow(2, "a week", NOTE));
    expect(host.querySelector(".line-exec")!.getAttribute("points")!.split(" ")).toHaveLength(2);
    expect(trigger.parentElement!.hidden).toBe(false);
    expect(host.querySelector("#" + trigger.getAttribute("aria-controls"))!.hasAttribute("hidden")).toBe(true);
    trigger.click();
    expect(host.querySelector("#" + trigger.getAttribute("aria-controls"))!.textContent).toBe(NOTE);
    expect(said.join(" ")).not.toMatch(/refuse/i);
  });
});

describe("a zone of the lab", () => {
  const lab = { lab: {}, transit: {}, bench: [{ name: "Cell", zone: "cell", instruments: [] }] };

  it("is offered only when the lab has one", () => {
    vi.mocked(lab_zones).mockReturnValue("[]");
    const host = document.createElement("div");
    showSize("need", base({ lab }), host, () => {}, () => {});
    expect(host.querySelector(".seg-group")).toBeNull();
    showSize("need", base(), host, () => {}, () => {});
    expect(host.querySelector(".seg-group")).toBeNull();
  });

  it("grows by its copies, one point per copy count", () => {
    vi.mocked(lab_zones).mockReturnValue('["cell"]');
    const host = document.createElement("div");
    const said: string[] = [];
    const again = (): void => showSize("need", base({ lab }), host, (l) => said.push(l), again);
    again();
    expect(text(host, ".seg")).toEqual(["Every kind", "cell copies"]);
    [...host.querySelectorAll<HTMLButtonElement>(".seg")][1].click();
    const study = (fake.posted.filter((m) => "study" in m).at(-1) as { study: { kind: string; zone: string } }).study;
    expect([study.kind, study.zone]).toEqual(["zone", "cell"]);
    fake.reply(cell(1, [2]));
    fake.reply(cell(2, null));
    expect(said.slice(-2)).toEqual(["1 copy…", "Ends at 2 copies: no kind in it was ever all busy with a plate waiting, and no experiment waited to start."]);
    expect(text(host, ".sweep-axis")[0]).toBe("Copies of cell");
    expect(text(host, ".size-table th")[0]).toBe("Copies");
    expect(text(host, ".size-table tbody tr td:first-child")).toEqual(["1", "2"]);
    expect(host.querySelector(".seg.active")!.textContent).toBe("cell copies");
  });

  it("is stepped in the worker by the engine's zone_step, one copy count at a time", async () => {
    const posted: Reply[] = [];
    vi.stubGlobal("postMessage", (r: Reply) => posted.push(r));
    vi.mocked(zone_step).mockReturnValueOnce(JSON.stringify(cell(1, [2]))).mockReturnValueOnce(JSON.stringify(cell(2, null)));
    await import("../../../apps/analysis/worker.js");
    const job = { params: {}, lab, experiments: "{}", seed: 3 };
    self.onmessage!({ data: { id: 7, study: { kind: "zone", job, zone: "cell", most: 9 } } } as MessageEvent);
    await vi.waitFor(() => expect(posted.at(-1)).toEqual({ id: 7, finished: true, why: undefined }));
    expect(vi.mocked(zone_step).mock.calls.map((c) => [c[4], c[5], c[6]])).toEqual([["cell", 1, 9], ["cell", 2, 9]]);
    expect(posted.filter((r) => "row" in r)).toHaveLength(2);
    vi.unstubAllGlobals();
  });
});
