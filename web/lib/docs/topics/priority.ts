// priority/ — the 9 rules named after priority, fair-share and load-adaptive policies. priority,
// multilevel, mlfq, lottery, stride and cfs are the algorithms their names say (rebuild slices 8
// and 9); lookahead is Lookahead-HEFT's placement, and adaptive and momentum are
// simlab's own heuristics with no published algorithm behind them, stated as such.
import type { TopicDoc } from "../types.js";
import { ruleTopic } from "./ruletopic.js";

export const PRIORITY_SCHED_TOPICS: readonly TopicDoc[] = [
  ruleTopic("priority", "Admission and service: highest priority, ties first-come · Routing: earliest start", [
    "A freed instrument (the Store and measurement included) serves the waiting plate whose experiment has the highest priority; higher is more urgent. There is no aging, so steady urgent work can starve the rest. A file must declare a priority on every experiment or it is refused; a generated run draws them (listed under Inputs supplied).",
  ], ["priority", "sched-fcfs", "sched-model"]),
  ruleTopic("multilevel", "Admission and service: lowest class first · Routing: earliest start", [
    "Each experiment belongs permanently to one class, 0 (top) to 2. An instrument serves a class only when none above it waits there. Class 0 is round robin with a one-step quantum (a plate that just had a turn rejoins behind those waiting); 1 and 2 are first-come. The class is the file's class field; an experiment without one uses its priority band, 8-10 for class 0, 4-7 for 1, 0-3 for 2, and the run says how many did under Inputs supplied. A file with neither is refused; a generated run draws priorities and bands them.",
  ], ["sched-priority", "sched-mlfq"]),
  ruleTopic("mlfq", "Admission and service: lowest level first, then turns · Routing: earliest start", [
    "Three levels. A job (an experiment) at a higher level goes first, and jobs at one level take turns, one step each. Every instrument charges the job each step's real minutes when the step ends; a job that has used its allotment (30 minutes at the top, 60 middle, 120 bottom) drops one level. Every 720 minutes every job is boosted to the top. A running step finishes before its job is demoted. New jobs enter the top level; stated adaptation: a declared priority enters its band's level (8-10 top, 4-7 middle, 0-3 bottom), and the run says how many had none.",
  ], ["sched-priority", "sched-preempt"]),
  ruleTopic("lottery", "Admission: ticket-weighted draw · Instruments: ticket-weighted draw", [
    "A freed instrument draws one winner among the experiments waiting there, weighted by tickets, and serves its earliest-queued step; several waiting plates hold the tickets once. Over many draws minutes follow tickets and none starves: in the textbook scenario (8 experiments with 200 tickets, 8 with 100) the ratio over 8 seeds is about 1.9 to 1. A storage winner that does not fit holds the gate (head-of-line; not redrawn). Draws use the rule's own random stream: the seed changes them, never the work. A quantum is one step; no compensation tickets. At default load it differs little from fcfs. A file must declare tickets on every experiment or it is refused.",
  ], ["ticket", "sched-stride"]),
  ruleTopic("stride", "Admission: least pass · Instruments: least pass", [
    "Each instrument keeps a pass per experiment, with stride 10000 / tickets. A newcomer starts at the instrument's global pass plus its stride; a freed instrument serves the least pass. When a step ends its pass advances by one stride and the global pass by 10000 / (the backlogged tickets). A quantum is one step, charged once per served step (a Multi group once), so service follows tickets within a step or two, deterministically: 200:100 gives two steps to one. Equal tickets rotate round-robin. A file must declare tickets on every experiment or it is refused.",
  ], ["ticket", "sched-cfs"]),
  ruleTopic("cfs", "Admission: least vruntime · Instruments: least vruntime", [
    "Each instrument keeps a virtual runtime per experiment. When a step ends, vruntime advances by its real minutes × 1024 / tickets (a Multi group once), and a freed instrument serves the least vruntime, so minutes follow tickets: 200:100 gives two minutes to one, within one step. A newcomer is placed at the later of its own vruntime and the least vruntime at that instrument (no Linux sleeper credit), a first-time visitor one slice later (start debit), so it cannot monopolise or jump the queue. A file must declare tickets on every experiment or it is refused.",
  ], ["ticket", "sched-wfq", "sched-preempt"]),
  ruleTopic("adaptive", "Admission: first submitted · Instruments: start time + recent usage", [
    "A simlab heuristic with no published algorithm. A step goes to the instrument of least start + 1 x usage: when it could start there (the later of its arrival and the end of everything ahead) plus recent busy minutes. Busy minutes count in full when just worked and halve every 60 minutes. Among similar starts the instrument that worked less lately wins; usage is at most about 87 minutes, so it never outweighs a long queue. The weight 1 and half-life 60 are fixed. Instruments serve first-come.",
  ], ["sched-benchaware", "sched-momentum"]),
  ruleTopic("lookahead", "Admission: first submitted · Instruments: least finish of the next step", [
    "One-step lookahead in the form of Lookahead-HEFT (Bittencourt, Sakellariou and Madeira, 2010). Each candidate is scored by placing the experiment's NEXT step on top: this step's finish, the trip to each instrument of the next class, its queue, its own minutes. The least such finish wins; with no next step, the earliest finish.",
    "The next step is the first later one that depends on this; the last processing step looks ahead to measurement. Unlike the literature, which places a whole graph ahead of time, this is live, reading the next wait as it stands now. Instruments serve first-come.",
  ], ["sched-heft", "dist-balance"]),
  ruleTopic("momentum", "Admission: first submitted · Instruments: earliest finish + rise of its bench's load", [
    "A simlab heuristic with no published algorithm (after adaptive load sharing: Eager, Lazowska and Zahorjan 1986). A step goes to the instrument of least earliest finish + 1 x rise, where rise is how many minutes MORE work per instrument are outstanding on the candidate's bench (its instruments that can serve the step) than 60 minutes ago. Only a rising load pays: a bench that is clearing, idle or steady for a whole hour adds nothing. Work counts from joining an instrument until its service ends. The weight 1 and 60-minute window are fixed. Instruments serve first-come.",
    "Stated adaptation: travelling work joins the bench's load on arrival, not when routed.",
  ], ["sched-fcfs", "sched-benchaware"]),
];
