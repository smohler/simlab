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
      "The work is then shown back: a list as plate lanes with each count, a random week as three of its experiments and the shapes they are drawn from, with when the work arrives and when the lab is staffed. Close enough asks Do you have a lab yet? Not yet measures the labs of every size for the work, as Compare's Lab size does, with What if the work grows? and What if instruments fail? under it; Yes shows Is this your lab?, the same lab as the Your lab card, starting from one for the work unless you have your own, and Show my week answers Your lab, this week (described in Answers on the Start view). The link at the top steps back one list at a time.",
    ],
    see: ["guide-start-questions", "guide-your-lab", "guide-work-sheet"],
  },
  {
    id: "guide-start-questions",
    title: "Answers on the Start view",
    chapter: CHAPTER,
    summary: "What lab the work needs, or the week on your lab, and what to ask next.",
    body: [
      "Not yet, I'm planning one answers What lab does this work need? with the Lab size study of Compare, measured on the Start view: the labs of every size as curves, and a lab you pick to see what it holds and put on screen. What if the work grows? opens Compare at Load, What if instruments fail? at Failures.",
      "Show my week answers Your lab, this week: Time to result (the average, how long nine in ten took, and every experiment's time as bars), Busy, share of the week (each kind of instrument, busiest first), and As the work grows (the Load study of Compare). What if instruments fail? shows, under the answer, the same week with ten times the failures beside it as it is; What raises utilization? opens Compare at Utilization, and Watch the week the Lab view.",
    ],
    see: ["guide-compare", "guide-this-week"],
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
    summary: "From the Start view to a first answer, in five steps.",
    body: [
      "1. On the Start view, choose what your lab runs, and which one.",
      "2. Check the work shown back: change a count, how it arrives and when the lab is staffed, or choose Edit steps for the Work sheet. Choose Close enough.",
      "3. Say whether you have a lab yet. Not yet measures the labs of every size for the work; Yes shows your lab to check, then Show my week.",
      "4. Read the answer; select any figure on the Lab view to see what it means.",
      "5. Follow a question under the answer, or choose Watch the week to see the lab play it.",
    ],
    see: ["guide-work-list", "guide-this-week", "guide-rules-sheet", "guide-compare"],
  },
];
