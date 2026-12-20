// Docs for the Reliability, Demand and Workload tabs: how often the facility
// breaks, when work arrives, and how big each piece of work is.
import type { ParamDoc } from "../types.js";

export const RELIABILITY_DOCS: ParamDoc[] = [
  {
    id: "fail-rate",
    label: "FAIL RATE",
    group: "Reliability",
    fields: ["fail_rate"],
    default: "0.02",
    range: "0.0 to 1.0",
    tip: "Chance a processing step fails as it starts. Storage, measurement and trash never fail.",
    body:
      "Drawn once per plate, or per batch on a multi-sample instrument. The instrument goes down for the downtime, and the rule routes its work to another of the class, on any bench. At 0.5 with long downtime every scheduler collapses and ranking policy stops mattering.",
    see: ["downtime", "dist-balance"],
  },
  {
    id: "downtime",
    label: "DOWNTIME",
    group: "Reliability",
    fields: ["downtime"],
    default: "60 min",
    range: "0 and up",
    tip: "How long a failed instrument stays unavailable (min).",
    body:
      "Failure rate sets how often capacity is lost, this how much. The remaining instruments of the class absorb the work.",
    see: ["fail-rate"],
  },
  {
    id: "trash-probability",
    label: "TRASH PROB",
    group: "Reliability",
    fields: ["trash_probability"],
    default: "0.20",
    range: "0.0 to 1.0",
    tip: "Chance, drawn per plate at arrival, that it is discarded after its last step.",
    body:
      "A discarded plate is never measured or returned, and frees its storage slot.",
    see: ["ratio-trash", "storage-capacity"],
  },
];

export const DEMAND_DOCS: ParamDoc[] = [
  {
    id: "class-mix",
    label: "STEP MIX",
    group: "Demand",
    fields: ["class_mix"],
    default: "1, 1, 1, 0",
    range: "0 and up, not all 0",
    tip: "Weights for each processing step's class: Single/Long, Multi/Short, Multi/Long, Single/Short.",
    body:
      "Only the ratios matter: 2, 1, 1 is the same as 1, 0.5, 0.5. Three weights leave Single/Short at 0 (storage is not a step class). Changing the lab never changes the mix. A class weighted above 0 must exist in the lab or the run is refused; weight 0 leaves it out.",
    see: ["total-experiments"],
  },
  {
    id: "total-experiments",
    label: "TOTAL EXP",
    group: "Demand",
    fields: ["total_experiments"],
    default: "900",
    range: "1 to 20000",
    tip: "Experiments arriving over the window.",
    body:
      "The only control over volume: the curve settings change when arrivals land, never how many. Mean arrival rate is this divided by the window length.",
    see: ["sim-duration", "burstiness", "cyclicality"],
  },
  {
    id: "sim-duration",
    label: "SIM DURATION",
    group: "Demand",
    fields: ["sim_duration"],
    default: "10080 min (one week)",
    range: "1 and up",
    tip: "Length of the simulated window (min).",
    body:
      "At a fixed experiment count, a longer window thins demand. A week runs in a fraction of a second.",
    see: ["total-experiments", "peak-hour"],
  },
  {
    id: "burstiness",
    label: "BURSTINESS",
    group: "Demand",
    fields: ["burstiness"],
    default: "0.5 (Poisson)",
    range: "0.0 to 1.0",
    tip: "0.0 steady, 0.5 Poisson, 1.0 tight bursts.",
    body:
      "Shapes the gamma-distributed gaps between arrivals. It changes when work lands, never how much.",
    see: ["cyclicality", "total-experiments"],
  },
  {
    id: "cyclicality",
    label: "CYCLICALITY",
    group: "Demand",
    fields: ["cyclicality"],
    default: "1.0 (full daily swing)",
    range: "0.0 to 1.0",
    tip: "When experiments arrive: 0.0 round the clock, 1.0 daytime. Lab hours decide when work starts.",
    body:
      "It moves arrivals between peak and quiet night without adding any.",
    see: ["peak-hour", "burstiness"],
  },
  {
    id: "peak-hour",
    label: "PEAK HOUR",
    group: "Demand",
    fields: ["peak_hour"],
    default: "8.0 (08:00)",
    range: "0.0 to 24.0",
    tip: "Hour of day [0,24) where the daily cycle peaks.",
    body:
      "Inert when cyclicality is 0.0.",
    see: ["cyclicality"],
  },
  {
    id: "lab-hours",
    title: "Lab hours",
    label: "LAB HOURS",
    group: "Demand",
    fields: ["open_hour", "close_hour"],
    default: "8 to 18 (a working day)",
    range: "0 to 24",
    tip: "When instruments can be loaded. Equal hours: round the clock.",
    body:
      "Outside them no new experiment starts; one already under way runs on through its later steps on the automation, except on an instrument with hours of its own. Closing before opening runs past midnight. Every day is alike.",
    see: ["cyclicality", "peak-hour"],
  },
  {
    id: "warmup",
    title: "Warm-up",
    label: "WARM-UP",
    group: "Demand",
    fields: ["warmup"],
    default: "0 (every experiment counts)",
    range: "0 or more minutes",
    tip: "Minutes at the start whose experiments run but are not counted.",
    body:
      "A lab that starts empty reaches its usual load only after a while. Experiments submitted in the warm-up run as any other and stay in the timetable, so the lab is as loaded as it would be, but no figure counts them, nor their steps or expiries.",
    see: ["lab-hours"],
  },
  {
    id: "day-batch",
    label: "DAY BATCH",
    group: "Demand",
    fields: ["day_batch"],
    default: "empty (arrivals spread over the week)",
    range: "a minute of the run",
    tip: "Every experiment submitted at this minute, none after: a day's work run together.",
    body:
      "The same experiments the spread week would hold, all arriving at once, as in a lab that collects a day's work, schedules it together and adds nothing once the day starts. The run reports its makespan, the minutes from the batch to its last result, beside the mean time to result. New experiments start only in the lab hours, so a batch at 0 waits until the lab opens (480 under 8 to 18). Refused with recurring experiments, which keep arriving after it. An experiment file keeps its own submit times.",
    see: ["lab-hours", "cyclicality"],
  },
];

