// How a time or count is drawn: fixed values and distributions, ranges and their precedence,
// and what happens with parameters that make no sense. The seven families are in
// distfamilies.ts. (The entry on the parameter file's variant order was removed: it concerned
// the code, not the app.)
import type { TopicDoc } from "../types.js";

export const DIST_MODEL_TOPICS: readonly TopicDoc[] = [
  {
    id: "dist-model",
    title: "Fixed values and distributions",
    chapter: "distributions",
    summary: "A time is either a fixed number of minutes or a distribution drawn afresh each time.",
    body: [
      "Wherever a time is set, in All settings, the Lab sheet or an instrument's details, it can be a fixed value or a distribution. A fixed value is used as it is. A distribution is drawn again for every use, so two visits to one instrument can take different times.",
      "Drawn times and counts are never below 0.1, because a step cannot take no time. Probabilities, such as the failure rate, are used exactly as given.",
    ],
    see: ["dist-degenerate", "single-short-time", "samples-distribution"],
  },
  {
    id: "dist-precedence",
    title: "Ranges and distributions for counts",
    chapter: "distributions",
    summary: "Without a distribution a count is drawn evenly across its range; with one, the range only limits it.",
    body: [
      "Plates and processing rounds each have a range, a fewest and a most. With no distribution, each experiment's count is drawn evenly across that range. With a distribution, the distribution decides the count and the range only limits it.",
      "A fixed value is therefore a poor choice of distribution for a count: limited to the range, it gives every experiment the same count and makes the most meaningless.",
    ],
    see: ["samples", "steps", "samples-distribution", "steps-distribution"],
  },
  {
    id: "dist-degenerate",
    title: "Parameters out of range",
    chapter: "distributions",
    summary: "A distribution that cannot produce a sensible value gives the minimum, never an endless time.",
    body: [
      "An exponential with rate 0, or a beta with both shapes 0, has no finite value to give. simlab treats the draw as 0, and a time then as the 0.1-minute minimum, so the run continues and the result reads as the shortest possible step rather than one that never ends. A uniform range given backwards gives its first bound.",
    ],
    see: ["dist-model", "dist-exponential", "dist-beta"],
  },
];
