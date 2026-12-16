// The one door to the WASM package (#83). Every module of the page and of the analysis worker
// imports the engine from here, never from `pkg/` by its own relative path, because this file
// sits beside the bundles it ends up in (web/render.js, web/analysis.js): with
// `--external='./pkg/*'` (.just/build.just) bun keeps this one specifier verbatim,
// and from either bundle it names web/pkg/. Both then load the one wasm-bindgen glue and its
// one binary, pkg/simlab_wasm_bg.wasm, under one URL. A deeper module's `../../pkg/...` would
// never match the external, so bun inlined a copy of the glue into each bundle, each of which
// fetched the binary beside itself, which is why the build used to copy it into web/.
//
// The binary is asked for by `wasmUrl()`, with the build's commit (#78); the glue's own default
// would drop the `?v=` that tools/stamp.ts puts on the glue's URL.
//
// Named, not `export *`: bun 1.4 bundles a star re-export of an external module into a reference
// to a namespace it never declares. A name used but not listed here fails the build by name.
import { versioned } from "./lib/http/version.js";

export {
  default,
  describe_experiments,
  lab_from_toml,
  lab_step,
  lab_to_toml,
  lab_zones,
  load_point,
  sample_dags,
  simulate,
  simulate_experiments,
  simulate_lab,
  summarize,
  week_file,
  zone_step,
} from "./pkg/simlab_wasm.js";

/** This build's WASM binary, for `init`: web/pkg/, beside the glue. */
export function wasmUrl(): URL {
  return new URL(versioned("./pkg/simlab_wasm_bg.wasm"), import.meta.url);
}
