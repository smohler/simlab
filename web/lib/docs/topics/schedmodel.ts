// What every scheduling rule shares: the decisions a rule makes, the labels it ranks on, the
// families, why nothing is preempted, the storage gate, and what a run can and cannot show.
// Read before any rule's entry. Every one of the 29 rules is the algorithm its name says, bar
// three that are simlab's own stated heuristics (adaptive, benchaware and momentum).
import type { TopicDoc } from "../types.js";

export const SCHED_MODEL_TOPICS: readonly TopicDoc[] = [
  {
    id: "sched-model",
    title: "What a scheduling rule decides",
    chapter: "schedulers",
    summary: "Where each step goes, whom each instrument serves next, and who enters storage next.",
    body: [
      "Every instrument has its own queue. When a step becomes ready, the rule ROUTES it to an instrument of the right class, and the plate joins that queue after its trip. When an instrument frees, the rule's DISCIPLINE picks whom it serves. When storage has room, the rule picks who is ADMITTED. Nothing is booked ahead of the clock. Measurement is routed like any step, and a failure sends the failed step and everything waiting there back through routing.",
      "When a plate's next step is on the instrument it is already on and others wait there, it passes back through its own storage (it parks) so the instrument serves them; a step with a maximum wait is held in place instead.",
      "The placement rules (Balanced, Shortest queue, MCT, Lookahead, and the heuristics Adaptive, Bench-aware and Momentum) decide only the routing: every instrument then serves first come, first served, and storage admits in order of submission.",
    ],
    see: ["sched-metadata", "sched-preempt", "guide-rules-sheet"],
  },
  {
    id: "sched-metadata",
    title: "Labels a rule ranks on",
    chapter: "schedulers",
    summary: "Deadlines, priorities, tickets and periods are labels you supply; the length rules read the experiment's own plan.",
    body: [
      "Nothing in the lab produces a deadline, priority or ticket. SJF, LJF, SRTF, LRTF and HRRN read the plan's total or remaining instrument-minutes, Coffman-Graham the shape of its step graph, and HEFT that graph weighted by planned minutes; EDF, DMS, RMS and LLF read deadlines and periods.",
      "Every label except the deadline is off by default. Choosing a rule switches on the label it ranks on, and the run lists it under Inputs supplied. An experiment file that lacks its rule's label is refused, naming the experiments without it. A label no generated week can supply (RMS with no recurring experiments) is refused by name where a single run starts, never estimated.",
    ],
    see: ["deadline-slack", "ticket", "guide-work-attributes"],
  },
  {
    id: "sched-classes",
    title: "The four rule groups",
    chapter: "schedulers",
    summary: "Basic 6, Priority 9, Timing 11, Advanced 3, grouped by the kind of algorithm each is.",
    body: [
      "Basic holds the queue-position and availability rules; Priority the priority, fair-share and load-adaptive ones; Timing the length and deadline rules; Advanced the placement rules. FCFS is the default. A settings file naming greedy loads Random (its former name), and one naming critical loads HEFT (into which it was merged), each with a note.",
    ],
    see: ["sched-random", "sched-model", "scheduler-type"],
  },
  {
    id: "sched-preempt",
    title: "Preemption and time slices",
    chapter: "schedulers",
    summary: "A running step is never interrupted, under any rule; a time slice is one step.",
    body: [
      "A plate cannot leave an instrument mid-step, so preemption happens only between steps: a 300-minute incubation is one slice, and fairness holds only to within one step. A rule decides at every free instrument; that is where EDF, DMS, RMS, LLF, SRTF and LRTF re-decide, Round robin takes turns, and MLFQ demotes.",
      "The placement rules have no discipline to preempt with: they decide only where a step goes.",
    ],
    see: ["sched-srtf", "sched-lrtf", "sched-llf", "sched-model"],
  },
  {
    id: "sched-capacity",
    title: "Storage admission",
    chapter: "schedulers",
    summary: "Storage admits an experiment when a slot is free for each plate, and never holds more than it has.",
    body: [
      "Each storage instrument has as many slots as the storage capacity. A plate holds one from its experiment's admission until it returns or is discarded. At every moment the rule picks from the experiments that have arrived, and the pick is final: if its plates do not fit, storage waits until they do and nothing behind it goes ahead. An experiment larger than the whole lab enters when nothing else is in it.",
    ],
    see: ["storage-capacity", "sched-model"],
  },
  {
    id: "sched-collapse",
    title: "When rules give similar results",
    chapter: "schedulers",
    summary: "At light load many rules behave alike, because little waits.",
    body: [
      "At the default load storage rarely has more than one experiment waiting, so rules that only order a queue differ mostly in where they send steps: Round robin gives exactly FCFS's figures when each experiment has one plate, MCT's average equals FCFS's, and LCFS's is within a tenth of a minute of it. Raise the load or the plates per experiment to see them separate.",
      "Every run reports the deadlines met and missed and counts time-sensitive steps that started late. RMS and DMS need recurring experiments. Coffman-Graham, LJF's placement and HEFT assume identical instruments, which holds on the random layout but not on a lab whose instruments have their own times. Read Random and Lottery across several seeds: their draws come from their own random stream, which never changes the work.",
    ],
    see: ["sched-metadata", "dist-balance", "failures"],
  },
];
