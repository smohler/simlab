// advanced/ — the 3 rules named after completion-time and bench-aware placement, and ewr. critical, a
// load-only alias, was merged into heft in slice 10 and has no entry of its
// own: heft's says so. Each entry says what the rule does (the 2026-11-28 scheduler audit): heft is
// the algorithm it is named after, mct, and benchaware is simlab's
// own heuristic, stated as one. (capacity.rs, the old storage-entry scan, was deleted in rebuild slice 5b, and rank.rs,
// the nominal chain, in slice 10.)
import type { TopicDoc } from "../types.js";
import { ruleTopic } from "./ruletopic.js";

export const ADVANCED_SCHED_TOPICS: readonly TopicDoc[] = [
  ruleTopic("mct", "Admission: first submitted · Instruments: least completion time", [
    "Minimum completion time, immediate mode (Armstrong, Hensgen and Kidd 1998, SmartNet; Braun et al. 2001). A step goes where it would FINISH first: the later of its arrival (its trip) and the end of everything ahead, plus that instrument's own minutes. So a busy fast instrument can beat an idle slow one. Ties go to the lowest id. Instruments serve first-come.",
    "On identical instruments with equal trips it equals fcfs and balanced. heft places the same way and adds its rank order.",
  ], ["b2b-time", "i2i-time", "sched-heft"]),
  ruleTopic("heft", "Admission: greatest step rank · Instruments: greatest upward rank, placed by earliest finish", [
    "Heterogeneous Earliest Finish Time (Topcuoglu, Hariri and Wu, 2002). Phase 1: a step's upward rank is its planned minutes (declared, else its class mean) plus the longest way on through the experiment's step graph, each hop at the mean transit between the two classes, the last step adding its hop and return to storage. A freed instrument serves the greatest rank. A retrieval carries its next step's rank plus the hop there and its own minutes, a return its own. Ranks are fixed at arrival.",
    "Phase 2 places each step by earliest finish: the trip, the work waiting there, and that instrument's own minutes. critical (longest remaining path first) was merged into it: that name loads heft, with a note, and is not offered, ranked or benched.",
  ], ["sched-coffman", "sched-benchaware"]),
  ruleTopic("benchaware", "Admission: first submitted · Instruments: earliest finish + bench load per instrument", [
    "A simlab heuristic with no published algorithm (the nearest literature is join-the-least-loaded server group). A step goes to the instrument of least earliest finish + 1 x load, where load is the minutes in service, under repair, queued or travelling at the bench's instruments that can serve the step, divided by their number. So a bench is not loaded for being bigger or for storage traffic, and among similar finishes the less loaded wins. The weight 1 is fixed. There is no locality term. Instruments serve first-come, and a failure's reroute uses this rule.",
  ], ["dist-balance", "sched-momentum", "failures"]),
  ruleTopic("ewr", "Admission: least work remaining · Instruments: least priced work remaining, placed by least insertion cost", [
    "Experiment-weighted routing. Every waiting step x weighs w = 1 / K, K its experiment's key in prw (its remaining work, each pool's minutes at that pool's price), and every instrument serves in prw's order. When a step e is ready, for each instrument that may serve it: the work already on its way there counts as ahead, then the waiting steps of key at most e's; e would start after those, after any step of larger key that starts before e arrives, and not before e arrives. It would then go ahead of the remaining larger-key steps J.",
    "The cost there is start + p + p x the sum over J of K_e / K_x, p e's minutes there. Divided by K_e it is exactly the rise in the sum of w x finish time over that queue if nothing else arrives: e finishes at start + p and each step of J p later. The step goes to the least cost; ties to the earliest start as fcfs counts it, then the lowest instrument. With every key equal and equal minutes nothing is overtaken and the cost is the work there plus p, which is earliest start when trips are nil. Storage admits by least work remaining, unpriced.",
  ], ["sched-prw", "sched-mct"]),
];
