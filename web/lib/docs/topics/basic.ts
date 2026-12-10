// basic/ — the 6 rules named after availability and queue-position policies. Each entry says
// what the rule does (the 2026-11-28 scheduler audit). All six are the policies they are named
// after, on the event core (random, fcfs, lcfs and roundrobin since slices 5b and 6; balanced and
// shortestqueue). Ids are `sched-<name>`, the exact name from registry.rs; the tests parse that
// table and require one entry per name.
import type { TopicDoc } from "../types.js";
import { ruleTopic } from "./ruletopic.js";

export const BASIC_SCHED_TOPICS: readonly TopicDoc[] = [
  ruleTopic("random", "Admission: first submitted · Instruments: uniform random working one of the class", [
    "Each step goes to an instrument drawn uniformly at random from the right class, whatever its load or speed. The draw comes from the rule's own stream (seeded from the run's seed), so the work never changes: on a lab with nothing to choose it runs the same visits, classes and minutes as fcfs at every seed. Read it across seeds.",
    "Instruments serve first-come, so it decides only where a step goes, never who goes first. A file or command naming greedy, its old name, still loads random, with a note.",
  ], ["sched-model", "sched-fcfs"]),
  ruleTopic("fcfs", "Admission: first submitted · Instruments: earliest start (trip + work waiting)", [
    "The default: first-come first-served (Kleinrock 1975) at every instrument's own queue, in order of arrival there, ties to whichever joined first. An experiment that does not fit storage holds the gate (no backfill).",
    "Routing is the neutral default, earliest start: where the step could start soonest, counting the trip and the work queued or on its way there, ties to the first in the lab file. On identical instruments with equal trips balanced and mct pick the same; they separate on unequal instruments or trips.",
  ], ["sched-model", "sched-balanced", "sched-lcfs"]),
  ruleTopic("lcfs", "Admission: newest submitted · Instruments: newest step first", [
    "Last-come first-served (Kleinrock 1975; Harchol-Balter 2013, ch. 30), a non-preemptive stack: a freed instrument, the Store included, serves the step that joined ITS queue most recently, and storage admits the newest submission. Ties go to the newest (the later join, the higher experiment id), the one rule to break the first-come tie-break. At default load the queue is about one deep, so its average time is within 0.1 minute of fcfs's although its schedule differs.",
    "Routing: earliest start. Under a steady backlog the oldest plates wait longest, and if queues never empty they can starve.",
  ], ["sched-fcfs", "sched-model"]),
  ruleTopic("balanced", "Admission: first submitted · Instruments: least work left, trip ignored", [
    "Least work left (Harchol-Balter 2013, ch. 24; Winston 1977). A step goes to the instrument holding the least work once it is there: the minutes left in service (or repair), plus those queued or on their way, plus the step's own minutes on THAT instrument. The trip is ignored, so a far idle instrument beats a near busy one, and of two idle ones the faster wins. Ties go to the lowest id. Instruments serve first-come.",
    "On identical instruments with equal trips it equals fcfs and mct; otherwise balanced ignores the trip, fcfs the instrument's own minutes, and mct counts both.",
  ], ["sched-fcfs", "sched-shortestqueue", "sched-mct"]),
  ruleTopic("roundrobin", "Admission: first submitted · Instruments: head of the circular queue", [
    "Round-robin time slicing (Silberschatz, Galvin and Gagne, sec. 5.3.3; Tanenbaum, sec. 2.4.3), quantum one step. Each queue is circular and first-come: a job that finishes a step rejoins at the tail. An experiment's place is the later of when it joined and when the instrument last finished a step of it, so one with several plates waiting takes one step per turn, and no job waits more than one turn of every other waiting job.",
    "Between two steps on one instrument the plate parks in storage when others wait. Routing: earliest start. With one plate per experiment (the default workload) it equals fcfs exactly, whatever the number of steps; they differ only when one experiment has several plates waiting at an instrument.",
  ], ["sched-preempt", "sched-random"]),
  ruleTopic("shortestqueue", "Admission: first submitted · Instruments: fewest plates present", [
    "Join the shortest queue (Winston 1977; Harchol-Balter 2013, ch. 24). A step goes to the instrument with the fewest plates queued, in service or travelling there; a group on a multi-sample instrument counts each plate. Speed and trip are deliberately ignored. Ties go to the least work left (as balanced reads it), then the lowest id. Twelve equal incubations on three identical incubators go four to each. Instruments serve first-come.",
  ], ["sched-balanced", "sched-fcfs"]),
];
