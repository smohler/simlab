// timing/ — the 11 rules named after length, remaining-work and deadline policies, and prw. Each entry
// says what the rule does. edf, dms, rms and llf (rebuild slice 7a) and sjf, ljf, srtf, lrtf and
// hrrn, wfq and coffman are the policies they are named after,
// native on the event core (see sched-preempt for what preemption means here).
import type { TopicDoc } from "../types.js";
import { ruleTopic } from "./ruletopic.js";

export const TIMING_SCHED_TOPICS: readonly TopicDoc[] = [
  ruleTopic("sjf", "Admission: least total work · Instruments: least total work", [
    "Shortest job first (Smith 1956, SPT; Conway, Maxwell and Miller 1967). TOTAL WORK is the instrument-minutes of the whole plan: every processing step (counted per plate on a single-sample instrument, once as a batch on a multi-sample one), the measurement, and each plate's retrieval and return (none for a discarded plate). Travel and waiting are not counted. A freed instrument, the Store included, serves the least; ties go to whichever joined first.",
    "The length is fixed at arrival (srtf's falls). Only jobs present at that instant compete. Routing: earliest start. It needs no label.",
  ], ["sched-srtf", "sched-ljf", "sched-hrrn"]),
  ruleTopic("srtf", "Admission: least total work · Instruments: least work remaining", [
    "Shortest remaining time first (Schrage 1968). REMAINING work is the planned instrument-minutes not yet served (retrieval, steps, measurement, return); it falls by a step's planned minutes as each completes. A freed instrument serves the least; ties go to the experiment it served last, then first-come. Storage admits on total work, since a waiting experiment has done none.",
    "Stated adaptation: a long job is overtaken when its NEXT step queues behind a shorter-remaining job, never mid-step. Routing: earliest start.",
  ], ["sched-preempt", "sched-sjf"]),
  ruleTopic("edf", "Admission: earliest deadline · Instruments: earliest deadline", [
    "Earliest deadline first (Liu and Layland 1973), in the non-preemptive form of Jeffay, Stanat and Martel 1991. A freed instrument, the Store included, serves the earliest ABSOLUTE deadline: a job due at 200 goes ahead of one due at 2000 however long the other has waited. Ties go to whichever joined first.",
    "Routing: earliest start. It needs a deadline on every experiment: a generated run draws them (within the deadline slack range, on by default); a file that lacks one is refused by name. Every run reports how many deadlines were met.",
  ], ["deadline-slack", "sched-dms", "sched-collapse"]),
  ruleTopic("llf", "Admission: least laxity · Instruments: least laxity", [
    "Least laxity first (Mok 1983; Dertouzos and Mok 1989). Laxity is the deadline minus now minus the work still ahead: the longest chain of unfinished steps, the trips between them, the retrieval and the return. A freed instrument serves the least. A finished step lowers the remaining work, so laxity order crosses over as work is done, which edf's deadline order never does.",
    "A job with no deadline has infinite laxity and yields to every job with one (said under Inputs supplied). Ties go to the experiment the instrument served last, then first-come. Laxity is re-evaluated at step boundaries, not continuously; now is common to every job and cancels, so deadline and remaining work alone set the order. Routing: earliest start.",
  ], ["sched-edf", "sched-preempt", "deadline-slack"]),
  { ...ruleTopic("rms", "Admission: shortest period · Instruments: shortest period", [
    "Rate monotonic (Liu and Layland 1973), a fixed priority by rate. A task is the jobs released every T minutes: each generated recurring series is one, with its own period (between the recurrence period and its maximum); a file names them with task and period. A freed instrument serves the SHORTEST period, ties first-come. A one-shot experiment with no period is background work, served only when no recurring job waits there.",
    "The command line, the server and the app refuse a generated week with no recurring experiment (\"no periodic tasks: rms has nothing to order\"), and a file that declares no period is refused by name; comparison and ranking views still run such a week, and its Inputs line says every experiment was background work, served first-come. Routing: earliest start.",
  ], ["periodic-experiments", "periodic-period", "sched-dms"]),
    visitor: {
      1: "The command line and this page refuse a generated week with no recurring experiment (\"no periodic tasks: rms has nothing to order\"), and a file that declares no period is refused by name; comparison and ranking views still run such a week, and its Inputs line says every experiment was background work, served first-come. Routing: earliest start.",
    } },
  ruleTopic("dms", "Admission: shortest relative deadline · Instruments: shortest relative deadline", [
    "Deadline monotonic (Leung and Whitehead 1982; Audsley et al. 1991), a fixed priority by RELATIVE deadline D, deadline minus release, shortest first. Being static, it lets a fresh job with a smaller D beat an old one whose absolute deadline is earlier, where edf would not.",
    "Stated adaptations: a one-shot experiment is a single-job task whose D is its deadline minus its arrival; a recurring task has ONE D, the tightest among its jobs (a generated stream draws it once and clamps it to its period). Routing: earliest start. It needs a deadline on every experiment.",
  ], ["deadline-slack", "sched-edf"]),
  ruleTopic("ljf", "Admission: greatest total work · Instruments: greatest total work", [
    "Longest job first, the mirror of sjf: GREATEST total work first, ties to whichever joined first. Routing is earliest start, which with longest-first makes it longest-processing-time list scheduling (Graham 1969), spreading work across equivalent instruments. Deliberately poor for mean time (SPT's worst case).",
  ], ["sched-sjf", "sched-lrtf"]),
  ruleTopic("lrtf", "Admission: greatest total work · Instruments: greatest work remaining", [
    "Longest remaining time first, the mirror of srtf: MOST work remaining first, ties to the experiment the instrument served last, then first-come. Routing: earliest start. Deliberately poor for mean time.",
  ], ["sched-srtf", "sched-ljf", "sched-preempt"]),
  ruleTopic("hrrn", "Admission: highest response ratio · Instruments: highest response ratio", [
    "Highest response ratio next (Brinch Hansen 1973; Stallings). A freed instrument serves the greatest (wait + work) / work, where wait is the time since SUBMISSION, not since reaching this instrument, and work is total work (as in sjf). Ties go to whichever joined first.",
    "The ratio is re-evaluated at every decision: short jobs are favoured, but a waiting long job's ratio grows until it overtakes, so nothing starves. Routing: earliest start.",
  ], ["sched-sjf", "sched-srtf"]),
  ruleTopic("wfq", "Admission: least finish tag · Instruments: least finish tag", [
    "Each instrument is a link, each experiment a flow weighted by its tickets, each step a packet of its planned minutes. A step joining a queue is stamped S = max(the flow's last finish tag, V) and F = S + minutes / tickets, where V, the link's virtual time, runs at 1 / (the tickets of the flows backlogged there) and holds while none is. A freed instrument serves the smallest F. Service stays within one step of the weighted share; a late flow is stamped at V, so it earns no credit for its absence; equal tickets and steps give first-come. V counts flows queued or in service in the real queue, not the exact fluid reference. Storage admits by the first step's tag. A file must declare tickets on every experiment or it is refused.",
  ], ["sched-cfs", "ticket"]),
  ruleTopic("coffman", "Admission: highest label of the first step · Instruments: highest label", [
    "Coffman-Graham (1972). The steps of every experiment in the system form one graph of tasks. Phase 1 labels them, sinks first: each next label goes to the task whose decreasing list of successor labels is lexicographically smallest, so a long chain ahead means a high label. Phase 2 is list scheduling: a freed instrument serves the HIGHEST label.",
    "Stated adaptation: the theory is for unit tasks on identical processors (optimal for two), so a label sees only the graph's shape, not minutes or instrument speed. Steps with identical remaining graphs share a label, and first-come breaks the tie. A label depends only on what follows a step, so another experiment arriving or leaving never reorders two steps. At default load an experiment is one processing step, so every step ties and the rule is first-come. Routing: earliest start.",
  ], ["steps", "sched-heft"]),
  ruleTopic("prw", "Admission: least work remaining · Instruments: least priced work remaining", [
    "Priced remaining work. A POOL is the instruments that may serve a step: its class, narrowed to its type when the lab states types; retrievals and returns are work of the storage pool. A pool's CLEARING TIME is the mean, over its working instruments, of the minutes each needs to finish what it holds: the rest of the step in service, plus the minutes queued there and on their way. Its PRICE is 0.05 plus its clearing time over the busiest pool's (every price 1 when no pool holds anything). An experiment's KEY is its remaining planned work in each pool (steps not yet ready, retrievals and returns included) times that pool's price.",
    "A freed instrument measures the prices and serves the least key; ties go to whichever joined first. A minute of work in an idle pool delays nobody, so it counts little, and an experiment that only has such work left goes first. With one pool, or every pool equally busy, the prices are equal and it serves as srtf. Storage admits by least work remaining, unpriced: the gate is asked without the lab's state. Routing: earliest start.",
  ], ["sched-srtf", "sched-preempt"]),
];
