// The Lab view's results: the This week figures, the detail chips, the suggestion line, and
// what the stage says when there is no run to show.
import type { TopicDoc } from "../types.js";

const CHAPTER = "labview";

export const RESULTS_TOPICS: readonly TopicDoc[] = [
  {
    id: "guide-this-week",
    title: "Reading the This week results",
    chapter: CHAPTER,
    facts: "Lab view, under the stage",
    summary: "The week's figures, each with its explanation one click away.",
    body: [
      "Each figure is a button: select it to read what it measures for this week. Average is the mean time from an experiment's arrival to its finish, in minutes (in hours from ten hours up). Waiting is the share of that time spent waiting for an instrument. Busy is the share of the week the instruments were working; its explanation breaks it down by class or instrument type. Efficient is the share of the time from an experiment's first start to its finish that was work rather than transit or waiting.",
      "Rerouted is the share of finished experiments moved after an instrument failure. On time, shown when experiments carry deadlines, gives the number that finished by their deadline out of those that had one.",
      "When no experiment finished, only the busy figure is shown; when the run failed, its reason is shown instead of figures.",
    ],
    see: ["metrics", "guide-week-details", "failures"],
  },
  {
    id: "guide-week-details",
    title: "Result details and suggestions",
    chapter: CHAPTER,
    facts: "Lab view, under the This week figures",
    summary: "Per-experiment figures, supplied inputs, late steps, and the suggestion line.",
    body: [
      "By experiment, shown when the work is your own list or a file, gives each named experiment's count, average time from submission to result, the time within which 90% finished, its waiting share and, with deadlines, how many were on time. Inputs supplied lists anything the rule needed that the work did not provide, such as deadlines or tickets the run drew for it. A third chip, when present, counts time-sensitive steps that started late, or plate visits given up after repeated failures.",
      "Under the figures, simlab may offer one suggestion with a button to act on it. When another rule would be more than 1% faster on this week, the line names it and Use <rule> switches to it. When a generated week is mostly waiting and simple assays would be faster, Try simple assays sets one plate and one step per experiment. The ⓘ beside it says why it is suggested. Nothing is graded: the suggestion is a measurement, and you decide.",
    ],
    see: ["sched-metadata", "guide-rules-sheet", "guide-work-random"],
  },
  {
    id: "guide-run-status",
    title: "When no run is shown",
    chapter: CHAPTER,
    summary: "The messages over the stage, and what to do about each.",
    body: [
      "Run too large to view: the week would have more plate visits than the page can draw; lower the plates, steps or experiments. Run failed: the message gives the reason, usually a lab or work that cannot run as set. Nothing has run locally yet, or nothing has run on a fleet yet: you have switched between Local and Cloud; choose Run (after deploying a fleet, in Cloud mode).",
    ],
    visitor: {
      0: "Run too large to view: the week would have more plate visits than the page can draw; lower the plates, steps or experiments. Run failed: the message gives the reason, usually a lab or work that cannot run as set, or a week too large to run in the browser, which the simlab command line runs instead.",
    },
    see: ["guide-local-cloud", "guide-playback"],
  },
];
