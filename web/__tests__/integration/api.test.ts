// @vitest-environment node
// (happy-dom's fetch enforces CORS from an about:blank origin; these calls are server-to-server.)
//
// The Rocket routes the page depends on, against a REAL server: `just test` and
// `just test::web` start one on its own port (SIMLAB_API) before running vitest. No Rust test mounts these routes,
// so this is the only place their contract is pinned. The wrong port or a stale binary
// fails here.
import { describe, it, expect, beforeAll } from "vitest";
import { CLASS_NAME, EXAMPLES, STEP_CLASSES, copyOf, readClass, step, toSubmission } from "../../lib/work/explist.js";
import { typeLab } from "../../lib/work/typelab.js";
import { kindsOf, labForWork, withKinds } from "../../lib/labsheet/kinds.js";
import { PAGE_DEFAULTS } from "../../lib/settings/store.js";
import { BLANK, LABS, ONE } from "../../lib/workflows/index.js";
import { SHAPES } from "../../lib/workflows/shapes.js";

const BASE = process.env.SIMLAB_API ?? "http://localhost:3030";

/** The page's defaults staffed round the clock. The load these tests measure the default lab
 * against was set for a lab that never closes; the default hours became a working day, and how
 * the default lab copes is a question about its capacity, not its hours. */
const ALWAYS = { ...PAGE_DEFAULTS, open_hour: 0, close_hour: 24 };

beforeAll(async () => {
  const up = await fetch(`${BASE}/health`).then((r) => r.ok, () => false);
  if (!up) throw new Error(`no server on ${BASE}: run via \`just test::web\`, which starts one`);
});

describe("Rocket routes", () => {
  it("GET /health answers OK", async () => {
    const res = await fetch(`${BASE}/health`);
    expect(res.status).toBe(200);
    expect(await res.text()).toBe("OK");
  });
});

// The page opens on a lab that copes, and that gets steadily worse as it is asked for more: the
// old defaults opened on one with 0% of its week on time (user, 2026-11-30).
describe("the page's default lab", () => {
  const week = async (over: Record<string, unknown> = {}, seed = 42) => {
    const params = { ...ALWAYS, ...over };
    const res = await fetch(`${BASE}/api/simulate`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ params, seed }) });
    expect(res.status, await res.clone().text()).toBe(200);
    const r = (await res.json()).results;
    return { onTime: r.deadlines.met / r.deadlines.with, waiting: r.avg_idle_time / r.avg_time, busy: r.facility_utilization, days: r.sim_span / 1440, worst: Math.max(...r.class_use.map((c: { busy_pct: number }) => c.busy_pct)) };
  };

  it("copes with its week, whatever the seed", async () => {
    for (const seed of [1, 7, 42, 99, 123]) {
      const w = await week({}, seed);
      expect(w.onTime, `seed ${seed}`).toBeGreaterThan(0.7);
      expect(w.waiting, `seed ${seed}`).toBeLessThan(0.25);
      expect(w.busy, `seed ${seed}`).toBeGreaterThan(25);
      expect(w.worst, `seed ${seed}`).toBeLessThan(70);
      expect(w.days, `seed ${seed}`).toBeLessThan(7.5);
    }
  });

  it("waits more and is busier as the week grows, without falling off a cliff", async () => {
    const steps = await Promise.all([600, 800, 1000, 1200].map((n) => week({ total_experiments: n })));
    for (let i = 1; i < steps.length; i++) {
      expect(steps[i].waiting).toBeGreaterThan(steps[i - 1].waiting);
      expect(steps[i].busy).toBeGreaterThan(steps[i - 1].busy);
    }
    expect(steps[3].days).toBeLessThan(8);
  });

  it("still runs with one class to a bench, as Compare's arrangement asks", async () => {
    expect((await week({ dist_balance: 1 })).days).toBeLessThan(8);
  });
});

/** The lab for the work, five of each instrument, on five benches, mixed. */
const grownFor = (list: Parameters<typeof labForWork>[0]) => {
  const lab = labForWork(list);
  return withKinds(lab, kindsOf(lab).map((k) => ({ ...k, n: 5 })), 5, 0);
};

