// Concepts: what the simulator moves, what holds it up, and what it measures. The first
// reference chapter, after the guide to the app; no entry names a source file.
import type { TopicDoc } from "../types.js";

export const OVERVIEW_TOPICS: readonly TopicDoc[] = [
  {
    id: "model",
    title: "What simlab simulates",
    chapter: "overview",
    summary: "A week of lab experiments, each routed from storage through processing and measurement.",
    body: [
      "Experiments arrive at random over a window, one week (10,080 simulated minutes) by default. Each is admitted to storage when there is room, its plates are carried to the instruments its steps need, measured, and returned to storage or discarded. Every time in simlab is a simulated minute; a whole week takes well under a second to compute.",
      "The question simlab was built to answer is whether spreading instrument kinds evenly across benches makes a lab more resilient when instruments fail. It serves equally to size a lab for its work, or to see how much work a lab can take.",
    ],
    see: ["dots", "bpa-num", "dist-balance", "sim-duration"],
  },
  {
    id: "instrument-classes",
    title: "Instrument classes",
    chapter: "overview",
    summary: "Capacity times duration: Single/Short, Single/Long, Multi/Short, Multi/Long; and Storage and Trash.",
    body: [
      "Every instrument has a class made of two parts: its capacity, single (one plate at a time) or multi (one experiment's plates together, never two experiments' at once), and its duration, short or long. Storage, where experiments start and end, and Trash, which takes discarded plates, do no processing and take no duration. Instruments of one class can stand in for each other when one fails.",
      "The four processing classes, with examples: Single/Short, a single-plate reader; Single/Long, an incubator, a washer, a thermal cycler or an imager; Multi/Short, a short centrifuge spin or an acoustic dispenser; Multi/Long, a liquid handler or a stacker reader. The class says how an instrument takes plates, not what it does. An instrument can also have a type, such as Washer or Incubator, a pool within its class that a step can require; its name, such as Cytomat 3, is only a label. The class does not fix the time: each class, and each instrument, has its own processing time.",
      "Every lab needs a Storage instrument (capacity \"storage\"), where experiments are stored, and a Trash. Measuring is a role, not a class: a lab names the instrument types that measure a generated experiment, of any class (measure in the lab file's [lab] table, or Measured at on the Lab sheet). A lab that names none measures at any Single/Long instrument, an incubator included, and needs one unless none of its experiments is measured. An experiment file names its own measurement.",
    ],
    see: ["guide-inspector", "guide-lab-exact", "single-short-time", "guide-work-types"],
  },
  {
    id: "dots",
    title: "Experiments, plates and visits",
    chapter: "overview",
    summary: "An experiment is a set of plates; a visit is one plate on one instrument.",
    body: [
      "Each experiment has one or more plates and a set of processing steps, each step working on some of its plates. Its plates are retrieved from storage, travel to each step's instrument, wait for the plates they work with, are measured, and return. On screen, a moving plate is drawn as a dot.",
      "More plates mean more visits in parallel and more contention; more steps lengthen each plate's chain. The number of visits per experiment, its complexity, does more than anything else to set execution efficiency: 4 to 8 visits is simple, 10 to 20 moderate, 40 to 80 complex.",
    ],
    see: ["samples", "steps", "metrics"],
  },
  {
    id: "failures",
    title: "Instrument failures and rerouting",
    chapter: "overview",
    summary: "A processing step can fail, taking its instrument down and sending its work elsewhere.",
    body: [
      "Each processing step fails with the probability set by the failure rate; storage, measurement and disposal never fail. The instrument is then down for the downtime, and the failed step and everything queued there are routed again to another working instrument of the same class, on any bench. When every instrument of the class is down, the work waits for the first repair. A visit that fails eight times is given up and counted.",
      "The share of experiments rerouted shows how resilient the layout is: a lab whose instrument kinds sit on few benches has fewer alternatives nearby. At very high failure rates with long downtime, every rule performs about the same.",
    ],
    see: ["fail-rate", "downtime", "dist-balance", "guide-compare-failures"],
  },
  {
    id: "arrival-curve",
    title: "How arrivals are spread over the week",
    chapter: "overview",
    summary: "The arrival settings change when experiments arrive, never how many.",
    body: [
      "Exactly the set number of experiments arrive, whatever the burstiness, cyclicality and peak hour. Burstiness clumps arrivals together or spaces them evenly; cyclicality concentrates them around the peak hour of each day. Raising either adds no work, so any change in the results comes from the timing alone.",
      "Lab hours are separate: they decide when instruments can start work, not when experiments arrive.",
    ],
    see: ["burstiness", "cyclicality", "peak-hour", "total-experiments", "lab-hours"],
  },
  {
    id: "metrics",
    title: "How results are measured",
    chapter: "overview",
    summary: "Execution efficiency, utilization and complexity, and why the first two trade off.",
    body: [
      "Execution efficiency is the time an experiment's plates spent being processed over the time from its first start to its finish. Transit, waiting for an instrument, waiting for sibling plates and passing back through storage all count against it; waiting before the experiment started does not, and is reported separately. Utilization is the time instruments were busy over the instrument count times the active span of the week; the usual working range is 40 to 70%. An instrument serving several plates at once counts as busy once.",
      "The two cannot both be maximized: at fixed demand, more instruments raise efficiency and lower utilization. Scheduling rules mostly move efficiency, by reducing contention; utilization follows demand. Balance, their geometric mean, is high only when both are.",
    ],
    see: ["dots", "guide-this-week", "b2b-time", "ipb-num"],
  },
];
