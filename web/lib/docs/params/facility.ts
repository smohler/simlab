// Docs for the Timing and Layout tabs: what a hop costs, what an instrument
// takes, and how many of each the facility has. Split from the registry index
// only for the file-length limit; the entries are plain data.
import type { ParamDoc } from "../types.js";

export const TIMING_DOCS: ParamDoc[] = [
  {
    id: "b2b-time",
    label: "B2B",
    group: "Timing",
    fields: ["b2b_time"],
    default: "2.0 min",
    range: "0 and up",
    tip: "Transit time (min) between instruments on different benches.",
    body:
      "Transit is wait, not processing: raising it lowers execution efficiency and barely moves utilization. A reroute to another bench pays it too.",
    see: ["i2i-time", "dist-balance"],
  },
  {
    id: "i2i-time",
    label: "I2I",
    group: "Timing",
    fields: ["i2i_time"],
    default: "0.5 min",
    range: "0 and up",
    tip: "Transit time (min) between instruments on the same bench.",
    body:
      "Normally a fraction of the bench-to-bench time, which makes mixed layouts cheaper to walk than specialized ones.",
    see: ["b2b-time"],
  },
  {
    id: "storage-time",
    label: "Storage time",
    group: "Timing",
    fields: ["storage_time"],
    default: "constant 5 min",
    tip: "Minutes at storage: each plate's retrieval and return.",
    body:
      "A constant or a distribution, drawn when the experiment arrives, for each plate's retrieval from and return to storage. A settings file without it times storage by its Single/Short time, as before the two were set apart. A storage instrument's own processing time overrides it.",
    see: ["single-short-time", "storage-capacity", "ratio-storage"],
  },
  {
    id: "single-short-time",
    label: "Single / Short",
    group: "Timing",
    fields: ["single_short_time"],
    default: "constant 5 min",
    tip: "Processing time (min) on single-sample, short-duration instruments, such as plate readers.",
    body:
      "A constant or a distribution (uniform, normal, gamma, beta, ...) drawn when the experiment arrives, for each Single/Short step. A Single/Short instrument serves one plate at a time; the next waits. Storage has its own time. An instrument's own processing time overrides it.",
    see: ["storage-time", "single-long-time", "ratio-single-short"],
  },
  {
    id: "single-long-time",
    label: "Single / Long",
    group: "Timing",
    fields: ["single_long_time"],
    default: "constant 30 min",
    tip: "Processing time (min) on single-sample, long-duration instruments, such as incubators.",
    body:
      "The strongest queueing source: one plate holds the instrument for the whole step while others wait.",
    see: ["single-short-time", "storage-capacity"],
  },
  {
    id: "multi-short-time",
    label: "Multi / Short",
    group: "Timing",
    fields: ["multi_short_time"],
    default: "constant 15 min",
    tip: "Processing time (min) on multi-sample, short-duration instruments.",
    body:
      "Serves one experiment's plates as a batch, never two experiments' together.",
    see: ["multi-long-time", "ratio-multi-short"],
  },
  {
    id: "multi-long-time",
    label: "Multi / Long",
    group: "Timing",
    fields: ["multi_long_time"],
    default: "constant 45 min",
    tip: "Processing time (min) on multi-sample, long-duration instruments.",
    body:
      "The longest nominal draw. A batch is one experiment's plates, so other experiments wait for it.",
    see: ["multi-short-time"],
  },
];

