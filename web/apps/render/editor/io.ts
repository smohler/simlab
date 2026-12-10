// A lab to and from a TOML file. The crate writes and parses it (`lab_to_toml` /
// `lab_from_toml`, wasm/src/lab.rs), so an exported file is byte-for-byte what
// `simlab --lab` reads and an imported one is validated by the same rules.
import { lab_from_toml, lab_to_toml } from "../../../wasm.js";
import type { Lab } from "../../../lib/labmodel.js";
import { bake } from "../../../lib/labtiming.js";
import { effective } from "./effective.js";
import { setValues } from "../../../lib/settings/store.js";
import { download } from "../widgets/download.js";

/** Download the lab AS IT RAN (see `bake`). Returns the refusal, or `null` once saved. */
export function exportToml(lab: Lab): string | null {
  const text = lab_to_toml(JSON.stringify(bake(lab, effective())));
  // A TOML export starts with a table header; only a refusal is a JSON object.
  if (text.startsWith("{")) return JSON.parse(text).error;
  download(text, labFileName(lab), "application/toml");
  return null;
}

/** A file's lab, or why it was refused (with the line and column). Changes nothing: the
 * import sheet previews it first, and only `adoptTransit` on "Replace my lab" writes. */
export function parseToml(text: string): Lab | string {
  const out = JSON.parse(lab_from_toml(text));
  return "error" in out ? out.error : (out as Lab);
}

// B2B/I2I stay the ONE transit setting: an imported lab's [transit] is written into the
// params store and dropped from the lab, rather than silently overriding values that would
// still be on screen showing something else.
export function adoptTransit(lab: Lab): Lab {
  const patch: Record<string, number> = {};
  if (lab.transit.within_bench !== undefined) patch.i2i_time = lab.transit.within_bench;
  if (lab.transit.between_benches !== undefined) patch.b2b_time = lab.transit.between_benches;
  setValues(patch);
  return { ...lab, transit: {} };
}

/** The file a lab exports as, and so the name `simlab --lab` would be handed. */
export function labFileName(lab: Lab): string {
  return `${slug(lab.lab.name ?? "lab")}.toml`;
}

function slug(name: string): string {
  return name.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "lab";
}
