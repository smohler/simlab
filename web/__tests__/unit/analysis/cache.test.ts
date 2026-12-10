import { describe, it, expect, beforeEach } from "vitest";
import { cached, forgetAll, jobKey, missing, remember } from "../../../lib/analysis/cache.js";
import { jobWith } from "../../../lib/analysis/levers.js";
import { base, summary } from "./fixtures.js";

describe("the run cache", () => {
  beforeEach(forgetAll);

  it("files a run by its whole configuration, key order aside", () => {
    const b = base();
    const job = jobWith(b, { storage_capacity: 10 });
    remember(job, summary({ avg_time: 7 }));
    const same = { ...job, params: Object.fromEntries(Object.entries(job.params).reverse()) };
    expect(cached(same)).toMatchObject({ avg_time: 7 });
    expect(cached(jobWith(b, { storage_capacity: 11 }))).toBeUndefined();
  });

  it("counts an experiment file as part of the configuration", () => {
    expect(jobKey(jobWith(base()))).not.toBe(jobKey(jobWith(base({ experiments: "{}" }))));
  });

  it("asks for each unknown configuration once", () => {
    const b = base();
    const known = jobWith(b, { fail_rate: 0.1 });
    remember(known, summary());
    expect(missing([jobWith(b), known, jobWith(b), jobWith(b, { fail_rate: 0.3 })])).toEqual([0, 3]);
  });
});
