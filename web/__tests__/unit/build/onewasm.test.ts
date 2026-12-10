// @vitest-environment node
// #83: the page and the analysis worker load ONE copy of the engine, web/pkg/, under one URL.
// Each bundle used to carry its own copy of the wasm-bindgen glue (the build's external never
// matched a deeper module's `../../pkg/...`), each glue fetched the binary beside its bundle,
// and the build copied the binary into web/ for them. Now every module goes through web/wasm.ts
// and both bundles leave the package out, so the glue resolves pkg/simlab_wasm_bg.wasm.
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative, resolve } from "node:path";
import { describe, expect, it } from "vitest";

const WEB = resolve(__dirname, "../../..");
const ROOT = resolve(WEB, "..");
const recipe = readFileSync(resolve(ROOT, ".just/build.just"), "utf8");

function sources(dir: string): string[] {
  return readdirSync(dir).flatMap((n) => {
    const p = join(dir, n);
    return statSync(p).isDirectory() ? sources(p) : p.endsWith(".ts") ? [p] : [];
  });
}

/** The `--external` the build passes when it bundles `entry`, unquoted. */
function externalFor(entry: string): string | undefined {
  const line = recipe.split("\n").find((l) => l.includes(`bun build ${entry} `));
  return /--external=(\S+)/.exec(line ?? "")?.[1].replace(/^'|'$/g, "");
}

describe("one WASM package", () => {
  it("is reached only through web/wasm.ts", () => {
    const direct = ["apps", "lib", "utils"]
      .flatMap((d) => sources(resolve(WEB, d)))
      .filter((f) => /from "(\.\.?\/)+pkg\/simlab_wasm\.js"/.test(readFileSync(f, "utf8")))
      .map((f) => relative(WEB, f));
    expect(direct).toEqual([]);
  });

  it.each([
    ["page", "web/apps/render/index.ts"],
    ["worker", "web/apps/analysis/worker.ts"],
  ])("is left out of the %s's bundle, which imports web/pkg/ instead", async (_, entry) => {
    const external = externalFor(entry);
    expect(external, `no --external for ${entry}`).toBeDefined();
    const out = await Bun.build({ entrypoints: [resolve(ROOT, entry)], external: [external!], format: "esm" });
    expect(out.success).toBe(true);
    const js = await out.outputs[0].text();
    expect(js).toContain('from "./pkg/simlab_wasm.js"');
    // The glue's own markers: present only when a copy of it was inlined.
    expect(js).not.toContain("__wbg_init");
    expect(js).not.toContain("__wbindgen_malloc");
  });

  it("is not copied out of pkg/, by the build or into the desktop bundle", () => {
    expect(recipe).not.toMatch(/cp \S*simlab_wasm_bg\.wasm/);
    const bundle = readFileSync(resolve(ROOT, "crates/desktop/tauri.bundle.conf.json"), "utf8");
    expect(bundle).not.toContain('"web/simlab_wasm_bg.wasm"');
    expect(bundle).toContain('"web/pkg/"');
  });
});
