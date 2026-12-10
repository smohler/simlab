// Rankings of the 29 scheduling rules, held per CONFIGURATION: the same week (lab, work,
// failures, seed) run once under every rule, as each rule's average experiment time, plus the
// rules that did not run it and why (an experiment file refuses a rule whose required input it
// does not declare). The suggestion callouts read one when it exists for what is on screen
// (suggest.ts).
//
// The ranking itself is the analysis slice's to compute (a Web Worker over the same WASM
// package); it hands each one in with `publishRanking`. Nothing here runs anything.

/** Rule name → average experiment time, in minutes. */
export type Ranking = Readonly<Record<string, number>>;

/** Rule name → why it did not run this week: a rule an experiment file refuses for an input
 * the file does not declare (edf with no deadlines), or one that finished nothing. Filed beside
 * the ranking so nothing that reads the ranking can pass the survivors off as every rule. */
export type Refusals = Readonly<Record<string, string>>;

const rankings = new Map<string, Ranking>();
const refusals = new Map<string, Refusals>();
const listeners = new Set<() => void>();

// Key order must not matter: two param objects holding the same values name one configuration.
function canonical(v: unknown): unknown {
  if (v === null || typeof v !== "object") return v;
  if (Array.isArray(v)) return v.map(canonical);
  const o = v as Record<string, unknown>;
  return Object.fromEntries(Object.keys(o).sort().map((k) => [k, canonical(o[k])]));
}

/**
 * The configuration a run belongs to: its params, its declared lab (or none) and its seed.
 * `omit` drops keys the comparison varies over — a ranking omits `scheduler_type`, since one
 * ranking covers every rule on the same week.
 */
export function configKey(params: Record<string, unknown>, lab: unknown, seed: number, omit: readonly string[] = []): string {
  const kept = Object.fromEntries(Object.entries(params).filter(([k]) => !omit.includes(k)));
  return JSON.stringify(canonical({ params: kept, lab: lab ?? null, seed }));
}

/** The key a ranking of all 29 rules is filed under for this configuration. */
export function rankingKey(params: Record<string, unknown>, lab: unknown, seed: number): string {
  return configKey(params, lab, seed, ["scheduler_type"]);
}

export function rankingFor(key: string): Ranking | null {
  return rankings.get(key) ?? null;
}

/** The rules that did not run on this configuration's ranking; empty when every rule ran. */
export function refusalsFor(key: string): Refusals {
  return refusals.get(key) ?? {};
}

/** File a finished ranking and the rules left out of it; everything reading rankings hears of it. */
export function publishRanking(key: string, ranking: Ranking, left: Refusals = {}): void {
  rankings.set(key, ranking);
  refusals.set(key, left);
  for (const fn of [...listeners]) fn();
}

export function onRanking(fn: () => void): () => void {
  listeners.add(fn);
  return () => listeners.delete(fn);
}

/** Test seam: no rankings, no listeners. */
export function resetRankings(): void {
  rankings.clear();
  refusals.clear();
  listeners.clear();
}
