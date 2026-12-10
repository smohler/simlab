// The Lab view: its layout, the spec column, playback, the drawing and the bench overview, the
// hourly chart and the sample experiment. The results under the drawing, and the messages
// shown when there is no run, are in results.ts.
import type { TopicDoc } from "../types.js";

const CHAPTER = "labview";

export const LAB_VIEW_TOPICS: readonly TopicDoc[] = [
  {
    id: "guide-lab-layout",
    title: "Layout of the Lab view",
    chapter: CHAPTER,
    facts: "Header › Lab",
    summary: "The column that defines the run, the stage where it plays, and its results.",
    body: [
      "The column at the left holds what the run is made of: the Lab, the Work and the scheduling Rules. The stage in the middle draws the lab as the week plays, with a bar of controls above it and the hourly chart along its foot. The week's results, under This week, sit beneath the stage.",
      "Choosing Lab or Work in the column, or any other sheet button, opens a sheet between the column and the stage. The stage then shrinks to a live preview, so you can watch the effect of each edit.",
    ],
    see: ["guide-spec-column", "guide-playback", "guide-sheets", "guide-this-week"],
  },
  {
    id: "guide-spec-column",
    title: "The Lab, Work and Rules column",
    chapter: CHAPTER,
    facts: "Lab view, left column",
    summary: "What the run is made of, each part one click from its sheet.",
    body: [
      "Lab summarizes the lab: on the random layout its benches, instruments and how specialized the benches are; on a declared lab its benches and named instruments; and its working hours when it is not open around the clock. Its tag reads Approximate or Exact. Choose it to open the Lab sheet.",
      "Work summarizes the experiments: a generated week's count, plates and steps, or the names and counts from your list or file. Its tag reads Generated, Experiments or From a file. Choose it to open the Work sheet.",
      "Under Rules, the list holds the 29 scheduling rules in four groups: Basic, Priority, Timing and Advanced. Choosing one re-runs the week under it. The ⓘ button beside the list describes the rule in use, and Rank all 29 opens the Rules sheet. The line below gives the failure setting, such as No failures or 2% fail, down 2 hours; choose it to change the chance a step fails and how long an instrument is then down. The list is unavailable while a deployed Cloud fleet has the rule built in; pause on it to see why.",
    ],
    visitor: {
      2: "Under Rules, the list holds the 29 scheduling rules in four groups: Basic, Priority, Timing and Advanced. Choosing one re-runs the week under it. The ⓘ button beside the list describes the rule in use, and Rank all 29 opens the Rules sheet. The line below gives the failure setting, such as No failures or 2% fail, down 2 hours; choose it to change the chance a step fails and how long an instrument is then down.",
    },
    see: ["guide-lab-sheet", "guide-work-sheet", "guide-rules-sheet", "sched-model"],
  },
  {
    id: "guide-playback",
    title: "Running and playing back a week",
    chapter: CHAPTER,
    facts: "Header and the bar above the stage",
    summary: "When a week runs, and how to control the replay.",
    body: [
      "In Local mode the week re-runs by itself a moment after any change to the lab, the work, the rule or a setting, and the replay starts again from the beginning. In Cloud mode a Run button appears above the stage; it is the only way to start a Cloud run.",
      "The replay is an animation of results that are already complete. The button in the header reads Pause while it plays and Play when stopped; at the end of the week it reads Replay, which plays the same week again from the start without re-running it. Speed sets how many simulated minutes pass per second, from 1 to 100 (10 to start); it changes only the animation, never the results. The clock in the header gives the simulated day and time.",
    ],
    visitor: {
      0: "The week re-runs by itself a moment after any change to the lab, the work, the rule or a setting, and the replay starts again from the beginning.",
    },
    see: ["guide-local-cloud", "speed", "seed"],
  },
  {
    id: "guide-stage-views",
    title: "Lab, Jobs and Instruments views",
    chapter: CHAPTER,
    facts: "Lab view, bar above the stage",
    summary: "Three ways to see the same week.",
    body: [
      "Lab draws the facility: benches, instruments and plates moving between them, with the hourly chart below. Jobs is a timeline with one row per experiment, and Instruments a timeline with one row per instrument (up to 50 rows). Each timeline's header gives the average and longest experiment times and the number rerouted after a failure; its axis is in simulated minutes.",
    ],
    see: ["guide-canvas", "guide-hour-chart"],
  },
  {
    id: "guide-canvas",
    title: "Working with the lab drawing",
    chapter: CHAPTER,
    facts: "Lab view, stage, labs of four benches or fewer",
    summary: "Select, edit and move instruments directly in the drawing.",
    body: [
      "Each instrument is drawn with its class icon: one flask or several for its capacity, a bolt or a clock for short or long work, a bin for trash. Legend, at the lower right, lists every class with an example instrument.",
      "Select an instrument to open the Lab sheet in Exact mode with that instrument's details; select empty space to clear the selection. Drag an instrument onto another bench to move it there; the bench is highlighted as you drag. Editing in the drawing works on the Lab view once a week has run, and your first edit turns the random layout into your own declared lab.",
    ],
    see: ["guide-inspector", "guide-lab-exact", "instrument-classes"],
  },
  {
    id: "guide-bench-grid",
    title: "The bench overview",
    chapter: CHAPTER,
    facts: "Lab view, stage, labs of more than four benches",
    summary: "One tile per bench, and drilling into one bench.",
    body: [
      "A lab with more than four benches is shown as a grid of tiles, one per bench, sized so that every bench fits. Each tile shows one mark per instrument: hollow when idle, solid when busy, solid with a plate at the corner when plates are queued, and dark and struck through when down after a failure. Plates carried between benches move across the grid. The key under the stage names the marks.",
      "Select a tile to open that bench in the detailed drawing, where instruments can be selected and edited as in a small lab. To return to the grid, choose ← All benches above the stage or press Escape.",
    ],
    see: ["guide-canvas", "guide-hour-chart"],
  },
  {
    id: "guide-hour-chart",
    title: "The hourly chart",
    chapter: CHAPTER,
    facts: "Lab view, foot of the stage",
    summary: "Arrivals and how busy each kind of instrument was, hour by hour.",
    body: [
      "The top row counts arrivals. Each row below is one instrument type, or one class when the lab names no types, with up to seven rows; each hour is shaded by how busy that group was. Hours outside the lab's working hours are shaded across every row. A line follows the replay, and the figure at the end of each row is that row's busy share in the current hour.",
    ],
    see: ["lab-hours", "metrics"],
  },
  {
    id: "guide-sample",
    title: "Following a sample experiment",
    chapter: CHAPTER,
    facts: "Lab view › Sample experiment",
    summary: "A column that follows one experiment through the lab.",
    body: [
      "Sample experiment opens a column at the right that follows the experiment most recently set in motion, and switches to another when it finishes. It gives the experiment's number and status (pending, active or complete, and whether it was rerouted), the time elapsed, its execution efficiency, the time its plates spent idle, and any wait before it could enter storage, with a diagram of its path. The path is ringed in the drawing. Choose the button again to close the column.",
    ],
    see: ["dots", "metrics"],
  },
];
