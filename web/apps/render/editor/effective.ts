// The values a run actually used for what a lab leaves unstated: the four class
// distributions (an instrument with no time of its own draws from its class's) and B2B/I2I.
// Read here once, from the params store, so the inspector's "class default" figure and the
// export's baked times cannot disagree about what the default is.
import type { ClassKey } from "../../../lib/labmodel.js";
import type { Effective } from "../../../lib/labtiming.js";
import { getValue, num } from "../../../lib/settings/store.js";
import type { DistValue } from "../../../lib/settings/types.js";

const KEYS: Record<ClassKey, string> = {
  st: "single_short_time", ss: "single_short_time", sl: "single_long_time", ms: "multi_short_time", ml: "multi_long_time",
};

export function classDefault(key: ClassKey): DistValue {
  return getValue(KEYS[key]) as DistValue;
}

export function effective(): Effective {
  const classes = Object.fromEntries(Object.keys(KEYS).map((k) => [k, classDefault(k as ClassKey)])) as Record<ClassKey, DistValue>;
  return { classes, i2i: num("i2i_time"), b2b: num("b2b_time") };
}
