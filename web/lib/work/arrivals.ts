// The Work sheet's histogram: the week's actual arrivals per hour, from the run on screen (each
// outcome's `requested`, when it was submitted), as bars in a box of fixed height. A day
// boundary leaves a small gap, so the seven days read as seven humps. Pure numbers;
// apps/render/work/ draws the SVG.

const HOUR = 60;
export const DAY = 1440;

/** Arrivals per hour over `[0, span)`. An arrival at or past the end lands in the last hour. */
export function hourlyCounts(arrivals: readonly number[], span: number): number[] {
  const bins = Math.max(1, Math.ceil(span / HOUR));
  const counts = new Array<number>(bins).fill(0);
  for (const t of arrivals) counts[Math.min(bins - 1, Math.max(0, Math.floor(t / HOUR)))]++;
  return counts;
}

export interface Bar {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface Histogram {
  bars: Bar[];
  width: number;
  height: number;
}

/** Bar width, the space between bars, and the extra space at each day boundary. */
const BAR = { w: 4, gap: 1, day: 3 } as const;

/** Bars scaled so the busiest hour fills `height`; an empty hour keeps a 1px tick, so the
 * nights read as quiet rather than missing. */
export function histogram(counts: readonly number[], height: number): Histogram {
  const top = Math.max(1, ...counts);
  const perDay = DAY / HOUR;
  const bars = counts.map((c, i) => {
    const h = Math.max(1, Math.round((c / top) * height));
    const x = i * (BAR.w + BAR.gap) + Math.floor(i / perDay) * BAR.day;
    return { x, y: height - h, w: BAR.w, h };
  });
  const last = bars[bars.length - 1];
  return { bars, width: last ? last.x + last.w : 0, height };
}

/** The busiest hour, for the histogram's accessible name. */
export function histogramLabel(counts: readonly number[]): string {
  const total = counts.reduce((a, b) => a + b, 0);
  const top = Math.max(0, ...counts);
  return `Arrivals per hour across the run: ${total} in all, at most ${top} in one hour`;
}
