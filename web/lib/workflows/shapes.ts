// "Something different every time": a discovery lab, every experiment drawn at random. The person
// picks the SHAPE the draws take, and it is set in the params store as the random week's ranges.
//
// What the generator lets a week say about shape (crates/workload/src/paths/plan/draw.rs): the
// plates per experiment (`samples_*`) and the processing rounds (`steps_*`), each drawn uniformly
// across its range when no `*_distribution` is set. A round splits its plates with a fixed chance
// (CONVERGE_PROB, 50%) into at most MAX_FANOUT (4) branches, and runs beside the previous round
// with a fixed chance (CONCURRENT_ROUND_PROB, 35%); those three are constants of the engine, not
// parameters. So "branchy" is said through the plates alone: with 3 or 4 a split round fans out
// two to four ways, with 1 nothing ever splits. How often a round splits cannot be raised here.
//
// Each shape also sets how many a week, so the default lab is about as busy as on the page's
// default week (measured against the server: 23-33% busy), rather than drowning in branchy work.
import type { Choice } from "./choice.js";

const pattern = (id: string, title: string, detail: string, plates: [number, number], rounds: [number, number], perWeek: number): Choice => ({
  id, title, detail,
  setup: { kind: "pattern", values: {
    samples_min: plates[0], samples_max: plates[1], samples_distribution: null,
    steps_min: rounds[0], steps_max: rounds[1], steps_distribution: null,
    total_experiments: perWeek,
  } },
});

export const SHAPES: readonly Choice[] = [
  pattern("branchy", "Very branchy", "3 to 4 plates that split and rejoin, 2 to 3 rounds; 300 a week.", [3, 4], [2, 3], 300),
  pattern("short", "Short chains", "One plate, 1 or 2 steps; 1,200 a week.", [1, 1], [1, 2], 1200),
  pattern("long", "Long chains", "One plate, 5 to 8 steps in a row; 400 a week.", [1, 1], [5, 8], 400),
  pattern("mix", "A mix of all three", "1 to 4 plates, 1 to 6 rounds; 400 a week.", [1, 4], [1, 6], 400),
];