export const WORKLOAD_DOCS: ParamDoc[] = [
  {
    id: "samples",
    title: "Plates per experiment",
    label: "SAMPLES",
    group: "Workload",
    fields: ["samples_min", "samples_max"],
    default: "1 to 2 plates (page); 1 to 1 on the command line",
    range: "1 to 100",
    tip: "Plates/reagents per experiment, drawn from this range.",
    body:
      "Each plate leaves storage, travels to the instruments its steps need and returns. More plates mean more visits, the primary driver of execution efficiency.",
    see: ["steps", "samples-distribution", "storage-capacity"],
  },
  {
    id: "steps",
    title: "Processing rounds",
    label: "STEPS",
    group: "Workload",
    fields: ["steps_min", "steps_max"],
    default: "2 to 3 steps (page); 1 to 1 on the command line",
    range: "1 to 20",
    tip: "Processing steps per experiment, drawn from this range.",
    body:
      "Every step adds an instrument visit and a hop. Steps and samples together set the visit count.",
    see: ["samples", "steps-distribution"],
  },
  {
    id: "samples-distribution",
    label: "SAMPLES DIST",
    group: "Workload",
    fields: ["samples_distribution"],
    default: "none (uniform across the range)",
    tip: "Optional shape for the samples draw.",
    body:
      "With none, counts are drawn uniformly across the range. A distribution does the drawing and the range only clamps it. None is not a constant, which clamped would pin every experiment at the floor.",
    see: ["samples", "steps-distribution"],
  },
  {
    id: "steps-distribution",
    label: "STEPS DIST",
    group: "Workload",
    fields: ["steps_distribution"],
    default: "none (uniform across the range)",
    tip: "Optional shape for the steps draw.",
    body:
      "None is uniform over the range; a distribution shapes the draw and the range clamps it.",
    see: ["steps", "samples-distribution"],
  },
];
