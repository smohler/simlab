// The size questions: the engine's rows as columns, in the goal's order, with nothing graded.
import { beforeEach, describe, expect, it } from "vitest";
import { runStudy, stopStudy, useWorkerFactory } from "../../../apps/analysis/client.js";
import { showSize } from "../../../apps/analysis/sizeview.js";
import { columns, endedText, growTable, holds, loadTable, type Figures, type GrowRow, type Rung, type StudyRow } from "../../../lib/analysis/sizing.js";
import type { Reply, Request } from "../../../lib/analysis/protocol.js";
import { labDraft, setLab } from "../../../apps/render/editor/store.js";
import { base } from "./fixtures.js";

const figures = (over: Partial<Figures> = {}): Figures => ({
  experiments: 600, execution_efficiency: 61.5, system_efficiency: 57.2, utilization: 53.2, finish: 10224, avg_result_time: 232.3, p90_result_time: 720, waiting: 50.1, deadlines: { with: 0, met: 0, missed: 0, max_lateness: 0 }, ...over,
});
const rung = (n: number, next: number | null): Rung => ({
  instruments: n + 1, figures: figures(), next, lab: { lab: {}, transit: {}, bench: [{ name: "Bench 1", instruments: [] }] },
  kinds: [{ name: "Incubator", instruments: n, busy_pct: 71.25 }, { name: "Trash", instruments: 1, busy_pct: 0 }],
});
const due = { with: 600, met: 588, missed: 12, max_lateness: 3 };

describe("the rows of a question of size", () => {
  it("puts the goal's figures first, and says on time only when something is due", () => {
    const names = (goal: "throughput" | "time_to_result", f: Figures) => columns(goal, [f]).map(([n]) => n);
    expect(names("throughput", figures())).toEqual(["Efficiency", "Utilization", "Balance", "Finished", "Average", "90% within", "Waiting"]);
    expect(names("time_to_result", figures({ deadlines: due }))).toEqual(["Average", "90% within", "Waiting", "On time", "Efficiency", "Utilization", "Balance", "Finished"]);
  });

  it("says what each lab has that the one before had not", () => {
    const t = growTable([rung(1, 0), rung(2, null)], "throughput");
    expect(t.rows).toEqual([
      ["2", "61.5%", "53.2%", "57.2%", "7.1 days", "232.3 min", "720.0 min", "50.1%", "one of each"],
      ["3", "61.5%", "53.2%", "57.2%", "7.1 days", "232.3 min", "720.0 min", "50.1%", "Incubator"],
    ]);
    expect(holds(rung(2, null))).toEqual(["Incubator × 2, 71.3% busy", "Trash × 1, 0.0% busy"]);
    expect(loadTable([{ multiple: 1, figures: figures({ deadlines: due }), busiest: null, short: [] }], "time_to_result", "a week").rows[0].slice(0, 5)).toEqual(["600", "232.3 min", "720.0 min", "50.1%", "588/600"]);
  });

  it("says which thing ended the list", () => {
    expect(endedText("limit", 100)).toBe("Ends at your limit, 100 instruments.");
    expect(endedText("nothing_short", 49)).toBe("Ends at 49: no kind was ever all busy with a plate waiting.");
  });
});

class FakeWorker {
  onmessage: ((e: MessageEvent<Reply>) => void) | null = null;
  posted: Request[] = [];
  postMessage(m: Request): void {
    this.posted.push(m);
  }
  reply(r: Reply): void {
    this.onmessage?.({ data: r } as MessageEvent<Reply>);
  }
}

const grow = (r: Rung, ended: "limit" | null): GrowRow => ({ goal: "throughput", row: { rung: r, next: ended ? null : [2, 1], ended } });

describe("a study in the worker", () => {
  let fake: FakeWorker;
  const id = (): number => (fake.posted.find((m) => "study" in m) as { id: number }).id;
  beforeEach(() => {
    fake = new FakeWorker();
    useWorkerFactory(() => fake as unknown as Worker);
    setLab(null);
  });

  it("is heard row by row until it finishes, and not once stopped", () => {
    const rows: StudyRow[] = [];
    const ends: (string | undefined)[] = [];
    const study = { kind: "grow", job: { params: {}, lab: null, experiments: null, seed: 1 }, most: 9 } as const;
    runStudy(study, { row: (r) => rows.push(r), end: (w) => ends.push(w) });
    const first = id();
    fake.reply({ id: first, row: grow(rung(1, 0), null) });
    runStudy(study, { row: (r) => rows.push(r), end: (w) => ends.push(w) });
    expect(fake.posted).toContainEqual({ cancel: first });
    fake.reply({ id: first, row: grow(rung(2, 0), null) });
    fake.reply({ id: first, finished: true });
    expect([rows.length, ends.length]).toEqual([1, 0]);
    fake.reply({ id: first + 1, finished: true, why: "the experiments need 4 instruments" });
    expect(ends).toEqual(["the experiments need 4 instruments"]);
    stopStudy();
    expect(fake.posted.filter((m) => "cancel" in m)).toHaveLength(1);
  });

  it("shows the labs as they land, and puts the one picked on screen", () => {
    const host = document.createElement("div");
    const said: string[] = [];
    showSize("need", base(), host, (line) => said.push(line), () => {});
    fake.reply({ id: id(), row: grow(rung(1, 0), null) });
    fake.reply({ id: id(), row: grow(rung(2, 0), "limit") });
    expect(said).toEqual(["Measuring…", "2 instruments…", "Ends at your limit, 3 instruments."]);
    expect([...host.querySelectorAll(".size-chart-title")].map((t) => t.textContent)).toEqual(["System curve", "Time to result, hours (log scale)"]);
    expect(host.querySelector(".line-exec")!.getAttribute("points")!.split(" ")).toHaveLength(2);
    expect(host.querySelector<HTMLElement>(".size-picked")!.hidden).toBe(true);
    const slider = host.querySelector<HTMLInputElement>(".size-slider")!;
    slider.value = "1";
    slider.dispatchEvent(new Event("input"));
    expect(host.querySelector(".size-read")!.textContent).toContain("61.5%");
    expect(host.querySelectorAll(".chart-cursor-dot")).toHaveLength(5);
    expect(host.querySelector(".size-picked")!.textContent).toContain("Incubator × 2");
    host.querySelector<HTMLElement>(".size-picked .btn")!.click();
    expect(labDraft()).toEqual(rung(2, 0).lab);
  });
});
