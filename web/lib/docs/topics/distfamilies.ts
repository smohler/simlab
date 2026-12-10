// The seven distribution families, one entry each. The facts line lists the family's
// parameters by the names the distribution editor and a settings file use.
import type { TopicDoc } from "../types.js";

export const DIST_FAMILY_TOPICS: readonly TopicDoc[] = [
  {
    id: "dist-constant",
    title: "Constant",
    chapter: "distributions",
    facts: "Parameters: value",
    summary: "One fixed value, every draw.",
    body: [
      "The same as entering a plain number. Avoid it as the distribution of a count: limited to the count's range, it gives every experiment the fewest.",
    ],
    see: ["dist-precedence", "dist-model"],
  },
  {
    id: "dist-normal",
    title: "Normal",
    chapter: "distributions",
    facts: "Parameters: mean, std_dev",
    summary: "A symmetric spread around a mean; the usual choice for a well-behaved duration.",
    body: [
      "Most draws fall within one standard deviation of the mean. When the standard deviation is large against the mean, some draws would be negative; they are raised to the 0.1-minute minimum, which pushes the average above the mean. For a wide spread that must stay positive, use lognormal or gamma.",
    ],
    see: ["dist-lognormal", "dist-gamma", "dist-degenerate"],
  },
  {
    id: "dist-lognormal",
    title: "Lognormal",
    chapter: "distributions",
    facts: "Parameters: mu, sigma",
    summary: "Right-skewed and always positive: usually short, occasionally long.",
    body: [
      "mu and sigma are the mean and standard deviation of the value's logarithm. The median is exp(mu) and the mean exp(mu + sigma²/2), so raising sigma at a fixed mu raises the mean as well as the spread. It suits a step that usually takes 20 minutes but sometimes 90.",
    ],
    see: ["dist-normal", "dist-gamma"],
  },
  {
    id: "dist-beta",
    title: "Beta",
    chapter: "distributions",
    facts: "Parameters: alpha, beta, min, max",
    summary: "Any shape between two bounds.",
    body: [
      "A beta shape stretched over the range from min to max. With both alpha and beta above 1 the draws gather in a hump inside the range; below 1 they gather at both ends. Alpha below beta leans toward min, above it toward max, and alpha = beta = 1 is exactly uniform. Both at 0 has no meaningful value.",
    ],
    see: ["dist-uniform", "dist-degenerate"],
  },
  {
    id: "dist-uniform",
    title: "Uniform",
    chapter: "distributions",
    facts: "Parameters: min, max",
    summary: "Every value between two bounds equally likely.",
    body: [
      "The average is the midpoint. For a count, a uniform distribution is the same as giving the range alone; for a time, which has no range of its own, it sets one. Use it when you know only the bounds; if you also know values cluster in the middle, beta with alpha = beta = 2 is usually closer.",
    ],
    see: ["dist-beta", "dist-precedence"],
  },
  {
    id: "dist-exponential",
    title: "Exponential",
    chapter: "distributions",
    facts: "Parameters: lambda",
    summary: "Memoryless; the mean is 1 / lambda.",
    body: [
      "lambda is a rate: 0.05 gives a mean of 20 minutes. Its spread is fixed, the standard deviation equal to the mean, which makes it the natural model of a purely random hold time. It is gamma with shape 1; use gamma for the same mean with less spread. lambda = 0 has no meaningful value.",
    ],
    see: ["dist-gamma", "dist-degenerate", "burstiness"],
  },
  {
    id: "dist-gamma",
    title: "Gamma",
    chapter: "distributions",
    facts: "Parameters: shape, scale",
    summary: "Always positive, with an adjustable spread.",
    body: [
      "The mean is shape × scale and the relative spread 1 / √shape: at a fixed mean, a larger shape tightens the draws. Shape 1 is exponential, and a large shape approaches a normal. Burstiness uses gamma-shaped gaps between arrivals to clump or space them, without changing how many arrive.",
    ],
    see: ["burstiness", "arrival-curve", "dist-exponential"],
  },
];