// A list of experiments with counts is what the Work sheet's "Experiments" posts.
describe("experiments with counts", () => {
  const run = async (experiments: unknown, scheduler_type = "fcfs", lab?: unknown) => {
    const body = JSON.stringify({ params: { ...ALWAYS, scheduler_type }, seed: 42, experiments, ...(lab ? { lab } : {}) });
    const res = await fetch(`${BASE}/api/simulate`, { method: "POST", headers: { "Content-Type": "application/json" }, body });
    return { ok: res.ok, text: await res.text() };
  };

  // The examples read on a Single/Short plate reader, which the default (random) layout never holds
  // (its first slot is storage), so each runs on the lab for its work, as the Start view gives it,
  // grown to five of each instrument: about the default layout's 35.
  it("runs each example on a lab for its work, and every copy of it, and the empty one Start adds", async () => {
    for (const e of [...EXAMPLES, { ...BLANK, dueHours: 8 }]) {
      const out = await run(JSON.parse(toSubmission([e])), "fcfs", grownFor([e]));
      expect(out.ok, out.text).toBe(true);
      const r = JSON.parse(out.text).results;
      expect([r.total, r.deadlines.with], e.name).toEqual([e.count, e.count]);
      expect(r.deadlines.met / r.deadlines.with, e.name).toBeGreaterThan(0.8);
    }
  });

  // The Work editor makes a step of any of the four processing classes; the engine takes each, a
  // Single/Short step as well, on the lab for its work, and runs every copy.
  it("runs a step of each of the four processing classes, Single/Short too, every copy", async () => {
    const e = { ...copyOf(EXAMPLES[0]), stages: STEP_CLASSES.map((c) => [step(`${CLASS_NAME[c]} step`, `${CLASS_NAME[c]} type`, c, 5)]) };
    const out = await run(JSON.parse(toSubmission([e])), "fcfs", labForWork([e]));
    expect(out.ok, out.text).toBe(true);
    expect(JSON.parse(out.text).results.total).toBe(e.count);
  });

  // A plate the list discards goes to the trash, not to the measurement: the engine takes the file,
  // runs every copy, and still measures the plate that is kept.
  it("runs an experiment that discards a plate, every copy of it", async () => {
    const e = { ...EXAMPLES[1], trash: [1] };
    const out = await run(JSON.parse(toSubmission([e])), "fcfs", labForWork([e]));
    expect(out.ok, out.text).toBe(true);
    expect(JSON.parse(out.text).results.total).toBe(e.count);
  });

  // The Start view's choices (lib/workflows/): every workflow and every lab of variants is a week
  // the engine takes, on the default layout and on that layout given the workflow's instruments.
  // One whose measurement is on a class the default layout lacks (a Single/Short plate reader) is
  // refused there by name; the next suite runs it on the lab for its work.
  it("runs every workflow the Start view offers, every copy of it, on the default lab when it holds the classes", async () => {
    for (const c of [...ONE, ...LABS]) {
      if (c.setup.kind !== "list") continue;
      const out = await run(JSON.parse(toSubmission(c.setup.list)));
      if (c.setup.list.some((e) => readClass(e.read) === "ss")) {
        expect([out.ok, out.text.includes("needs a Single/Short")], `${c.id}: ${out.text}`).toEqual([false, true]);
        continue;
      }
      expect(out.ok, `${c.id}: ${out.text}`).toBe(true);
      expect(JSON.parse(out.text).results.total, c.id).toBe(c.setup.list.reduce((n, e) => n + e.count, 0));
    }
  });

  it("runs every shape of a discovery lab", async () => {
    for (const s of SHAPES) {
      const values = s.setup.kind === "pattern" ? s.setup.values : {};
      const res = await fetch(`${BASE}/api/simulate`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ params: { ...PAGE_DEFAULTS, ...values }, seed: 42 }) });
      expect(res.status, s.id).toBe(200);
      expect((await res.json()).results.total, s.id).toBe(values.total_experiments);
    }
  });

  it("gives edf the due time it ranks on, and refuses it without one", async () => {
    const lab = labForWork([EXAMPLES[0]]);
    expect((await run(JSON.parse(toSubmission([EXAMPLES[0]])), "edf", lab)).ok).toBe(true);
    const none = await run(JSON.parse(toSubmission([{ ...EXAMPLES[0], dueHours: 0 }])), "edf", lab);
    expect([none.ok, none.text.includes("edf needs a deadline")]).toEqual([false, true]);
  });
});

