// Docs for what All settings shows that is not a Parameters field and the ribbon never had: the
// two files a run can be handed, the cloud run's two clock flags (src/cli/args.rs), and the
// three dependency-graph constants compiled into crates/workload/src/paths/plan/draw.rs. None writes a param
// field, so `fields` is empty and `docForKey` finds each by its id, the key in kebab case.
import type { ParamDoc } from "../types.js";

export const FILE_DOCS: ParamDoc[] = [
  {
    id: "lab",
    label: "Lab file",
    group: "Layout",
    fields: [],
    default: "none (the random layout)",
    tip: "A TOML file naming every bench and instrument. Replaces the random layout.",
    body:
      "Each instrument has its class (capacity × duration) and usually its own processing time. The random layout's benches, instruments per bench, spread and instrument mix are locked while it is in force. Format: Help › Lab file. Command line: --lab my-lab.toml.",
    see: ["bpa-num", "ipb-num"],
  },
  {
    id: "experiments",
    label: "Experiment file",
    group: "Demand",
    fields: [],
    default: "none (the generated week)",
    tip: "A JSON file of the exact experiments to run: arrivals, plates and processing steps.",
    body:
      "Replaces the experiment count, arrival curve and plate and round draws. Every attribute stream is skipped, so none overwrites a declared deadline. Format: Help › Experiment file. Command line: --experiments my-week.json.",
  },
];

export const CLOUD_DOCS: ParamDoc[] = [
  {
    id: "time-factor",
    label: "Time factor",
    group: "Run",
    fields: [],
    default: "1 ms per simulated minute",
    tip: "Real milliseconds per simulated minute. Cloud runs only.",
    body:
      "At 1, a 30-minute visit holds its device for 30 ms. A local run ignores it.",
    see: ["fidelity", "time-budget"],
  },
  {
    id: "time-budget",
    label: "Time budget",
    group: "Run",
    fields: [],
    default: "0 (unbounded)",
    tip: "Wall-clock seconds before a cloud run stops admitting arrivals.",
    body:
      "The run then finishes what is already moving and says how many experiments got in. A local run ignores it.",
    see: ["fidelity", "time-factor"],
  },
];

export const GRAPH_DOCS: ParamDoc[] = [
  {
    id: "concurrent-round-prob",
    label: "Rounds alongside the previous one",
    group: "Workload",
    fields: [],
    default: "0.35 (fixed in this version)",
    tip: "Chance a processing round runs alongside the previous one instead of after it.",
    body:
      "The only source of depth variety at a fixed round count.",
    see: ["converge-prob", "max-fanout"],
  },
  {
    id: "converge-prob",
    label: "Rounds that keep plates together",
    group: "Workload",
    fields: [],
    default: "0.5 (fixed in this version)",
    tip: "Chance a round keeps its plates together on one instrument.",
    body:
      "Otherwise it splits them across instruments working in parallel. A single plate always stays together.",
    see: ["concurrent-round-prob", "max-fanout"],
  },
  {
    id: "max-fanout",
    label: "Widest split",
    group: "Workload",
    fields: [],
    default: "4 (fixed in this version)",
    tip: "The most instruments one round may split its plates across.",
    body:
      "A split uses 2 up to this many instruments, never more than the round has plates.",
    see: ["concurrent-round-prob", "converge-prob"],
  },
];
