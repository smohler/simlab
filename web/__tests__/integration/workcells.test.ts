// @vitest-environment node
// Workcells and step ranges against the REAL engine: the WASM package `just build::web` (and so
// `just test::web`) builds into web/pkg/. Every other suite runs against vitest.setup.ts's mock of
// it, so this is where the page's JSON is pinned to what the crate writes, reads and runs: a lab
// with `[[zone]]` copies through `lab_to_toml`/`lab_from_toml`, the copy each experiment ran in,
// and a step's range in the file as the engine reads it, refused in the engine's own words.
import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { beforeAll, describe, expect, it, vi } from "vitest";
import type { Lab } from "../../lib/labmodel.js";
import { setBenchZone, setZoneTable, zonesOf } from "../../lib/labsheet/zones.js";
import { labForWork } from "../../lib/labsheet/kinds.js";
import { ranIn, tileGroups } from "../../lib/labsheet/cells.js";
import { EXAMPLES, copyOf, toSubmission } from "../../lib/work/explist.js";
import { readMinutes } from "../../lib/work/stepmins.js";
import { PAGE_DEFAULTS } from "../../lib/settings/store.js";
import type { SimOutput } from "../../lib/types.js";

const PKG = resolve(__dirname, "../../pkg");
type Wasm = typeof import("../../pkg/simlab_wasm.js");
let wasm: Wasm;

beforeAll(async () => {
  if (!existsSync(`${PKG}/simlab_wasm_bg.wasm`)) throw new Error("no web/pkg: run via `just test::web`, which builds it");
  wasm = await vi.importActual<Wasm>("../../pkg/simlab_wasm.js");
  wasm.initSync({ module: readFileSync(`${PKG}/simlab_wasm_bg.wasm`) });
});

/** One workcell (storage, a handler, a reader) and a bay in no zone with the bin. */
const plain: Lab = {
  lab: { name: "Cells" },
  transit: { within_bench: 0, between_benches: 0 },
  bench: [
    { name: "Cell", instruments: [
      { name: "Hotel", capacity: "storage", processing_time: 1 },
      { name: "Handler", capacity: "multi", duration: "long", processing_time: 10 },
      { name: "Reader", capacity: "single", duration: "short", processing_time: 30 },
    ] },
    { name: "Bay", instruments: [{ name: "Bin", capacity: "trash" }] },
  ],
};
/** The Cell bench in zone "cell", built three times, one experiment in progress in each. */
const cells = setZoneTable(setBenchZone(plain, 0, "cell"), "cell", 3, 1);
const json = (x: unknown): string => JSON.stringify(x);

describe("a lab with workcells, through the crate's writer and reader", () => {
  it("writes its [[zone]] table and reads it back unchanged", () => {
    const toml = wasm.lab_to_toml(json(cells));
    expect(toml).toContain("[[zone]]");
    const back: Lab = JSON.parse(wasm.lab_from_toml(toml));
    expect(back).not.toHaveProperty("error");
    expect(back.zone).toEqual([{ name: "cell", copies: 3, batches: 1 }]);
    expect(back.bench.map((b) => b.zone)).toEqual(["cell", undefined]);
    expect(zonesOf(back)).toEqual(zonesOf(cells));
    expect(wasm.lab_to_toml(json(back))).toBe(toml);
  });

  it("keeps a table with no batch limit as any", () => {
    const any = setZoneTable(cells, "cell", 2, null);
    const back: Lab = JSON.parse(wasm.lab_from_toml(wasm.lab_to_toml(json(any))));
    expect(back.zone).toEqual([{ name: "cell", copies: 2 }]);
  });
});

describe("a run on workcells", () => {
  const params = json({ ...PAGE_DEFAULTS, scheduler_type: "fcfs" });
  const list = [{ ...copyOf(EXAMPLES[0]), count: 6, plates: 1, zone: "cell" }];
  list[0].stages = [[{ name: "Dispense", type: "", cls: "ml", minutes: 10, plates: null }]];
  list[0].read = { name: "Read", type: "", minutes: 30, cls: "ss" };

  it("records which copy each experiment ran in, and builds the copies the grid groups", () => {
    const out: SimOutput = JSON.parse(wasm.simulate_experiments(params, toSubmission(list), json(cells), 1n));
    expect(out).not.toHaveProperty("error");
    expect(out.graph.lab?.benches).toEqual(["Cell 1", "Cell 2", "Cell 3", "Bay"]);
    expect(tileGroups(out.graph, 4).map((g) => g.cell && `${g.cell.zone} ${g.cell.copy} of ${g.cell.of}`)).toEqual(["cell 1 of 3", "cell 2 of 3", "cell 3 of 3", null]);
    expect(out.results.experiments).toHaveLength(6);
    for (const o of out.results.experiments) {
      expect([1, 2, 3]).toContain(o.copy);
      expect(ranIn(o, out.graph)).toBe(`cell ${o.copy}`);
      // Every visit to the zone's instruments was in the copy recorded.
      const visited = o.path.dots.flatMap((d) => d.steps).map((id) => out.graph.nodes[id].ops ?? {});
      expect(visited.filter((ops) => ops.zone).every((ops) => ops.copy === o.copy)).toBe(true);
    }
  });
});

describe("a step's minutes as a range", () => {
  const params = json(PAGE_DEFAULTS);
  // On the lab for the work: its reading is on a Single/Short plate reader, which the random layout lacks.
  const lab = json(labForWork([EXAMPLES[0]]));
  const withMinutes = (text: string): string => {
    const e = copyOf(EXAMPLES[0]);
    e.stages[0][0].minutes = readMinutes(text)!;
    return toSubmission([e]);
  };

  it("is a duration the engine reads", () => {
    const out = JSON.parse(wasm.describe_experiments(params, withMinutes("10-20"), lab, 1n));
    expect(out).not.toHaveProperty("error");
  });

  it("is refused in the engine's words when it is not one", () => {
    const out = JSON.parse(wasm.describe_experiments(params, withMinutes("20-10"), lab, 1n));
    expect(out.error).toContain("min (20) must be less than max (10)");
  });
});
