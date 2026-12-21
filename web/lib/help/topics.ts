// The Help view's five topics, in the approved wording (the prototype's HELP table). Pure data:
// apps/render/shell/help.ts lays it out. A topic is either a FILE topic — rows of a file's
// text beside what each part means — or a LIST topic of named entries, each marked with a
// tone the stylesheet colours (help.css), never a colour written here.
//
// Topic ids are the link: any `data-help="<id>"` button opens that topic, from any view.

/** A swatch: a class's own colour, or the colour a result is drawn in. */
export type Tone = "st" | "ss" | "sl" | "ms" | "ml" | "tr" | "accent" | "util" | "eff" | "ink";

interface HelpRow {
  code: string;
  note: string;
}

interface HelpItem {
  tone: Tone;
  name: string;
  text: string;
}

/** A reference the reader opens: short rows, never a paragraph. */
export interface HelpTable {
  title: string;
  rows: { name: string; text: string; tone?: Tone }[];
}

export interface HelpTopic {
  id: string;
  /** In the topic list. */
  name: string;
  title: string;
  intro: string;
  rows?: HelpRow[];
  items?: HelpItem[];
  tables?: HelpTable[];
  notes: string[];
  /** It names a simlab command: a static build links to where the command line is installed. */
  cli?: true;
}

const LAB: HelpTopic = {
  id: "lab", name: "Lab file", title: "Lab file", cli: true,
  intro: "Every bench and instrument, in TOML. Opens here, and runs with simlab --lab my-lab.toml.",
  rows: [
    { code: '[lab]\nname = "Small Screening Lab"', note: "Optional name." },
    { code: 'measure = ["Plate reader"]', note: "Optional: the instrument types that measure a generated experiment, of any class; each must be a type the lab holds. Without it, any Single/Long instrument measures. An experiment file names its own." },
    { code: "[transit]\nwithin_bench = 0.5\nbetween_benches = 2.5", note: "Optional: minutes to carry a plate, on one bench or between two." },
    { code: '[[bench]]\nname = "Prep"\ninstruments = [', note: "One block per bench, one instrument per line." },
    { code: '  { name = "Plate Hotel 1", capacity = "storage", processing_time = 2 },', note: "name is a label. capacity (single, multi) and duration (short, long) make the class: a liquid handler is multi, long; a plate reader single, short. Storage and trash are capacities with no duration. An optional type (\"Plate reader\") is what a step may require. processing_time is in minutes." },
    { code: '  { name = "Absorbance Reader", capacity = "single", duration = "short", type = "Plate reader", processing_time = { distribution = "normal", mean = 6.0, std_dev = 1.0 } },', note: "Or a distribution: normal, uniform, lognormal, exponential, gamma, beta." },
    { code: '  { name = "Waste", capacity = "trash" },\n]', note: "Without processing_time, the class default. Storage and trash take no duration." },
  ],
  // crates/lab-manifest/src/model.rs `Instrument` and ops.rs: the optional operating fields.
  tables: [
    {
      title: "Optional instrument fields",
      rows: [
        { name: "hours", text: "\"06:00-24:00\": when it may start work, in place of the lab's hours" },
        { name: "holds", text: "storage only: plates it holds, in place of the run's storage capacity" },
        { name: "finish_in_hours", text: "true: starts only what it can finish before its hours close" },
        { name: "fail_rate", text: "0 to 1: its own chance of failing a step, in place of the run's" },
        { name: "mtbf", text: "mean minutes between breakdowns by the clock, whatever it runs" },
        { name: "repair", text: "minutes down after a failure, or a distribution; in place of the run's downtime" },
        { name: "setup", text: "{ minutes, items, lasts, until_close }: a preparation paid before a run when none is good" },
        { name: "batch", text: "multi only: plates of different experiments one run takes together" },
        { name: "batch_wait", text: "minutes an under-full batch waits for more before it starts" },
        { name: "load, unload", text: "minutes an operator works as each run starts and ends; it waits for one" },
        { name: "zone (on a [[bench]])", text: "a pod: an experiment of that zone uses only its benches and those in no zone" },
        { name: "[[zone]]", text: "name, copies, batches: a zone built N times; the rule keeps each experiment in one copy" },
        { name: "[operators]", text: "count = 2, hours = \"06:00-24:00\": the people who load and unload; without it, always enough" },
      ],
    },
  ],
  // The prototype broke each instrument over several lines; the manifest parser (TOML 1.0)
  // refuses a newline inside { }, "invalid inline table", so each stays on one line here.
  notes: ["A { } block cannot break across lines.", "A mistake is reported with its line and column; nothing is replaced until the whole file reads.", "A file of the earlier class model, whose store is single/short, is refused: state storage as capacity = \"storage\"."],
};

