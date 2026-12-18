// The configuration on screen as every comparison reads it — params, declared lab, experiment
// file, seed — and the ranking of the 31 rules on it (with the rules that did not run it), run in the analysis worker and handed to
// lib/week/ranking.ts, where the Lab view's suggestion callouts pick it up.
//
// After each local run that lands on screen, a light week (one the page itself runs in WASM,
// computeroute.ts) is ranked in the background, so the Lab view can say which rule is fastest
// without being asked. A heavy one is ranked only when someone opens the ranking.
import { publishRanking, rankingFor, rankingKey, refusalsFor, type Ranking, type Refusals } from "../../lib/week/ranking.js";
import { rankingJobs, toCells, toRanking, toRefusals } from "../../lib/analysis/rank.js";
import type { Base } from "../../lib/analysis/levers.js";
import type { Outcome } from "../../lib/analysis/protocol.js";
import { activeExperimentFile } from "../../lib/work/expfile.js";
import { fidelityMode } from "../../lib/fidelitymode.js";
import { computeRoute } from "../render/computeroute.js";
import { labDraft } from "../render/editor/store.js";
import { collectParams, onRunApplied, readSeed, runSize } from "../render/state.js";
import { runLatest, type Progress } from "./client.js";

export function currentBase(): Base {
  const file = activeExperimentFile();
  return { params: collectParams(), lab: labDraft(), experiments: file ? file.text : null, seed: readSeed() };
}

/** The ranking key for `b`: the experiment file is part of the week, so part of the key. */
function baseRankingKey(b: Base): string {
  return rankingKey({ ...b.params, experiments: b.experiments }, b.lab, b.seed);
}

/** The ranking for what is on screen now, if it has been run. */
export function currentRanking(): Ranking | null {
  return rankingFor(baseRankingKey(currentBase()));
}

/** The rules that did not run the ranking for what is on screen, and why; empty when all ran. */
export function currentRefusals(): Refusals {
  return refusalsFor(baseRankingKey(currentBase()));
}

/** Each ranked configuration's one-batch cells, by ranking key. */
const cellsByKey = new Map<string, string[]>();

/** The one-batch cells of the lab on screen, once it has been ranked; empty for most labs. */
export function currentCells(): string[] {
  return cellsByKey.get(baseRankingKey(currentBase())) ?? [];
}

/** A ranking and the rules left out of it. */
export interface Ranked {
  ranking: Ranking;
  refusals: Refusals;
}

/** File the ranking `rankingJobs(b)` produced (its outcomes, in that order). */
export function publishFrom(b: Base, outcomes: readonly (Outcome | undefined)[]): Ranked {
  const r = { ranking: toRanking(outcomes), refusals: toRefusals(outcomes) };
  cellsByKey.set(baseRankingKey(b), toCells(outcomes));
  publishRanking(baseRankingKey(b), r.ranking, r.refusals);
  return r;
}

/** Rank the 31 rules on `b`; `null` when a newer ranking superseded this one. */
export async function rank(b: Base, progress?: (p: Progress) => void): Promise<Ranked | null> {
  const outcomes = await runLatest("rank", rankingJobs(b), progress);
  return outcomes ? publishFrom(b, outcomes) : null;
}

const AUTO_DELAY_MS = 400;
let timer: ReturnType<typeof setTimeout> | undefined;

function autoRank(): void {
  const b = currentBase();
  const file = activeExperimentFile();
  if (rankingFor(baseRankingKey(b)) || computeRoute(runSize(b.params, b.lab, file)) !== "wasm") return;
  void rank(b);
}

/** Rank each light week shortly after it lands on screen (a local run only). */
export function mountAutoRank(): void {
  onRunApplied(() => {
    if (fidelityMode() === "cloud") return;
    clearTimeout(timer);
    timer = setTimeout(autoRank, AUTO_DELAY_MS);
  });
}
