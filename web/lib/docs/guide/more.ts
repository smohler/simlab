// All settings, settings files, the Help view, the files simlab reads, reporting a bug, and the
// desktop app's menus.
import type { TopicDoc } from "../types.js";

const CHAPTER = "more";

export const MORE_TOPICS: readonly TopicDoc[] = [
  {
    id: "guide-settings",
    title: "All settings",
    chapter: CHAPTER,
    facts: "Header › All settings",
    summary: "Every setting in one list, with search.",
    body: [
      "The list at the left filters the settings by group: Everything, Lab, Timing, Work, Experiment graphs, Experiment attributes, Failures, Scheduling and Run, each with its count. Find a setting searches names, command-line names and descriptions; Changed values only hides settings at their defaults. As a command shows the command line that reproduces the current settings.",
      "Each row gives the setting's name, a short description, its control, its command-line name, and a dot when it differs from its default (pause on the dot to see the default). Select the name to open its entry in the Settings reference; pause on the row for its description. A time can be a fixed number of minutes or a distribution: select its summary to edit it.",
      "A setting that cannot be changed says why in place of its description: the layout settings while a declared lab is in force (Discard edits in the Lab sheet unlocks them), the settings built into a deployed fleet until it is torn down, and values fixed in this version.",
    ],
    visitor: {
      2: "A setting that cannot be changed says why in place of its description: the layout settings while a declared lab is in force (Discard edits in the Lab sheet unlocks them), and values fixed in this version.",
    },
    see: ["guide-settings-file", "guide-help", "dist-model"],
  },
  {
    id: "guide-settings-file",
    title: "Importing and exporting settings",
    chapter: CHAPTER,
    facts: "All settings, header",
    summary: "Save every setting to a params.json file, and load one back.",
    body: [
      "Export params.json downloads every setting. Import params.json reads one back: the whole file is checked first, and if any part is wrong nothing is imported and the reason is shown. After an import, a line lists what was imported, what was kept because the lab or a deployed fleet sets it, what was ignored, and any old names read under their new ones. About params.json opens the Settings file topic in Help.",
    ],
    visitor: {
      0: "Export params.json downloads every setting. Import params.json reads one back: the whole file is checked first, and if any part is wrong nothing is imported and the reason is shown. After an import, a line lists what was imported, what was kept because the lab sets it, what was ignored, and any old names read under their new ones. About params.json opens the Settings file topic in Help.",
    },
    see: ["guide-files", "guide-settings"],
  },
  {
    id: "guide-files",
    title: "Lab, experiment and settings files",
    chapter: CHAPTER,
    summary: "The three files simlab reads and writes, and where each is used.",
    body: [
      "A lab file (TOML) lists every bench and instrument; save one from the Lab sheet, open one with Import a lab, or run it with simlab --lab. An experiment file (JSON) lists the exact experiments to run; save one from the Work sheet, open one in its File mode, or run it with simlab --experiments. A settings file, params.json, holds every value in All settings; import and export it there, or run it with simlab -p.",
      "The Help view describes each file's fields line by line, under Lab file, Experiment file and Settings file.",
    ],
    see: ["guide-import-lab", "guide-work-file", "guide-settings-file", "guide-help"],
  },
  {
    id: "guide-help",
    title: "The Help view",
    chapter: CHAPTER,
    facts: "Header › Help",
    summary: "Short topics on files, classes and results, and the way into this reference.",
    body: [
      "The topics at the left are Lab file, Experiment file and Settings file, each showing a file's text beside what each part means, with tables of optional fields; Instrument classes; and Results, which defines each figure. Buttons labelled Every field, in Help or About params.json elsewhere in the app open the matching topic.",
      "Under the topics, Settings reference opens a panel over the app with every setting's description, default and range; it also opens when you select a setting's name in All settings, and closes with × or Escape. Full reference opens this document.",
    ],
    see: ["guide-files", "instrument-classes", "guide-this-week"],
  },
  {
    id: "guide-report",
    title: "Reporting a bug",
    chapter: CHAPTER,
    facts: "Header › Report",
    summary: "Describe a problem and file it on GitHub, with what led to it.",
    body: [
      "Report opens a dialog over the current view. Give a Title and describe What happened?. Included shows the full report as it will be sent: your description; the state of the app (version, browser or desktop app, window size, view, open sheet, lab and changed settings); the last 80 actions that led to it, such as buttons pressed and values chosen; and the host's recent output.",
      "Nothing you type into the app's fields is recorded, and paths in your home folder are shortened. Review on GitHub opens a new issue on GitHub with the report filled in; nothing is sent until you submit it there. Copy report copies the full text instead. Close, or Escape, closes the dialog.",
    ],
    visitor: {
      0: "Report opens a dialog over the current view. Give a Title and describe What happened?. Included shows the full report as it will be sent: your description; the state of the app (version, browser, window size, view, open sheet, lab and changed settings); and the last 80 actions that led to it, such as buttons pressed and values chosen.",
    },
    see: ["guide-desktop"],
  },
  {
    id: "guide-desktop",
    title: "The desktop app",
    chapter: CHAPTER,
    summary: "The same app in a window of its own, with a Help menu.",
    body: [
      "The desktop app shows the same views as the browser and runs the same simulation, served from within the app itself, so Cloud runs and logs are always available. It has the standard menus of its platform; Edit provides cut, copy, paste and select all in every field.",
      "Help › simlab Reference opens this document in a window of its own, leaving your run as it is; choosing it again brings that window forward. Review on GitHub, in the bug report dialog, opens in your default browser.",
    ],
    see: ["guide-report", "guide-local-cloud"],
  },
];