const EXPERIMENTS: HelpTopic = {
  id: "exp", name: "Experiment file", title: "Experiment file", cli: true,
  intro: "The exact experiments to run, in JSON. Retrieval, measurement and return to storage are added for you. Run it with simlab --experiments my-week.json.",
  rows: [
    { code: '{ "experiments": [\n  { "submit_time": 0,\n    "samples": 2,', note: "One entry per experiment. submit_time is minutes from the start of the week; samples is its plates." },
    { code: '    "deadline": 480,', note: "Optional: the minute of the week to finish by." },
    { code: '    "steps": [\n      { "kind": "Multi/Long",\n        "samples": [0, 1], "deps": [] },', note: "The class of instrument, its plates (from 0), and deps, the steps that must finish first." },
    { code: '      { "kind": "Single/Long",\n        "samples": [0], "deps": [0],\n        "duration": 240 }\n    ] }\n] }', note: "Minutes; without it, the instrument’s own time." },
  ],
  // crates/workload/src/protocol/mod.rs: a file's deadline goes into the event as it is, an absolute minute (as
  // the deadline stream's are), not a slack. kinds.rs: a step's kind is its class (`CLASSES`); the old
  // instrument words (`RETIRED`) are refused, naming the classes.
  // crates/workload/src/protocol/format.rs `Protocol` and validate.rs: the optional labels, the plate fields
  // (rebuild slice 4) and their checks;
  // crates/workload/src/inputs.rs: the rules that refuse a file lacking one.
  tables: [
    {
      title: "Step kinds",
      rows: [
        { tone: "st", name: "Storage", text: "where every plate starts and ends" },
        { tone: "ss", name: "Single/Short", text: "one plate at a time, a short step (a plate reader)" },
        { tone: "sl", name: "Single/Long", text: "one plate at a time, a long step (an incubator, a washer)" },
        { tone: "ms", name: "Multi/Short", text: "several plates at once, a short step (a centrifuge)" },
        { tone: "ml", name: "Multi/Long", text: "several plates at once, a long step (a liquid handler)" },
        { tone: "tr", name: "Trash", text: "where discarded plates go" },
        { name: "any case", text: "single/long is Single/Long; spaces around the slash are allowed" },
        { name: "old words", text: "liquid, liquidfast, liquidslow, incubate and measure are refused: name the class" },
      ],
    },
    {
      title: "Optional labels",
      rows: [
        { name: "name", text: "results are reported under it, one row per name; a step's name gets its own row" },
        { name: "count", text: "this many copies, their arrivals drawn; no submit_time" },
        { name: "due_in", text: "minutes after arrival; in place of deadline" },
        { name: "priority", text: "0 counts" },
        { name: "tickets", text: "1 or more" },
        { name: "period", text: "minutes, above 0" },
        { name: "task", text: "its jobs share one period" },
        { name: "class", text: "without it, the priority's band" },
        { name: "zone", text: "a bench's zone: its plates are stored and served there, and on benches in no zone" },
        { name: "repeat", text: "{ every, times }: the steps again, each copy every minutes later; one long-lived plate" },
      ],
    },
    {
      title: "Optional plate fields",
      rows: [
        { name: "measure", text: "plates measured; default all; [] none, and no measurement stage" },
        { name: "trash", text: "plates discarded after their last step, never measured or returned; needs a trash instrument" },
        { name: "retrieve_min, return_min", text: "minutes per plate; 0 is 0" },
        { name: "measure_min", text: "minutes; 0 is the instrument's own" },
        { name: "measure_kind", text: "the measurement's class, as a step's kind, such as Single/Short for a plate reader; default Single/Long" },
        { name: "left out", text: "the instrument's own time" },
      ],
    },
    {
      title: "Optional step fields",
      rows: [
        { name: "duration", text: "minutes; 0 is the instrument's own; or any processing_time distribution, drawn each visit" },
        { name: "type", text: "the instrument it needs, such as Incubator; measure_type for the measurement" },
        { name: "max_wait", text: "minutes; the plate stays if its next step can start at once; late starts count" },
        { name: "release_at", text: "minutes after submit_time before which it is not released; its plates wait in storage" },
        { name: "expires", text: "minutes after its release by which it must start, or it is skipped and counted expired" },
        { name: "due", text: "minutes after its release by which it should finish; later finishes are counted under its name" },
        { name: "spawns", text: "an experiment its completion releases, such as spent media; its due_in counts from then" },
      ],
    },
    {
      title: "What each rule needs, or it refuses the file",
      rows: [
        { name: "edf, dms", text: "deadline on all" },
        { name: "priority", text: "priority on all" },
        { name: "multilevel", text: "class or priority on all" },
        { name: "lottery, stride, cfs, wfq", text: "tickets on all" },
        { name: "rms", text: "period on one or more" },
        { name: "llf", text: "deadline on one or more" },
        { name: "rms, dms", text: "also read task and period" },
      ],
    },
  ],
  notes: [],
};

