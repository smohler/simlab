// What to ask of a Start answer next: the what-ifs, each the same week with one thing changed, run
// beside the week as it is and drawn on the same charts (apps/render/shell/startplan.ts and
// startanswer.ts). Each is a real run of the changed lab: twice the experiments (the load study's
// own doubling, levers.ts `weeklyJob`), ten times one kind's failures (each instrument's own
// `fail_rate`, which stands in for the run's), or one more instrument of a kind (kinds.ts). Pure.
import { jobWith, weekly, weeklyJob, type Base } from "../analysis/levers.js";
import { moreFailures } from "../analysis/pairs.js";
import type { Job } from "../analysis/protocol.js";
import type { Instrument, Lab } from "../labmodel.js";
import { balanceOf, kindsOf, nameOf, withKinds } from "../labsheet/kinds.js";

/** A kind is named as `kindsOf` names it: its type, else what one of its class is called. `null`
 * fails every instrument. */
export type WhatIf = { kind: "double" } | { kind: "fail"; type: string | null } | { kind: "more"; type: string };

const lower = (s: string): string => s.toLowerCase();

export function whatIfTitle(w: WhatIf): string {
  if (w.kind === "double") return "What if the work doubles?";
  if (w.kind === "more") return `What if there were one more ${lower(w.type)}?`;
  return w.type ? `What if the ${lower(w.type)} fails?` : "What if instruments fail?";
}

/** The tip under its row. */
export function whatIfTip(w: WhatIf): string {
  if (w.kind === "double") return "Twice the experiments, on the same lab.";
  if (w.kind === "more") return "The same week with one more.";
  return w.type ? "Ten times its failures." : "Ten times the failures.";
}

/** Each instrument of `type` failing ten times as often as it does now. */
function failing(lab: Lab, type: string, rate: number): Lab {
  const fail = (i: Instrument): Instrument => (nameOf(i) === type ? { ...i, fail_rate: moreFailures(i.fail_rate ?? rate) } : i);
  return { ...lab, bench: lab.bench.map((b) => ({ ...b, instruments: b.instruments.map(fail) })) };
}

/** The lab with one more of `type`, dealt out as the lab is arranged. */
function oneMore(lab: Lab, type: string): Lab {
  const kinds = kindsOf(lab).map((k) => (k.name === type ? { ...k, n: k.n + 1 } : k));
  return withKinds(lab, kinds, lab.bench.length, balanceOf(lab));
}

/** The week `w` runs, or null when this lab cannot be asked it: a file that fixes each arrival
 * cannot double, and a kind is changed only on a lab of benches (workcells are the Lab sheet's). */
export function whatIfJob(b: Base, w: WhatIf): Job | null {
  if (w.kind === "double") {
    const n = weekly(b);
    return n === null ? null : weeklyJob(b, n * 2);
  }
  if (w.kind === "fail" && !w.type) return jobWith(b, { fail_rate: moreFailures(b.params.fail_rate) });
  if (!b.lab || b.lab.zone?.length) return null;
  return jobWith(b, {}, w.kind === "fail" ? failing(b.lab, w.type!, b.params.fail_rate) : oneMore(b.lab, w.type));
}
