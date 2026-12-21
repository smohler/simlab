// node_type_ratios: six shares (Storage, Single/Long, Multi/Short, Multi/Long, Trash, Single/Short)
// that must sum to 1 — the Rust side rejects anything else. Single/Short came sixth, so a file of
// five reads it as 0 (`parameters/ratios.rs`). After one share moves the whole vector is
// normalized back to 1. All-zero can't normalize, so it falls back to an even split.
// Moved from apps/render/panel/ratios.ts with the ribbon; behaviour-preserving.
export const RATIO_LABELS = ["Storage", "Single/Long", "Multi/Short", "Multi/Long", "Trash", "Single/Short"] as const;

export function normalizeRatios(raw: number[]): number[] {
  const clamped = raw.map((v) => (v > 0 && Number.isFinite(v) ? v : 0));
  const sum = clamped.reduce((a, b) => a + b, 0);
  if (sum <= 0) return raw.map(() => 1 / raw.length);
  return clamped.map((v) => v / sum);
}
