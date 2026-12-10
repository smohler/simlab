// #77: the static demo uploads the runtime file set, staged out of a built web/ by
// web/tools/stage.ts, never web/ itself; and the staged pages are stamped with the build's
// commit (#78). The built web/ here is a stand-in folder holding the real pages and stylesheet
// font references, with bundles stamped the way `just build::web` stamps them.
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { localRefs, RUNTIME, stage } from "../../../tools/stage.js";

const ROOT = resolve(__dirname, "../../../..");
const WEB = resolve(ROOT, "web");
let dir: string;
let web: string;
let out: string;

/** Every file under `at`, relative to it. */
function files(at: string, under = ""): string[] {
  return readdirSync(join(at, under)).flatMap((f) => {
    const rel = under ? `${under}/${f}` : f;
    return statSync(join(at, rel)).isDirectory() ? files(at, rel) : [rel];
  });
}

/** A built web/ for `commit`, plus the sources and modules a real one also holds. */
function built(commit: string): void {
  for (const f of ["index.html", "docs.html", "favicon.ico", "icon.svg", "apple-touch-icon.png", "og.png"]) cpSync(join(WEB, f), join(web, f));
  cpSync(join(WEB, "fonts"), join(web, "fonts"), { recursive: true });
  for (const d of ["dist", "pkg", "node_modules/x", "apps", "src/styles"]) mkdirSync(join(web, d), { recursive: true });
  writeFileSync(join(web, "dist/styles.css"), "@font-face{src:url(../fonts/ibm-plex-mono-latin-400-normal.woff2)}");
  for (const b of ["render.js", "analysis.js"]) writeFileSync(join(web, b), `import x from "./pkg/simlab_wasm.js?v=${commit}";`);
  for (const f of ["docs.js", "pkg/simlab_wasm.js", "pkg/simlab_wasm_bg.wasm", "pkg/package.json", "node_modules/x/a.js", "apps/a.ts", "src/styles/main.css"]) writeFileSync(join(web, f), "x");
}

beforeEach(() => {
  dir = mkdtempSync(join(tmpdir(), "stage-"));
  web = join(dir, "web");
  out = join(dir, "_site");
  mkdirSync(web);
});

afterEach(() => rmSync(dir, { recursive: true, force: true }));

describe("the staged site", () => {
  it("holds the runtime set and nothing else of web/", () => {
    built("c1");
    stage(web, out, "c1");
    const fonts = readdirSync(join(WEB, "fonts")).map((f) => `fonts/${f}`);
    const want = [...RUNTIME.filter((f) => f !== "fonts"), ...fonts];
    expect(files(out).sort()).toEqual(want.sort());
  });

  it("has its pages stamped with the build's commit, and web/'s pages left plain", () => {
    built("c1");
    stage(web, out, "c1");
    const index = readFileSync(join(out, "index.html"), "utf8");
    expect(index).toContain('src="render.js?v=c1"');
    expect(index).toContain('href="./dist/styles.css?v=c1"');
    expect(readFileSync(join(out, "docs.html"), "utf8")).toContain('src="docs.js?v=c1"');
    expect(readFileSync(join(web, "index.html"), "utf8")).toContain('src="render.js"');
  });

  it("replaces an older staged site rather than adding to it", () => {
    built("c1");
    mkdirSync(out);
    writeFileSync(join(out, "old.js"), "x");
    stage(web, out, "c1");
    expect(existsSync(join(out, "old.js"))).toBe(false);
  });
});

describe("a set that would not run as built", () => {
  it("is refused when a runtime file is missing", () => {
    built("c1");
    rmSync(join(web, "pkg/simlab_wasm_bg.wasm"));
    expect(() => stage(web, out, "c1")).toThrow(/pkg\/simlab_wasm_bg\.wasm missing/);
  });

  it("is refused when the bundles were built for another commit", () => {
    built("c0");
    expect(() => stage(web, out, "c1")).toThrow(/render\.js, analysis\.js not built for c1/);
  });

  it("is refused when the glue has snippets stamp.ts does not version", () => {
    built("c1");
    mkdirSync(join(web, "pkg/snippets"));
    expect(() => stage(web, out, "c1")).toThrow(/snippets/);
  });

  it("is refused when the stylesheet names a file the set does not hold", () => {
    built("c1");
    writeFileSync(join(web, "dist/styles.css"), "a{background:url(../img/x.png)}");
    expect(() => stage(web, out, "c1")).toThrow(/named but not staged: img\/x\.png/);
  });
});

describe("the local files a page names", () => {
  it("are resolved against the file, without query, fragment or remote URLs", () => {
    const html = '<a href="https://x.org/a"></a><a href="#t"></a><a href="./docs.html#x"></a><script src="render.js?v=1"></script>';
    expect(localRefs(html, "index.html")).toEqual(["docs.html", "render.js"]);
    expect(localRefs("<img src='og.png'><i data-src=\"x.png\"></i><b data-href='y.js'></b>", "index.html")).toEqual(["og.png"]);
    expect(localRefs("a{b:url('../fonts/a.woff2')}c{d:url(data:image/svg+xml;x)}", "dist/styles.css")).toEqual(["fonts/a.woff2"]);
  });
});

describe("the Pages workflow", () => {
  const yml = readFileSync(resolve(ROOT, ".github/workflows/pages.yml"), "utf8");

  it("builds the static page, stages it with the build's commit and uploads only the stage", () => {
    expect(yml).toContain("SIMLAB_STATIC=1 just build::web");
    expect(yml).toContain('bun web/tools/stage.ts "$(git describe --always --dirty)" _site');
    expect(yml).toMatch(/upload-pages-artifact@v\d+\n\s+with:\n\s+path: _site\n/);
    expect(yml).not.toMatch(/path: \.?\/?web\/?\n/);
  });

  it("deploys only while the repository is public", () => {
    expect(yml).toMatch(/deploy:[^]*if: github\.event\.repository\.visibility == 'public'[^]*deploy-pages@v\d+/);
  });
});
