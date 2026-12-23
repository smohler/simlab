// Sheets in general, and the two that define the lab: the Lab sheet (Approximate, Exact, the
// instrument details) and Import a lab.
import type { TopicDoc } from "../types.js";

const CHAPTER = "sheets";

export const LAB_SHEET_TOPICS: readonly TopicDoc[] = [
  {
    id: "guide-sheets",
    title: "Working with sheets",
    chapter: CHAPTER,
    summary: "How a sheet opens and closes, and what stays on screen.",
    body: [
      "A sheet is a panel that opens beside the stage on the Lab view: Lab and Work from the left column, Rules from Rank all 35, and Deploy and Logs from the bar above the stage. Opening a sheet from another view switches to the Lab view. The button for the open sheet stays highlighted.",
      "A sheet's header holds its title, a mode switch where it has modes, its actions, and Done, which closes it (Import a lab has Cancel instead). While a sheet is open the stage becomes a live preview with Run, Deploy and Logs above it and a one-line result under it; the results strip and the sample experiment return when it closes. A sheet keeps its contents when closed, so a fleet's status or log lines are still there when you reopen it.",
    ],
    visitor: {
      0: "A sheet is a panel that opens beside the stage on the Lab view: Lab and Work from the left column, and Rules from Rank all 35. Opening a sheet from another view switches to the Lab view. The button for the open sheet stays highlighted.",
      1: "A sheet's header holds its title, a mode switch where it has modes, its actions, and Done, which closes it (Import a lab has Cancel instead). While a sheet is open the stage becomes a live preview with a one-line result under it; the results strip and the sample experiment return when it closes. A sheet keeps its contents when closed.",
    },
    see: ["guide-lab-layout", "guide-lab-sheet", "guide-work-sheet"],
  },
  {
    id: "guide-lab-sheet",
    title: "The Lab sheet",
    chapter: CHAPTER,
    facts: "Lab view › Lab",
    summary: "Set the lab by its proportions or instrument by instrument, and its working hours.",
    body: [
      "The switch in the header chooses the mode. Approximate describes the lab by its proportions, and simlab lays out the instruments. Exact lists every bench and instrument for you to edit one by one.",
      "The header's actions are Import a lab, which opens the Import a lab sheet; Save as a file, which downloads the lab as a TOML lab file with the times this run used, so that it runs the same from the command line; and All settings, which opens the Lab group of All settings. When an edit is refused, the reason appears at the top of the sheet.",
      "Both modes start with the lab's hours: 24/7, or Working hours, which sets 8 to 18 and shows the opening and closing hours for you to change. Outside working hours no new step starts; a running step finishes.",
    ],
    see: ["guide-lab-approx", "guide-lab-exact", "lab-hours", "guide-files"],
  },
  {
    id: "guide-lab-approx",
    title: "Describing a lab approximately",
    chapter: CHAPTER,
    facts: "Lab sheet › Approximate",
    summary: "Benches, instruments per bench, how specialized, and the class mix.",
    body: [
      "Benches and Instruments per bench set the lab's size. Spread runs from Mixed, every bench holding every class, to Specialized, each bench holding one class. The class table gives, for storage, each of the four processing classes and trash, an example instrument, its share of the lab and its processing time; select a time to set a fixed value or a distribution.",
      "Once you declare a lab (by editing it in Exact mode or importing a file), the size, spread and mix are set by that lab and locked here; the class times stay editable. Discard edits returns to the random layout.",
    ],
    see: ["bpa-num", "ipb-num", "dist-balance", "instrument-classes", "dist-model"],
  },
  {
    id: "guide-lab-exact",
    title: "Editing a lab instrument by instrument",
    chapter: CHAPTER,
    facts: "Lab sheet › Exact",
    summary: "Name, add, move and retime every bench and instrument.",
    body: [
      "Each bench is listed with an editable name, its instrument count and Add instrument, which adds a storage instrument. Each instrument shows its class icon, an editable name (press Enter or leave the field to keep it), its type and its time; select the time to open the instrument's details below it. Add a bench, at the end of the list, adds a bench with one instrument.",
      "On the random layout the status line reads that your first edit makes the lab yours: any edit, here or in the drawing, turns it into a declared lab. A declared lab has a name field and Discard edits, which returns to the random layout. A lab must keep at least one Storage instrument and one Trash; an edit that would remove the last of either is refused with the reason. When the lab's processing instruments state types, a Measured at row above the benches has a box for each type: tick the types that measure a generated experiment. Each measurement then goes to one instrument of a ticked type, whatever its class; with none ticked, any Single/Long instrument measures, an incubator included. An edit that would leave a ticked type with no instrument is refused with the reason. A lab with nowhere to measure can be drawn, but runs only work that measures nothing: a run whose experiments are measured is refused, naming the first that is.",
    ],
    see: ["guide-inspector", "guide-canvas", "lab"],
  },
  {
    id: "guide-inspector",
    title: "Instrument details",
    chapter: CHAPTER,
    facts: "Lab sheet › Exact, under a selected instrument",
    summary: "Every field of one instrument.",
    body: [
      "The details panel opens when you select an instrument in the drawing or its time in the list. Name is a label. Class is one of Storage, Single/Short, Single/Long, Multi/Short, Multi/Long or Trash. Type, such as Incubator, is what a step can ask for; leave it at any when steps do not need it. Bench moves the instrument to another bench, and Bench name renames the bench it is on.",
      "Own time, when checked, gives this instrument its own processing time, a fixed number of minutes or a distribution; unchecked, it takes its class's time, shown beside it. Duplicate adds a copy, Delete removes the instrument, and Close hides the panel.",
    ],
    see: ["instrument-classes", "dist-model", "guide-work-types"],
  },
  {
    id: "guide-import-lab",
    title: "Importing a lab file",
    chapter: CHAPTER,
    facts: "Lab sheet › Import a lab, or Start › Import a lab",
    summary: "Replace the lab with a TOML lab file.",
    body: [
      "Drop a .toml lab file on the sheet, or choose Choose a file. The two examples, small.toml and large.toml, can be downloaded as starting points, and Every field, in Help opens the Lab file topic in Help.",
      "A file that cannot be read is reported with the line and column of the mistake, and nothing changes. A file that reads is previewed with its name, benches and instruments: Replace my lab applies it and opens the Lab sheet in Exact mode, and Choose another file returns to the chooser. Transit times in the file replace the current ones. Cancel closes the sheet without importing.",
    ],
    see: ["guide-files", "guide-lab-exact", "lab"],
  },
];