export const LAYOUT_DOCS: ParamDoc[] = [
  {
    id: "bpa-num",
    label: "BENCHES",
    group: "Layout",
    fields: ["bpa_num"],
    default: "10",
    range: "2 and up on the page",
    tip: "Benches in the facility (axis-defining).",
    body:
      "Sweeps vary it against the instrument axis, not along it. More benches at fixed demand raises execution efficiency and lowers utilization.",
    see: ["ipb-num", "dist-balance"],
  },
  {
    id: "ipb-num",
    label: "INST/BENCH",
    group: "Layout",
    fields: ["ipb_num"],
    default: "10",
    range: "at least one per class the mix asks for (5)",
    tip: "Instruments per bench (axis-defining). Total = benches × this.",
    body:
      "Cheaper to walk than adding benches (a hop on one bench costs the shorter transit), but it concentrates the loss when failures cascade on one bench.",
    see: ["bpa-num", "i2i-time"],
  },
  {
    id: "dist-balance",
    label: "DIST BAL",
    group: "Layout",
    fields: ["dist_balance"],
    default: "0.0",
    range: "0.0 to 1.0",
    tip: "0.0: every bench mixes all types. 1.0: each bench has one type.",
    body:
      "A mixed facility can finish an experiment and reroute without leaving the bench; a specialized one pays the bench-to-bench transit for every change of class.",
    see: ["bpa-num", "b2b-time", "scheduler-type"],
  },
  {
    id: "storage-capacity",
    label: "STG CAP",
    group: "Layout",
    fields: ["storage_capacity"],
    default: "50 plates",
    range: "1 and up",
    tip: "Plates each storage instrument holds.",
    body:
      "An experiment enters when slots for all its plates are free. The rule picks who is next, and a pick that does not fit holds the line. Tight capacity queues work at the door.",
    see: ["scheduler-type", "total-experiments"],
  },
  {
    id: "ratio-storage",
    title: "Storage share",
    label: "Storage",
    group: "Layout",
    fields: ["node_type_ratios[0]"],
    default: "0.20",
    range: "0.0 to 1.0, normalized",
    tip: "Share of storage instruments in the random layout.",
    body:
      "The six shares re-normalize to sum 1 on every change.",
    see: ["storage-time", "ratio-trash"],
  },
  {
    id: "ratio-single-long",
    title: "Single/Long share",
    label: "S/Long",
    group: "Layout",
    fields: ["node_type_ratios[1]"],
    default: "0.20",
    range: "0.0 to 1.0, normalized",
    tip: "Share of single-sample, long-duration instruments.",
    body:
      "The slowest, least shareable class: the fastest way to build a queue at fixed demand.",
    see: ["single-long-time"],
  },
  {
    id: "ratio-multi-short",
    title: "Multi/Short share",
    label: "M/Short",
    group: "Layout",
    fields: ["node_type_ratios[2]"],
    default: "0.20",
    range: "0.0 to 1.0, normalized",
    tip: "Share of multi-sample, short-duration instruments.",
    body:
      "Each serves one experiment's plates at a time, as a batch.",
    see: ["multi-short-time"],
  },
  {
    id: "ratio-multi-long",
    title: "Multi/Long share",
    label: "M/Long",
    group: "Layout",
    fields: ["node_type_ratios[3]"],
    default: "0.20",
    range: "0.0 to 1.0, normalized",
    tip: "Share of multi-sample, long-duration instruments.",
    body:
      "The long hold makes each wait for it long.",
    see: ["multi-long-time"],
  },
  {
    id: "ratio-trash",
    title: "Trash share",
    label: "Trash",
    group: "Layout",
    fields: ["node_type_ratios[4]"],
    default: "0.20",
    range: "0.0 to 1.0, normalized",
    tip: "Share of trash instruments, which do no processing.",
    body:
      "Takes the plates drawn as discarded. Every lab needs one.",
    see: ["trash-probability"],
  },
  {
    id: "ratio-single-short",
    title: "Single/Short share",
    label: "S/Short",
    group: "Layout",
    fields: ["node_type_ratios[5]"],
    default: "0.00",
    range: "0.0 to 1.0, normalized",
    tip: "Share of single-sample, short-duration instruments, such as plate readers.",
    body:
      "None by default. A step mix that weights Single/Short needs a share here, or the run is refused.",
    see: ["single-short-time", "class-mix"],
  },
];