// The lab the page builds for the experiments keeps each step on its own instrument.
// "Is this your lab?" starts from a lab for the work: the engine takes it with every workflow the
// Start view offers, every copy run, and the same lab built with more of each, specialized.
describe("a lab to start from for the work", () => {
  it("runs every workflow the Start view offers, as it is and grown", async () => {
    for (const c of [...ONE, ...LABS]) {
      if (c.setup.kind !== "list") continue;
      const lab = labForWork(c.setup.list);
      const grown = withKinds(lab, kindsOf(lab).map((k) => ({ ...k, n: k.n + 1 })), 3, 1);
      for (const l of [lab, grown]) {
        const res = await fetch(`${BASE}/api/simulate`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ params: PAGE_DEFAULTS, seed: 1, lab: l, experiments: JSON.parse(toSubmission(c.setup.list)) }) });
        expect(res.ok, `${c.id}: ${await res.clone().text()}`).toBe(true);
        expect((await res.json()).results.total, c.id).toBe(c.setup.list.reduce((n, e) => n + e.count, 0));
      }
    }
  });
});

describe("a lab given its experiments' instruments", () => {
  it("is taken by the engine, types and all, and refused when it lacks one", async () => {
    const bench = { name: "A", instruments: [
      { name: "H", capacity: "storage" }, { name: "W", capacity: "trash" }, { name: "M", capacity: "multi", duration: "long" },
      { name: "R", capacity: "single", duration: "short" }, ...Array.from({ length: 6 }, (_, i) => ({ name: `L${i}`, capacity: "single", duration: "long" })),
    ] } as never;
    const e = { ...EXAMPLES[0], count: 60 };
    const lab = typeLab({ lab: {}, transit: {}, bench: [bench] }, [e]);
    const post = (experiments: unknown) => fetch(`${BASE}/api/simulate`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ params: PAGE_DEFAULTS, seed: 1, lab, experiments }) });
    const out = await (await post(JSON.parse(toSubmission([e])))).json();
    const type = new Map(out.graph.nodes.map((n: { id: number; type?: string }) => [n.id, n.type]));
    for (const x of out.results.experiments) for (const d of x.path.dots) d.steps.forEach((n: number, i: number) => {
      const m = Math.round(d.departures[i] - d.arrivals[i] - d.idles[i]);
      if (m === 60) expect(type.get(n)).toBe("Incubator");
      if (m === 10) expect(type.get(n)).toBe("Plate reader");
    });
    for (const c of LABS) {
      if (c.setup.kind !== "list") continue;
      const classes = (cap: string, dur: string | undefined, n: number) => Array.from({ length: n }, (_, i) => ({ name: `${cap}${dur}${i}`, capacity: cap, ...(dur ? { duration: dur } : {}) }));
      const wide = { name: "B", instruments: [...classes("storage", undefined, 3), ...classes("single", "short", 4), ...classes("single", "long", 6), ...classes("multi", "short", 4), ...classes("multi", "long", 4), ...classes("trash", undefined, 1)] } as never;
      const typed = typeLab({ lab: {}, transit: {}, bench: [wide] }, c.setup.list);
      const res = await fetch(`${BASE}/api/simulate`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ params: PAGE_DEFAULTS, seed: 1, lab: typed, experiments: JSON.parse(toSubmission(c.setup.list)) }) });
      expect(res.ok, `${c.id}: ${await res.clone().text()}`).toBe(true);
    }
    const missing = await post(JSON.parse(toSubmission([{ ...e, read: { ...e.read, type: "Imager" } }])));
    expect([missing.ok, (await missing.text()).includes('needs a Single/Short "Imager"')]).toEqual([false, true]);
  });
});
