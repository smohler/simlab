import { describe, it, expect, beforeEach } from "vitest";
import { runLatest, runOnce, useWorkerFactory, type Progress } from "../../../apps/analysis/client.js";
import { forgetAll } from "../../../lib/analysis/cache.js";
import { jobWith } from "../../../lib/analysis/levers.js";
import type { Job, Reply, Request } from "../../../lib/analysis/protocol.js";
import { base, summary } from "./fixtures.js";

// A stand-in worker: answers each run with its storage capacity as the average, one reply per
// run, after the page has posted (as a real worker's messages arrive on a later task).
class FakeWorker {
  onmessage: ((e: MessageEvent<Reply>) => void) | null = null;
  onerror: ((e: ErrorEvent) => void) | null = null;
  posted: Request[] = [];
  postMessage(m: Request): void {
    this.posted.push(m);
    if ("cancel" in m) return;
    setTimeout(() => {
      m.jobs.forEach((j, index) => this.reply({ id: m.id, index, outcome: summary({ avg_time: j.params.storage_capacity as number }) }));
      this.reply({ id: m.id, finished: true });
    }, 0);
  }
  reply(r: Reply): void {
    this.onmessage?.({ data: r } as MessageEvent<Reply>);
  }
}

let fake: FakeWorker;
const jobs = (...caps: number[]): Job[] => caps.map((c) => jobWith(base(), { storage_capacity: c }));

describe("the analysis worker client", () => {
  beforeEach(() => {
    forgetAll();
    fake = new FakeWorker();
    useWorkerFactory(() => fake as unknown as Worker);
  });

  it("answers in job order and reports each run as it lands", async () => {
    const seen: Progress[] = [];
    const out = await runLatest("t", jobs(3, 1, 3), (p) => seen.push(p));
    expect(out!.map((o) => (o as { avg_time: number }).avg_time)).toEqual([3, 1, 3]);
    expect(seen).toEqual([{ done: 0, total: 2 }, { done: 1, total: 2 }, { done: 2, total: 2 }]);
  });

  it("sends only what has not run before", async () => {
    await runLatest("t", jobs(1, 2));
    const out = await runLatest("t", jobs(2, 1));
    expect(out!.map((o) => (o as { avg_time: number }).avg_time)).toEqual([2, 1]);
    expect(fake.posted).toHaveLength(1);
  });

  it("cancels the channel's earlier batch, which answers null", async () => {
    const first = runLatest("t", jobs(1));
    const second = runLatest("t", jobs(2));
    expect(await first).toBeNull();
    expect((await second)![0]).toMatchObject({ avg_time: 2 });
    expect(fake.posted.some((m) => "cancel" in m)).toBe(true);
  });

  it("runs one job off any channel", async () => {
    const pending = runLatest("t", jobs(5));
    expect(await runOnce(jobs(6)[0])).toMatchObject({ avg_time: 6 });
    expect(await pending).not.toBeNull();
  });
});
