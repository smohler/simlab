// The static demo's file set (#77): what `.github/workflows/pages.yml` uploads to GitHub Pages,
// copied out of a built web/ (`SIMLAB_STATIC=1 just build::web`) into a folder of its own. Never
// web/ itself: it holds node_modules, the TypeScript sources and the tests.
//
// Staging is also where the pages are versioned (#78): `stampPage` gives the staged index.html
// and docs.html `?v=<commit>` on their entry bundle and stylesheet, with the same commit the
// build stamped into the bundles. A static host caches (~10 minutes on Pages), so a fresh page
// must never run a cached render.js of an older build. The tracked pages stay plain: Rocket and
// the desktop app send no-store.
//
// It refuses, by name, a set that would not run as built: a runtime file missing, bundles built
// for another commit than the one asked for, WASM glue with JS snippets (stamp.ts versions only
// the glue), or a page or the stylesheet naming a local file the set does not hold.
//
//   bun web/tools/stage.ts <commit> <out>   (run from the repository root)
import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, posix } from "node:path";
import { stampPage } from "./stamp.js";

/** The files the two pages load, relative to web/ and to the staged folder alike. */
export const RUNTIME = [
  "index.html", "docs.html", "favicon.ico", "icon.svg", "apple-touch-icon.png", "og.png",
  "fonts", "dist/styles.css", "render.js", "analysis.js", "docs.js",
  "pkg/simlab_wasm.js", "pkg/simlab_wasm_bg.wasm",
] as const;

const PAGES = ["index.html", "docs.html"];
const BUNDLES = ["render.js", "analysis.js"];

/** Throws unless every runtime file is in `web`, built for `commit`, with no glue snippets. */
function checkBuilt(web: string, commit: string): void {
  const missing = RUNTIME.filter((f) => !existsSync(join(web, f)));
  if (missing.length) throw new Error(`not built: ${missing.join(", ")} missing in ${web}`);
  if (existsSync(join(web, "pkg/snippets"))) throw new Error("pkg/snippets: stamp.ts does not version glue snippets");
  const glue = `./pkg/simlab_wasm.js?v=${encodeURIComponent(commit)}`;
  const stale = BUNDLES.filter((b) => !readFileSync(join(web, b), "utf8").includes(glue));
  if (stale.length) throw new Error(`${stale.join(", ")} not built for ${commit}: rebuild with just build::web`);
}

/** The local files `text` (a page, or the stylesheet at `at`) names, as paths in the set. */
export function localRefs(text: string, at: string): string[] {
  const attrs = [...text.matchAll(/\s(?:src|href)=(["'])((?:(?!\1)[^#])+)/g)].map((m) => m[2]);
  const urls = [...text.matchAll(/url\(\s*["']?([^"')]+)/g)].map((m) => m[1]);
  return [...attrs, ...urls]
    .map((u) => u.split("?")[0])
    .filter((u) => u && !/^[a-z][a-z0-9+.-]*:/i.test(u) && !u.startsWith("//"))
    .map((u) => posix.normalize(posix.join(posix.dirname(at), u)));
}

/** Throws unless every local file a staged page or the stylesheet names is in `out`. */
function checkRefs(out: string): void {
  const named = [...PAGES, "dist/styles.css"].flatMap((f) => localRefs(readFileSync(join(out, f), "utf8"), f));
  const missing = [...new Set(named)].filter((f) => !existsSync(join(out, f)));
  if (missing.length) throw new Error(`named but not staged: ${missing.join(", ")}`);
}

/** Copies the runtime set of the built `web` into a fresh `out` and stamps its pages. */
export function stage(web: string, out: string, commit: string): void {
  checkBuilt(web, commit);
  rmSync(out, { recursive: true, force: true });
  for (const f of RUNTIME) {
    mkdirSync(dirname(join(out, f)), { recursive: true });
    cpSync(join(web, f), join(out, f), { recursive: true });
  }
  for (const p of PAGES) writeFileSync(join(out, p), stampPage(readFileSync(join(out, p), "utf8"), commit));
  checkRefs(out);
}

if (import.meta.main) {
  const [commit, out] = process.argv.slice(2);
  if (!commit || !out) throw new Error("usage: stage.ts <commit> <out>");
  stage("web", out, commit);
}