const SETTINGS_FILE: HelpTopic = {
  id: "params", name: "Settings file", title: "Settings file", cli: true,
  intro: "Every value in All settings, as JSON. Import and Export use it, and simlab -p params.json reads it.",
  rows: [
    { code: '{\n  "bpa_num": 5,\n  "ipb_num": 5,', note: "Names as All settings shows them; one left out takes its default." },
    { code: '  "samples_min": 2,\n  "samples_max": 3,', note: "The fewest and the most." },
    { code: '  "multi_short_time": {\n    "type": "normal",\n    "params": { "mean": 15, "std_dev": 3.75 } },', note: "Minutes, or a distribution: constant, normal, lognormal, uniform, beta, exponential, gamma." },
    { code: '  "scheduler_type": "balanced"\n}', note: "Any of the 34 rule names." },
  ],
  notes: ["simlab --template writes one with every setting. The seed and the lab and experiment files are not in it."],
};

const CLASSES: HelpTopic = {
  id: "classes", name: "Instrument classes", title: "Instrument classes",
  intro: "One flask or several: plates at once. Bolt or clock: short or long. Instruments of one class stand in for each other when one fails.",
  items: [
    { tone: "st", name: "Storage", text: "Holds plates: every experiment starts and ends at one. Stated as capacity \"storage\"." },
    { tone: "ss", name: "Single/Short", text: "One plate at a time, a short step, such as a single-plate reader." },
    { tone: "sl", name: "Single/Long", text: "One plate at a time, a long step, such as an incubator, a washer or an imager." },
    { tone: "ms", name: "Multi/Short", text: "Several plates together, a short step, such as a centrifuge spin or an acoustic dispenser." },
    { tone: "ml", name: "Multi/Long", text: "Several plates together, a long step, such as a liquid handler or a stacker reader." },
    { tone: "tr", name: "Trash", text: "Takes discarded plates." },
  ],
  notes: [
    "The class is not the time: a short instrument takes as long as its own processing time says.",
    "A type, such as Washer or Incubator, is a pool within a class; a step may ask for one.",
    "Measuring is a role, not a class: the lab file's measure names the types that measure; without it, any Single/Long instrument does.",
  ],
};

const RESULTS: HelpTopic = {
  id: "results", name: "Results", title: "Results",
  intro: "One set of figures per week.",
  items: [
    { tone: "accent", name: "Average experiment", text: "Minutes from arrival to its last plate returning." },
    { tone: "accent", name: "Waiting", text: "Of which, waiting for a free instrument." },
    { tone: "accent", name: "Rerouted", text: "Experiments with a visit moved after a failure." },
    { tone: "util", name: "Utilization", text: "The share of the week instruments spent working." },
    { tone: "eff", name: "Execution efficiency", text: "Once started, the share of time spent being worked on." },
    { tone: "ink", name: "Balance", text: "The geometric mean of the two above: high only where both are." },
  ],
  notes: [],
};

export const HELP_TOPICS: readonly HelpTopic[] = [LAB, EXPERIMENTS, SETTINGS_FILE, CLASSES, RESULTS];

/** The topic of that id, or the first one for an id no topic has. */
export function helpTopic(id: string): HelpTopic {
  return HELP_TOPICS.find((t) => t.id === id) ?? HELP_TOPICS[0];
}
