// The commit this bundle was built from, and the URLs that carry it (#78). A static host caches
// every file for minutes under its plain name, so a deploy could pair a new render.js with an old
// wasm-bindgen glue or binary, and the glue and the binary must match. Every URL a bundle loads is
// asked for with `?v=<commit>` instead, so a bundle only ever loads the files of its own build:
// the worker (here), the WASM binary (web/wasm.ts) and the glue's import (tools/stamp.ts, at build).
//
// Moved from lib/version.ts unchanged (behaviour-preserving) when chains D and E together put 17
// files in web/lib/, one over quality.toml's limit.
declare const SIMLAB_COMMIT: string | undefined;

/** `just build::web` defines it; a test or an unbuilt module has none. */
export function buildCommit(): string | undefined {
  return typeof SIMLAB_COMMIT === "undefined" ? undefined : SIMLAB_COMMIT;
}

/** `path` with this build's commit as its query, or as it is when there is no build. */
export function versioned(path: string): string {
  const commit = buildCommit();
  return commit ? `${path}?v=${encodeURIComponent(commit)}` : path;
}
