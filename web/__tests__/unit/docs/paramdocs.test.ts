// Registry integrity for the central parameter reference. The fixture is the same
// one tests/paramscontract.rs asserts on, so a param added in Rust and wired into
// the panel lands here undocumented and this fails. (Anchor collisions and
// see-also resolution across both registries are pinned in book.test.ts.)
import { describe, it, expect } from "vitest";
import { readFileSync } from "fs";
import { resolve } from "path";
import { PARAM_DOCS, docById, docByLabel, docFields } from "../../../lib/docs/index.js";

describe("parameter docs", () => {
  const fixture: Record<string, unknown> = JSON.parse(
    readFileSync(resolve(__dirname, "../../../../tests/fixtures/allparams.json"), "utf8"),
  );
  const documented = new Set(PARAM_DOCS.flatMap(docFields));

  it("documents every param the sim takes, and none it does not", () => {
    const missing = Object.keys(fixture).filter((k) => !documented.has(k));
    expect(missing, `undocumented params: ${missing.join(", ")}`).toEqual([]);
    const stale = [...documented].filter((f) => !(f in fixture));
    expect(stale, `docs reference unknown params: ${stale.join(", ")}`).toEqual([]);
  });

  // The label is the tooltip lookup key: a duplicate silently shadows an entry.
  it("resolves every entry by its unique label", () => {
    for (const d of PARAM_DOCS) expect(docByLabel(d.label)).toBe(d);
  });

  it("keeps the two run controls out of the param fields", () => {
    for (const id of ["seed", "speed"]) expect(docById(id)!.fields).toEqual([]);
  });
});
