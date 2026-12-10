// A compact live histogram of the selected distribution, redrawn on every
// param edit. Reuses the sampler that already backs the params
// (lib/distributions/sampling) so the preview matches what the sim will draw.
import { generateSamples } from "../../../lib/distributions/sampling.js";
import { DESIGN } from "../../../lib/design-tokens.js";
import type { DistValue } from "../../../lib/settings/types.js";

const SAMPLES = 800;
const BINS = 32;

export function makePreview(): HTMLCanvasElement {
  const c = document.createElement("canvas");
  c.className = "dist-preview";
  return c;
}

function histogram(vals: number[]): { bars: number[]; lo: number; hi: number } {
  const lo = Math.min(...vals);
  const hi = Math.max(...vals);
  const span = hi - lo || 1;
  const bars = new Array(BINS).fill(0);
  for (const v of vals) bars[Math.min(BINS - 1, Math.floor(((v - lo) / span) * BINS))]++;
  return { bars, lo, hi };
}

function drawBars(ctx: CanvasRenderingContext2D, bars: number[], w: number, h: number): void {
  const peak = Math.max(...bars, 1);
  const bw = w / bars.length;
  ctx.fillStyle = DESIGN.colors.chartBlue;
  bars.forEach((n, i) => {
    const bh = (n / peak) * (h - 2);
    ctx.fillRect(i * bw, h - bh, bw - 1, bh);
  });
}

export function drawPreview(canvas: HTMLCanvasElement, dist: DistValue): void {
  const ctx = canvas.getContext("2d");
  const w = (canvas.width = canvas.offsetWidth || 200);
  const h = (canvas.height = canvas.offsetHeight || 48);
  if (!ctx) return;
  ctx.clearRect(0, 0, w, h);
  if (dist.type === "none") return;
  const vals = generateSamples(dist as any, SAMPLES).filter(Number.isFinite);
  if (vals.length) drawBars(ctx, histogram(vals).bars, w, h);
}
