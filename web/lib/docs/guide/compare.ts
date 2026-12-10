// The Compare view and its five studies: Lab size, Load, Utilization (with the sweep),
// Arrangement and Failures, and how to read their curves.
import type { TopicDoc } from "../types.js";

const CHAPTER = "compare";

export const COMPARE_TOPICS: readonly TopicDoc[] = [
  {
    id: "guide-compare",
    title: "The Compare view",
    chapter: CHAPTER,
    facts: "Header › Compare",
    summary: "Run the current week many ways and compare the results.",
    body: [
      "Compare answers a question by running your week many times with one thing changed. The buttons at the top choose the study: Lab size, Load, Utilization, Arrangement and Failures. The view opens on the last study chosen (Utilization the first time); the Start view's questions open a study directly.",
      "A study runs when you open the view, and again when the week changes while it is on screen. A progress bar counts the runs; runs already done are kept, so returning to a study is quick. Leaving Compare, or choosing another study, stops the runs in progress.",
      "Each study ends with a line on what it found and a button to act on it, such as opening the settings concerned. Nothing is graded: the figures are measurements, and the judgment is yours.",
    ],
    see: ["guide-compare-size", "guide-compare-load", "guide-compare-levers", "guide-compare-arrangement", "guide-compare-failures"],
  },
  {
    id: "guide-compare-size",
    title: "Lab size: what lab do I need?",
    chapter: CHAPTER,
    facts: "Compare › Lab size",
    summary: "The same week on labs of every size, from one instrument of each kind up.",
    body: [
      "The study starts from a lab with one instrument of every kind the experiments ask for, then adds one instrument at a time of the busiest kind the week was short of, until no kind is short or the limit is reached. The At most field sets that limit, in instruments (100 to start). The line under the heading says why the study ended.",
      "Two curves plot the results against the number of instruments: the system curve (execution efficiency, utilization and balance) and the time to result (the average and the time within which 90% finished, on a log scale). For the lab you select on the curves, a line lists its instruments and how busy each kind was, and Use this lab makes it the current lab and opens the Lab view.",
    ],
    see: ["guide-compare-charts", "metrics"],
  },
  {
    id: "guide-compare-load",
    title: "Load: how much can my lab do?",
    chapter: CHAPTER,
    facts: "Compare › Load",
    summary: "Your lab with fewer and more experiments a week.",
    body: [
      "The study runs your lab with the week's experiment count scaled down and up, and plots the same two curves against experiments per week, with your current load marked. Where utilization stops rising, the lab is full; where the time to result turns sharply upward, work is queueing.",
    ],
    see: ["guide-compare-charts", "total-experiments"],
  },
  {
    id: "guide-compare-charts",
    title: "Reading the curves",
    chapter: CHAPTER,
    facts: "Compare › Lab size and Load",
    summary: "Point, pin and read every figure.",
    body: [
      "Point at a chart to move a crosshair to the nearest run, and select to pin it; the slider under the charts does the same from the keyboard. The readout beside it lists every figure for that run. All figures opens a table of every run: efficiency, utilization, balance and days to finish, then the average and 90% times and the waiting share, with on-time counts when experiments have deadlines. On Lab size the last column says which instrument each row added.",
    ],
    see: ["metrics"],
  },
  {
    id: "guide-compare-levers",
    title: "Utilization: what raises it",
    chapter: CHAPTER,
    facts: "Compare › Utilization",
    summary: "One change at a time, and how much each moves utilization and balance.",
    body: [
      "The table runs your week once per change: One more bench, More experiments (20% more a week), More storage (twice the slots), Faster instruments (20% shorter), Faster transit (half), Specialized or Mixed benches (the opposite of yours), Fewer failures, and the fastest scheduling rule. Each row shows the change in utilization, as a bar from zero, and the change in balance; a dash means the change does not apply to this lab or work.",
      "The line under the table names the change that raises utilization most, and the button beside it opens the relevant place: the Rules sheet, another study, or a group of All settings.",
    ],
    see: ["guide-compare-sweep", "metrics", "storage-capacity"],
  },
  {
    id: "guide-compare-sweep",
    title: "Sweeping one lever",
    chapter: CHAPTER,
    facts: "Compare › Utilization › Sweep one lever",
    summary: "One change over its whole range.",
    body: [
      "The tabs offer the three changes that moved utilization most, such as Experiments, Benches, Storage, Instrument times, Carrying time, Specialization or Failures. The chart plots execution efficiency, utilization and balance across the change's range, with your lab marked, and one line sums up the result. A declared lab cannot sweep its benches or arrangement, and an experiment file cannot sweep its count; the panel says so.",
    ],
    see: ["guide-compare-levers"],
  },
  {
    id: "guide-compare-arrangement",
    title: "Arrangement: mixed or specialized benches",
    chapter: CHAPTER,
    facts: "Compare › Arrangement",
    summary: "The same week with every class on each bench, and with one class per bench.",
    body: [
      "Two panels sketch the benches each way and give the average experiment time, waiting, the share rerouted and how busy the instruments were. The verdict says whether one arrangement finishes experiments faster, and the button switches the lab to it. Only the random layout has an arrangement: on a declared lab the study says so and offers to open the lab.",
    ],
    see: ["dist-balance", "failures"],
  },
  {
    id: "guide-compare-failures",
    title: "Failures: what if instruments fail",
    chapter: CHAPTER,
    facts: "Compare › Failures",
    summary: "The same week at today's failure rate and at ten times it.",
    body: [
      "Two panels compare the week at the current failure rate and at ten times as many failures (or with failures switched on, when the rate is 0). The verdict says how much slower experiments finish, and Failure settings opens the failure settings in All settings.",
    ],
    see: ["failures", "fail-rate", "downtime"],
  },
];
