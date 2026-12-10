// #78: every URL a bundle loads carries its build's commit, so a static host's cache can never
// pair a new render.js with an old glue, binary or worker. The page names render.js (index.html);
// below it the worker, the glue and the binary are all asked for with `?v=<commit>`.
// `SIMLAB_COMMIT` is a build-time define; here it is the global the bare name falls back to.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import { versioned } from "../../../lib/http/version.js";
import { wasmUrl } from "../../../wasm.js";
import { stamp, stampPage } from "../../../tools/stamp.js";
import type { Job } from "../../../lib/analysis/protocol.js";

const g = globalThis as { SIMLAB_COMMIT?: string };
const ROOT = resolve(__dirname, "../../../..");
const recipe = readFileSync(resolve(ROOT, ".just/build.just"), "utf8");

afterEach(() => {
  delete g.SIMLAB_COMMIT;
  vi.unstubAllGlobals();
  vi.resetModules();
});

/** The URL each worker client starts its worker at, read from a stand-in `Worker`. */
async function spawnedAt(load: () => Promise<(job: Job) => unknown>): Promise<string> {
  const urls: string[] = [];
  vi.stubGlobal("Worker", class {
    constructor(url: string) { urls.push(String(url)); }
    postMessage(): void {}
    terminate(): void {}
  });
  vi.resetModules();
  (await load())({ params: {}, lab: null, experiments: null, seed: 1 });
  return urls[0];
}

describe("a build's URLs", () => {
  it("carry the commit, and are plain where there is no build", () => {
    expect(versioned("analysis.js")).toBe("analysis.js");
    g.SIMLAB_COMMIT = "abc1234-dirty";
    expect(versioned("analysis.js")).toBe("analysis.js?v=abc1234-dirty");
  });

  it("ask for this build's WASM binary, in pkg/", () => {
    g.SIMLAB_COMMIT = "abc1234";
    const url = wasmUrl();
    expect(url.pathname.endsWith("/pkg/simlab_wasm_bg.wasm")).toBe(true);
    expect(url.search).toBe("?v=abc1234");
  });

  it("start both of the page's workers at this build's analysis.js", async () => {
    g.SIMLAB_COMMIT = "abc1234";
    const batch = await spawnedAt(async () => (await import("../../../apps/analysis/client.js")).runOnce);
    const single = await spawnedAt(async () => (await import("../../../apps/analysis/runworker.js")).runInWorker);
    expect(batch).toBe("analysis.js?v=abc1234");
    expect(single).toBe("analysis.js?v=abc1234");
  });
});

describe("the glue's import", () => {
  it("is stamped with the commit in a bundle as the build makes it", async () => {
    const out = await Bun.build({
      entrypoints: [resolve(ROOT, "web/apps/analysis/worker.ts")],
      external: ["./pkg/*"],
      format: "esm",
      define: { SIMLAB_COMMIT: '"t1"' },
    });
    const js = stamp(await out.outputs[0].text(), "t1");
    expect(js).toContain('from "./pkg/simlab_wasm.js?v=t1"');
    expect(js).not.toContain('"./pkg/simlab_wasm.js"');
  });

  it("refuses a bundle with nothing to stamp, rather than ship it unversioned", () => {
    expect(() => stamp("console.log(1)", "t1")).toThrow(/no import/);
  });

  it("is stamped, and the commit defined, for both bundles by the build", () => {
    expect(recipe).toMatch(/bun web\/tools\/stamp\.ts "\$COMMIT" web\/render\.js web\/analysis\.js/);
    for (const entry of ["web/apps/render/index.ts", "web/apps/analysis/worker.ts"]) {
      const at = recipe.indexOf(`bun build ${entry} `);
      const command = recipe.slice(at, recipe.indexOf("\n", recipe.indexOf("--define", at)));
      expect(command, entry).toContain('--define SIMLAB_COMMIT="\\"$COMMIT\\""');
    }
  });
});

describe("a page's entry bundle and stylesheet", () => {
  const page = (name: string) => readFileSync(resolve(ROOT, "web", name), "utf8");

  it("are stamped with the commit in a page staged for a static host", () => {
    const index = stampPage(page("index.html"), "t1");
    expect(index).toContain('src="render.js?v=t1"');
    expect(index).toContain('href="./dist/styles.css?v=t1"');
    const docs = stampPage(page("docs.html"), "t1");
    expect(docs).toContain('src="docs.js?v=t1"');
    expect(docs).toContain('href="./dist/styles.css?v=t1"');
    // Links between the pages and the icons are not build output, and stay as they are.
    expect(index).toContain('href="./docs.html"');
    expect(index).toContain('href="./favicon.ico"');
  });

  it("refuses a page with nothing to stamp, rather than ship it unversioned", () => {
    expect(() => stampPage("<p>no bundle</p>", "t1")).toThrow(/no entry bundle/);
  });
});
