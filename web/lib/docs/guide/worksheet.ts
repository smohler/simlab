// The Work sheet: its three sources (Experiments, Random, File), steps, instrument types, the
// generated week's attributes, and the arrival pattern.
import type { TopicDoc } from "../types.js";

const CHAPTER = "sheets";

export const WORK_SHEET_TOPICS: readonly TopicDoc[] = [
  {
    id: "guide-work-sheet",
    title: "The Work sheet",
    chapter: CHAPTER,
    facts: "Lab view › Work",
    summary: "Choose where the week's experiments come from.",
    body: [
      "The switch in the header picks the source of experiments. Experiments is a list you write, one card per kind of experiment with its count per week. Random draws a week from ranges you set. File runs the exact experiments in an experiment file. A new session starts on Random; the Start view's first question may switch it to Experiments.",
      "Save as a file downloads the week as an experiment file. A list or file is saved as it is; a generated week is written out experiment by experiment, so that it runs the same from the command line, and any detail the file format cannot carry is listed. All settings opens the Work group of All settings.",
      "Every edit is checked before it takes effect. If the work cannot run, the reason appears at the top of the sheet and the previous week stays in force.",
    ],
    see: ["guide-work-list", "guide-work-random", "guide-work-file", "guide-files"],
  },
  {
    id: "guide-work-list",
    title: "Describing experiments",
    chapter: CHAPTER,
    facts: "Work sheet › Experiments",
    summary: "One card per kind of experiment: its name, count, plates and due time.",
    body: [
      "Each card's header holds the experiment's name, how many arrive a week, its number of plates, the hours from arrival to result it is due in (0 for no due time), and runs, which keeps it in the list but out of the week when cleared (the last one running stays on). × at the right of the header removes the card when there is more than one. Add an experiment, under the cards, adds the next of the example experiments: a viability assay, a time course and a sample preparation.",
      "Below the header the experiment's steps run left to right, joined by arrows, and always end with Read, the measurement step, with its instrument type, its class (any of the four processing classes, Single/Long unless you pick another, such as Single/Short for a plate reader) and its minutes. Retrieval from storage, the trip between instruments and the return to storage are added for you.",
    ],
    see: ["guide-work-steps", "guide-work-arrivals", "dots"],
  },
  {
    id: "guide-work-steps",
    title: "Adding and arranging steps",
    chapter: CHAPTER,
    facts: "Work sheet › Experiments, on a card",
    summary: "Each step's name, instrument type, class, minutes and plates.",
    body: [
      "Each step tile has a name, the instrument type it needs (such as Incubator), its class (Single/Short, Single/Long, Multi/Short or Multi/Long) and its minutes. On an experiment with more than one plate, Plates says which it works on: all, one plate such as 1, or a list such as 1-3, 5, counted from 1. × removes the step when the experiment has more than one.",
      "+ at the end of the row adds a step after the last. + Parallel, under a column, adds a step beside that one, so the two run at the same time on different plates; a plate is added if needed. You never enter dependencies: a step waits for the last earlier step on each of its plates. When a column holds more than one step, a graph of the experiment is drawn under the card.",
    ],
    see: ["guide-work-types", "instrument-classes"],
  },
  {
    id: "guide-work-types",
    title: "Matching steps to instruments",
    chapter: CHAPTER,
    facts: "Work sheet › Experiments",
    summary: "What to do when the lab has no instrument of the type a step names.",
    body: [
      "A step is served by any instrument of its class whose type matches. When the lab has no instrument of a type the steps name, or names no types at all, a line under the cards says so. Give my lab these instruments then assigns types and names to the lab's instruments, sharing each class out in proportion to the minutes the steps ask of it. If a class has too few instruments for the types it must serve, the line says which.",
    ],
    see: ["guide-inspector", "instrument-classes"],
  },
  {
    id: "guide-work-random",
    title: "Generating a random week",
    chapter: CHAPTER,
    facts: "Work sheet › Random",
    summary: "The number of experiments, and the ranges each is drawn from.",
    body: [
      "Experiments per week sets how many arrive (900 to start). Under One experiment, the three starting points set typical ranges: Simple assays (one plate, one round), Routine (one to two plates, two to three rounds) and Screens (two to three plates, three to five rounds); the matching one is highlighted. Plates per experiment and Processing rounds set the ranges directly, and the class mix weights which class each processing step uses.",
      "The fixed graph-shape figures follow, then drawings of the week's first four experiments, one icon per step with its plates.",
    ],
    see: ["total-experiments", "samples", "steps", "class-mix", "guide-work-attributes"],
  },
  {
    id: "guide-work-attributes",
    title: "Deadlines, priorities, shares and repeats",
    chapter: CHAPTER,
    facts: "Work sheet › Random › Each experiment carries",
    summary: "The labels some rules rank on.",
    body: [
      "Four boxes give each generated experiment a label: A deadline, due one to eight hours after it arrives; A priority, from 1 to 10; A share of the lab, from 1 to 100 tickets; and A repeat schedule, a set of experiments that recur at a fixed interval. A box that is off reads Off. If the rule in use ranks on that label, the line says so: the run draws the label anyway, and lists it under Inputs supplied.",
    ],
    see: ["sched-metadata", "deadline-slack", "priority", "ticket", "periodic-experiments"],
  },
  {
    id: "guide-work-arrivals",
    title: "Arrival pattern",
    chapter: CHAPTER,
    facts: "Work sheet › Experiments or Random › Arrivals",
    summary: "When in the day experiments arrive, and how evenly.",
    body: [
      "Arrival hours runs from Round the clock to Daytime, and Arrivals from Evenly spaced to In bursts. Neither changes how many experiments arrive, only when. The chart below counts the current week's arrivals per hour, across every day of the week.",
    ],
    see: ["arrival-curve", "cyclicality", "burstiness"],
  },
  {
    id: "guide-work-file",
    title: "Using an experiment file",
    chapter: CHAPTER,
    facts: "Work sheet › File",
    summary: "Run the exact experiments in a JSON experiment file.",
    body: [
      "Drop a .json experiment file on the sheet, or choose Choose a file. Two examples can be downloaded: a week of 300 screening experiments generated for the current lab, and a single branching dose-response experiment. Every field, in Help opens the Experiment file topic in Help.",
      "A file that cannot be used is reported with the reason. A file that can becomes the week at once: the sheet shows its name and a summary of its experiments, with Choose another file and Back to a pattern, which returns to a generated week. A file that lacks a label the current rule needs, such as a deadline for EDF, is refused with the names of the experiments that lack it.",
    ],
    see: ["guide-files", "sched-metadata", "experiments"],
  },
];
