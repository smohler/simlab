// A build step of `just build::web` (#78): give each bundle's import of the WASM glue its build's
// commit, `./pkg/simlab_wasm.js?v=<commit>`. bun keeps that external specifier verbatim
// (web/wasm.ts) and cannot put a define into one, so it is stamped here, after bundling. The
// binary's URL and the worker's are versioned at run time (lib/http/version.ts), the same way.
//
// Above the bundles, the two pages name their entry bundle and the stylesheet. The tracked HTML
// stays plain (Rocket and the desktop app send no-store, so nothing there caches); a static
// host's copy of each page is stamped by `stampPage` where the page is staged for it, the Pages
// deploy (#77), so a fresh page never runs a cached render.js or docs.js of an older build.
//
// Only the bundles' import of the glue is stamped: today's glue imports nothing of its own. A
// crate that adds JS snippets (`./snippets/...`) would need those stamped as well.
//
//   bun web/tools/stamp.ts <commit> web/render.js web/analysis.js   (bundles)
//   bun web/tools/stamp.ts <commit> <staged>/index.html <staged>/docs.html   (pages)
const GLUE = /(["'])\.\/pkg\/simlab_wasm\.js\1/g;
const ENTRY = /\b(src|href)="((?:\.\/)?(?:render\.js|docs\.js|dist\/styles\.css))"/g;

/** `text` with every `pattern` match rewritten by `to`; refuses a file with none, because then
 * the build has changed under it and a stale pairing would go unnoticed. */
function rewrite(text: string, pattern: RegExp, to: (...m: string[]) => string, what: string): string {
  let found = false;
  const out = text.replace(pattern, (...m: string[]) => ((found = true), to(...m)));
  if (!found) throw new Error(`no ${what} to stamp`);
  return out;
}

/** `js` with every import of the glue asking for `version`'s copy. */
export function stamp(js: string, version: string): string {
  const v = encodeURIComponent(version);
  return rewrite(js, GLUE, (_, q) => `${q}./pkg/simlab_wasm.js?v=${v}${q}`, "import of ./pkg/simlab_wasm.js");
}

/** `html` with its entry bundle and stylesheet asking for `version`'s copy. */
export function stampPage(html: string, version: string): string {
  const v = encodeURIComponent(version);
  return rewrite(html, ENTRY, (_, attr, url) => `${attr}="${url}?v=${v}"`, "entry bundle or stylesheet");
}

if (import.meta.main) {
  const [version, ...files] = process.argv.slice(2);
  if (!version || !files.length) throw new Error("usage: stamp.ts <commit> <bundle or page>...");
  for (const f of files) {
    const text = await Bun.file(f).text();
    await Bun.write(f, f.endsWith(".html") ? stampPage(text, version) : stamp(text, version));
  }
}
