// Docs for the Streams and Scheduler tabs plus the two run controls in the nav.
// The streams are the labels the rules rank on; all of them except deadlines are OFF at
// default config. None is an experiment's real work (the 2026-11-28 scheduler audit).
import type { ParamDoc } from "../types.js";

const OFF = "OFF when max is at or below min: nothing is assigned, and a rule that needs the label uses its own stand-in (one ticket, an infinite deadline, background work, priority 0) and the run lists it under Inputs supplied. Selecting a rule that ranks on this stream switches it on.";

export const STREAM_DOCS: ParamDoc[] = [
  {
    id: "priority",
    title: "Priority range",
    label: "PRIORITY",
    group: "Streams",
    fields: ["priority_min", "priority_max"],
    default: "0 to 0 (OFF)",
    range: "0 to 255",
    tip: "Priority range, higher more urgent. Off when max ≤ min. Read by priority, multilevel and mlfq.",
    body:
      "priority serves the highest first at every instrument and at storage admission. multilevel bands it into classes when an experiment declares none, and mlfq starts a job in its band's level (8-10 is the top for both). " + OFF,
    see: ["scheduler-type", "deadline-slack"],
  },
  {
    id: "deadline-slack",
    title: "Deadline slack",
    label: "DEADLINE SLACK",
    group: "Streams",
    fields: ["deadline_slack_min", "deadline_slack_max"],
    default: "60 to 480 min (live)",
    range: "0 to 1440 min",
    tip: "Minutes after arrival a deadline falls.",
    body:
      "The one stream on by default. edf, dms and llf rank on it, at storage and at every instrument, and every run reports how many deadlines it met. It is independent of experiment size.",
    see: ["scheduler-type", "ticket"],
  },
  {
    id: "ticket",
    title: "Tickets",
    label: "TICKET",
    group: "Streams",
    fields: ["ticket_min", "ticket_max"],
    default: "1 to 0 (OFF)",
    range: "1 and up",
    tip: "Share range, in tickets. Off when max ≤ min. Read by lottery, stride, cfs and wfq.",
    body:
      "Each instrument (and storage admission) serves experiments in proportion to their tickets. " + OFF,
    see: ["scheduler-type"],
  },
  {
    id: "periodic-experiments",
    label: "PERIODIC EXP",
    group: "Streams",
    fields: ["periodic_experiments"],
    default: "0 (none recur)",
    range: "0 and up",
    tip: "Experiments that recur on a fixed interval.",
    body:
      "Each is a task with its own period, which rms ranks on and which clamps dms's relative deadline. rms serves one-shot experiments as background work. At 0 rms has nothing to order, and a run under it is refused.",
    see: ["periodic-period", "scheduler-type"],
  },
  {
    id: "periodic-period",
    label: "PERIODIC PERIOD",
    group: "Streams",
    fields: ["periodic_period"],
    default: "240 min (every 4 h)",
    range: "1 and up",
    tip: "Recurrence interval (min).",
    body:
      "The shortest period a stream can have, and every stream's unless the longest period is set. Inert while the periodic count is 0.",
    see: ["periodic-experiments", "periodic-period-max"],
  },
  {
    id: "periodic-period-max",
    label: "PERIODIC PERIOD MAX",
    group: "Streams",
    fields: ["periodic_period_max"],
    default: "0 (off)",
    range: "0 and up",
    tip: "Longest recurrence interval (min). 0 = off.",
    body:
      "Above the recurrence period, each stream draws its own period uniformly between the two, so rms has different rates to order. Otherwise every stream uses the recurrence period. It moves no other draw.",
    see: ["periodic-period", "periodic-experiments"],
  },
];

export const SCHEDULER_DOCS: ParamDoc[] = [
  {
    id: "scheduler-type",
    label: "SCHEDULER",
    group: "Scheduler",
    fields: ["scheduler_type"],
    default: "fcfs",
    range: "35 rules",
    tip: "Routes each step to an instrument, and picks whom each instrument serves and who enters storage next.",
    body:
      "32 rules are the algorithms their names say; adaptive, benchaware and momentum are simlab's own heuristics, and each entry says exactly what it does. At default load the admission queue is rarely deeper than one, so rules mostly differ in instrument choice. A settings file naming an unknown rule is refused. The old names greedy and critical load as random and heft, with a note. A day can also be planned before it runs: by the rule (its own run of the day with no failures, recorded) or, where it is built in, by CP-SAT; the run then follows the plan and, at a failure, either shifts the rest right in the plan's order, plans the rest of the day again, or moves only the failed instrument's work, each step to where inserting it costs least (insertion repair). Right-shift and insertion repair can also be followed non-delay: no instrument stays idle while a plate waits in its queue, even when the step its plan serves next is not there yet. A settings file says it as planned:srtf, replanned:srtf, reinserted:srtf, planned-nd:srtf, reinserted-nd:srtf, planned:cpsat and so on, as the command line does. The results then show the plan's time to result and makespan beside what happened, and how many times the plan was revised.",
    see: ["priority", "deadline-slack", "storage-capacity"],
  },
  {
    id: "plan-objective",
    title: "What CP-SAT plans for",
    label: "PLAN OBJECTIVE",
    group: "Scheduler",
    fields: ["plan_objective"],
    default: "time_to_result",
    range: "time_to_result | makespan",
    tip: "What a day planned by CP-SAT minimises.",
    body:
      "time_to_result minimises the total of every experiment's time to result; makespan, when the day's last result is in. Only CP-SAT reads it, and only the desktop app and the command line have CP-SAT: OR-tools, which it runs on, has no build for the browser. A day planned by its rule has no objective of its own.",
    see: ["plan-budget", "scheduler-type"],
  },
  {
    id: "plan-budget",
    title: "CP-SAT's budget",
    label: "PLAN BUDGET",
    group: "Scheduler",
    fields: ["plan_budget"],
    default: "5",
    range: "above 0",
    tip: "How long CP-SAT searches each time it plans.",
    body:
      "In CP-SAT's deterministic time, which OR-tools calibrates to about a second of one worker: counted, not clocked, so one budget gives one plan on any machine. A day that is planned again at each failure spends it at every failure. The solver's own setup is not counted, and on a large day it can take far longer than the budget.",
    see: ["plan-objective", "scheduler-type"],
  },
];

export const RUN_DOCS: ParamDoc[] = [
  {
    id: "fidelity",
    title: "Where it runs",
    label: "FIDELITY",
    group: "Run",
    fields: [],
    default: "local",
    range: "local | cloud",
    tip: "local: in this process. cloud: on a container fleet.",
    body:
      "Local uses a simulated clock. Cloud runs the same facility on a real fleet and a real clock, its devices pooled several to a pod. A deployed fleet is used and left up; otherwise the run brings one up and takes it down, and only then reports how many devices answered and how long they took to become healthy. A cloud run always goes through the server. The metrics are the engine's either way.",
    see: ["bpa-num", "ipb-num"],
  },
  {
    id: "seed",
    label: "Seed",
    group: "Run",
    fields: [],
    default: "42",
    tip: "Seeds every random draw.",
    body:
      "The same seed and parameters reproduce a run exactly, so hold it fixed when comparing. Enabling one stream does not shift another's draws.",
    see: ["scheduler-type"],
  },
  {
    id: "speed",
    label: "Speed",
    group: "Run",
    fields: [],
    default: "10× (slider at 37)",
    range: "slider 0 to 100",
    tip: "Animation playback rate.",
    body:
      "Visual only: results do not change.",
  },
];
