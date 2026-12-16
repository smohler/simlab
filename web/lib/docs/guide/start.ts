// Getting started: what simlab is for, the main window and its header, and the Start view.
// The guide chapters describe the app as a person uses it, control by control, in the words
// the controls show; nothing here names a source file.
import type { TopicDoc } from "../types.js";

const CHAPTER = "start";

export const START_TOPICS: readonly TopicDoc[] = [
  {
    id: "guide-about",
    title: "About simlab",
    chapter: CHAPTER,
    summary: "A simulator for one week of experiments in an automated laboratory.",
    body: [
      "simlab simulates a week of experiments moving through an automated laboratory: each experiment's plates leave storage, visit the instruments its steps need, are measured, and return. You describe three things, the lab (benches and instruments), the work (the experiments and when they arrive) and the scheduling rule that decides which plate each instrument serves next. simlab runs the week and reports how long experiments took, how much of that was waiting, and how busy the instruments were.",
      "A week takes well under a second to simulate, so every change re-runs it at once. The same engine runs in the browser, in the desktop app and on the command line, and the three give the same figures for the same settings and seed.",
    ],
    visitor: {
      1: "A week takes well under a second to simulate, so every change re-runs it at once. The same engine runs in this page and on the simlab command line, and the two give the same figures for the same settings and seed.",
    },
    see: ["guide-window", "guide-first-run", "model"],
  },
  {
    id: "guide-window",
    title: "The main window",
    chapter: CHAPTER,
    summary: "The header, its five views, and the controls that appear on the Lab view.",
    body: [
      "The header runs across the top of every view. The simlab name at the left returns to the Start view. The buttons beside it switch between the five views: Start, Lab, Compare, All settings and Help. Switching views keeps the current run, your settings and any deployed fleet; the app opens on Start.",
      "On the Lab view the header also shows the lab's name (Random layout until you declare a lab), the Play button (Pause while the week plays, Replay once it ends) and the simulated clock, which reads Day 1, 00:00 at the start of the week. Report, at the far right of every view, opens the bug report dialog.",
    ],
    visitor: {
      0: "The header runs across the top of every view. The simlab name at the left returns to the Start view. The buttons beside it switch between the five views: Start, Lab, Compare, All settings and Help. Switching views keeps the current run and your settings; the app opens on Start.",
    },
    see: ["guide-start", "guide-lab-layout", "guide-compare", "guide-settings", "guide-help", "guide-report"],
  },
  {
    id: "guide-start",
    title: "The Start view",
    chapter: CHAPTER,
    facts: "Header › Start",
    summary: "Three questions that set up the work and lead to the answer you want.",
    body: [
      "The Start view asks what your lab runs, then one more question about it, then what you want to know. Pause on a choice, or move to it with the keyboard, to see a short description under it.",
      "What does your lab run? One experiment, many times asks which experiment, such as NGS library prep, cell passaging or tissue to H&E slides, and repeats it through the week. A few different experiments asks what kind of lab (NGS, cell culture, histology or general assays) and loads a few variants of its workflows, each with its own count. Something different every time asks what shape the work is (very branchy, short chains, long chains, or a mix) and sets a random week to match. Experiments you have already written are kept.",
      "The work is then shown back: a list as plate lanes with each count, a random week as three of its experiments and the shapes they are drawn from, with when the work arrives and when the lab is staffed. Close enough asks Do you have a lab yet? Not yet measures the labs of every size for the work, as Compare's Lab size does, with What if the work grows? and What if instruments fail? under it; Yes shows Is this your lab?, the same lab as the Your lab card, starting from one for the work unless you have your own, and Show my week goes on to What do you want to know? (described in Questions on the Start view). The link at the top steps back one list at a time.",
    ],
    see: ["guide-start-questions", "guide-your-lab", "guide-work-sheet"],
  },
  {
    id: "guide-start-questions",
    title: "Questions on the Start view",
    chapter: CHAPTER,
    summary: "Where each question leads.",
    body: [
      "Set up my experiment (or Set up my experiments, or Set up the mix) opens the Work sheet, where you give the steps, instruments, times and counts.",
      "What lab do I need? and How much can my lab do? open the Compare view at Lab size and at Load. What raises utilization? opens Compare at Utilization, What if instruments fail? at Failures, and Mixed or specialized benches? at Arrangement.",
      "Can my lab keep up? and How long do results take? open the Lab view, where the week plays and its results appear under the drawing. Which scheduling rule is fastest? opens the Rules sheet, which ranks all 29 rules on your week. Will my layout work? opens the Lab sheet in Exact mode, where you can edit every instrument or import a lab file.",
      "Not every question is offered for every answer to the first: the rule, arrangement and layout questions depend on whether your lab runs one experiment or several.",
    ],
    see: ["guide-compare", "guide-rules-sheet", "guide-lab-exact"],
  },
  {
    id: "guide-your-lab",
    title: "The Your lab card",
    chapter: CHAPTER,
    facts: "Start view, right side",
    summary: "A sketch of the current lab, with two shortcuts.",
    body: [
      "Your lab shows the lab's name and a small drawing of it, bench by bench, one dot per instrument in its class colour. Up to nine benches are drawn; the rest are counted. A key below gives each class and how many instruments it has. When a week cannot run, the reason appears under the key.",
      "Open this lab shows the Lab view. Edit this lab opens, in the card, how many of each instrument, the benches, and Mixed to Specialized; on the random layout the last two are its own settings, and a count makes it a declared lab. Import a lab opens the Import a lab sheet, where you can replace the lab with a lab file.",
    ],
    see: ["guide-lab-layout", "guide-import-lab", "instrument-classes"],
  },
  {
    id: "guide-first-run",
    title: "Running your first week",
    chapter: CHAPTER,
    summary: "From the Start view to a first set of results, in five steps.",
    body: [
      "1. On the Start view, choose what your lab runs.",
      "2. Choose Set up my experiment and adjust the steps, minutes and counts on the Work sheet; each edit re-runs the week.",
      "3. Choose Done to close the sheet and watch the lab play the week.",
      "4. Read the figures under This week; select any figure to see what it means.",
      "5. To try a different rule, choose one from the Rules list, or choose Rank all 29 to see every rule on the same week.",
      "To see how the lab copes with more or less work, or what size of lab the work needs, open Compare.",
    ],
    see: ["guide-work-list", "guide-this-week", "guide-rules-sheet", "guide-compare"],
  },
];
