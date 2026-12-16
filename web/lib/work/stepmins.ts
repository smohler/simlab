// A step's minutes as the Work list shows and takes them: a number ("15"), a range ("10-20", a
// uniform draw), a spread ("30 ± 5", a normal one), or any family an instrument's processing_time
// takes, set through the distribution control. The value IS the experiment file's `duration`
// (`lab_manifest::Timing`), so the list writes it as the engine reads it. Whether it is a valid
// one is the engine's to say: the list is checked by `describe_experiments` on every edit.
import type { Timing } from "../labmodel.js";
import { meanMinutes } from "../labtiming.js";

const NUM = String.raw`(\d+(?:\.\d+)?|\.\d+)`;
const RANGE = new RegExp(String.raw`^${NUM}\s*(?:-|–|—|to)\s*${NUM}$`, "i");
const SPREAD = new RegExp(String.raw`^${NUM}\s*(?:±|\+-|\+/-)\s*${NUM}$`);

const fig = (x: number): string => String(+Number(x).toFixed(2));

/** "15", "10–20", "30 ± 5", "~36" (another family, by its mean). */
export function minutesText(t: Timing): string {
  if (typeof t === "number") return fig(t);
  const p = t as Record<string, number>;
  if (t.distribution === "uniform") return `${fig(p.min)}–${fig(p.max)}`;
  if (t.distribution === "normal") return `${fig(p.mean)} ± ${fig(p.std_dev)}`;
  return `~${fig(meanMinutes(t))}`;
}

/** "gamma, mean 36 min": the family behind a "~" face; empty for a number. */
export function minutesTitle(t: Timing): string {
  return typeof t === "number" ? "" : `${t.distribution}, mean ${fig(meanMinutes(t))} min`;
}

/** What someone typed, as a duration; undefined when it is none of the three forms. */
export function readMinutes(text: string): Timing | undefined {
  const t = text.trim();
  if (new RegExp(`^${NUM}$`).test(t)) return Number(t);
  const range = RANGE.exec(t);
  if (range) return { distribution: "uniform", min: Number(range[1]), max: Number(range[2]) };
  const spread = SPREAD.exec(t);
  if (spread) return { distribution: "normal", mean: Number(spread[1]), std_dev: Number(spread[2]) };
  return undefined;
}
