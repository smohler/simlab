// The sheets about running: Rules (the ranking), the Local/Cloud choice, Deploy and Logs.
import type { TopicDoc } from "../types.js";

const CHAPTER = "sheets";

export const RUN_SHEET_TOPICS: readonly TopicDoc[] = [
  {
    id: "guide-rules-sheet",
    title: "Ranking the scheduling rules",
    chapter: CHAPTER,
    facts: "Lab view › Rank all 29",
    summary: "The same week under all 29 rules, fastest first.",
    body: [
      "The Rules sheet runs the current week under every rule and lists them by average experiment time, fastest first, each with a bar against the slowest. The rule in use is highlighted; pause on a row for its description. Select a row to use that rule: the sheet closes and the week re-runs under it.",
      "A rule that cannot run on this week, for example one that ranks on deadlines when an experiment file has none, is listed under the ranking with the reason. The ⓘ beside the heading says what was compared. While the ranking runs, a progress line counts the rules done; it updates when the week changes while the sheet is open. While a deployed Cloud fleet has the rule built in, the rows cannot be selected.",
    ],
    visitor: {
      1: "A rule that cannot run on this week, for example one that ranks on deadlines when an experiment file has none, is listed under the ranking with the reason. The ⓘ beside the heading says what was compared. While the ranking runs, a progress line counts the rules done; it updates when the week changes while the sheet is open.",
    },
    see: ["sched-model", "sched-collapse", "guide-week-details"],
  },
  {
    id: "guide-local-cloud",
    title: "Local and Cloud runs",
    chapter: CHAPTER,
    facts: "Deploy sheet, or All settings › Run › Where it runs",
    summary: "Run in the app itself, or on a fleet of containers.",
    body: [
      "Local, the default, runs the week in the app and re-runs it after every change. Cloud runs it on a fleet of containers, one simulated device per instrument, started on this computer, and only when you choose Run. Cloud needs the app to be served by simlab's own server (the desktop app always is) and Docker to be running. The figures are the same simulation's either way.",
      "Switching between Local and Cloud clears the run on screen. Switching back to Local runs the week again at once. The choice is not saved: the app always opens in Local.",
    ],
    see: ["guide-deploy", "fidelity", "guide-run-status"],
  },
  {
    id: "guide-deploy",
    title: "Deploying a fleet",
    chapter: CHAPTER,
    facts: "Lab view › Deploy",
    summary: "Build, start, use and tear down the containers a Cloud run uses.",
    body: [
      "The switch at the top chooses Local or Cloud; in Local the sheet has nothing to deploy. In Cloud, Check fleet asks for the fleet's status without changing anything, and the steps below run in order. Configure: set the lab, work and settings first; settings named in amber are built into the containers, and the line beside this step says whether they match the running fleet. Build images builds the containers (minutes the first time) and starts nothing. Deploy fleet starts the fleet and leaves it running for repeated runs. Run: choose Run beside the lab. Tear down archives the fleet's records and logs, then stops it.",
      "While a step works, every button on the sheet is unavailable and the step shows its progress, then its result or error. After this window has built or deployed a fleet, the settings built into it, the rule among them, are locked everywhere in the app until you tear it down.",
    ],
    see: ["guide-local-cloud", "guide-logs", "time-factor"],
  },
  {
    id: "guide-logs",
    title: "Reading logs",
    chapter: CHAPTER,
    facts: "Lab view › Logs",
    summary: "What the simlab host and a fleet's containers printed.",
    body: [
      "CLI logs shows what the simlab host has printed, refreshing about once a second while the sheet is open; Read now refreshes it at once. Local runs print nothing here. In Cloud mode, Cloud logs shows what the fleet printed for the current rule and seed, as archived when the fleet was torn down; Show run logs reads it. The status line gives the number of lines; at most the last 500 are kept. A failed read is shown in red and stops the refreshing until you choose the button again.",
    ],
    see: ["guide-deploy", "seed"],
  },
];
