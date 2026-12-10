// The levers on work that is written down: an experiment file states its own counts and minutes, so
// "more experiments" and "faster instruments" change the file, where changing the parameters would
// change nothing it reads (crates/workload/src/protocol/).

interface Entry {
  count?: number;
  steps: { duration?: number }[];
  measure_min?: number;
  retrieve_min?: number[];
  return_min?: number[];
}

const entries = (text: string): Entry[] => JSON.parse(text).experiments ?? [];
const write = (experiments: Entry[]): string => JSON.stringify({ experiments });

/** How many experiments the file's counts stand for; null unless every entry has one, because an
 * entry at a minute of its own cannot be had half as often. */
export function counted(text: string): number | null {
  const all = entries(text);
  return all.length && all.every((e) => e.count) ? all.reduce((n, e) => n + e.count!, 0) : null;
}

/** The file with its counts scaled to about `total` experiments, every entry kept. */
export function withTotal(text: string, total: number): string {
  const now = counted(text);
  if (!now || now === total) return text;
  return write(entries(text).map((e) => ({ ...e, count: Math.max(1, Math.round((e.count! * total) / now)) })));
}

/** The file with every minute it states scaled by `f`; 0 stays the instrument's own time. */
export function withTimes(text: string, f: number): string {
  if (f === 1) return text;
  const times = (v?: number[]): number[] | undefined => v?.map((m) => m * f);
  const scaled = (e: Entry): Entry => ({
    ...e,
    steps: e.steps.map((s) => (s.duration ? { ...s, duration: s.duration * f } : s)),
    ...(e.measure_min ? { measure_min: e.measure_min * f } : {}),
    ...(e.retrieve_min ? { retrieve_min: times(e.retrieve_min) } : {}),
    ...(e.return_min ? { return_min: times(e.return_min) } : {}),
  });
  return write(entries(text).map(scaled));
}
