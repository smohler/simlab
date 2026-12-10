// Distribution sampling functions

import { DistributionConfig } from "./types";

export function normalSample(mean: number, stdDev: number): number {
  const u1 = Math.random();
  const u2 = Math.random();
  const z = Math.sqrt(-2 * Math.log(u1)) * Math.cos(2 * Math.PI * u2);
  return mean + z * stdDev;
}

export function lognormalSample(mu: number, sigma: number): number {
  const z = normalSample(0, 1);
  return Math.exp(mu + sigma * z);
}

function generateV(c: number): [number, number] {
  let x, v;
  do {
    x = normalSample(0, 1);
    v = 1 + c * x;
  } while (v <= 0);
  return [x, v * v * v];
}

function isAcceptedSample(u: number, x: number, d: number, v: number): boolean {
  if (u < 1 - 0.0331 * x * x * x * x) return true;
  return Math.log(u) < 0.5 * x * x + d * (1 - v + Math.log(v));
}

export function gammaSample(shape: number, scale: number): number {
  if (shape < 1) {
    return gammaSample(shape + 1, scale) * Math.pow(Math.random(), 1 / shape);
  }
  const d = shape - 1 / 3;
  const c = 1 / Math.sqrt(9 * d);
  while (true) {
    const [x, v] = generateV(c);
    const u = Math.random();
    if (isAcceptedSample(u, x, d, v)) return d * v * scale;
  }
}

/** Beta on [min, max] as the ratio of two unit-scale gammas — the same
 * parametrisation as sim/sampling.rs's `sample_beta`, which also falls back to
 * Beta(1,1) (flat) when a shape is non-positive rather than returning NaN. */
export function betaSample(alpha: number, beta: number, min: number, max: number): number {
  const a = alpha > 0 ? alpha : 1;
  const b = beta > 0 ? beta : 1;
  const x = gammaSample(a, 1);
  const u = x / (x + gammaSample(b, 1));
  return min + u * (max - min);
}

export const SAMPLE_GENERATORS: Record<string, (params: any) => number> = {
  constant: (p) => p.value,
  beta: (p) => betaSample(p.alpha, p.beta, p.min, p.max),
  normal: (p) => normalSample(p.mean, p.std_dev),
  lognormal: (p) => lognormalSample(p.mu, p.sigma),
  uniform: (p) => p.min + Math.random() * (p.max - p.min),
  exponential: (p) => -Math.log(Math.random()) / p.lambda,
  gamma: (p) => gammaSample(p.shape, p.scale),
};

export function generateSample(dist: DistributionConfig): number {
  const generator = SAMPLE_GENERATORS[dist.type];
  return generator ? generator(dist.params) : 0;
}

export function generateSamples(dist: DistributionConfig, count: number): number[] {
  const samples: number[] = [];
  for (let i = 0; i < count; i++) {
    samples.push(generateSample(dist));
  }
  return samples;
}
