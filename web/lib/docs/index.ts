// THE docs registry. Two kinds of entry live here and share ONE anchor
// namespace: parameters (params/, also consumed by the panel tooltips) and
// topics (guide/, how to use each part of the app; topics/, the model, the
// distribution families and the 29 rules).
//
// Both surfaces render from this module and nothing else: the in-app drawer
// (apps/docs) shows the parameter subset, the served book (apps/book) shows
// every chapter. An anchor is `doc-<id>` wherever it appears — section id,
// `data-doc` stamp, URL hash — so a link can only break by deleting an entry,
// which __tests__/unit/docs/ catches. A static build (lib/staticmode.ts) leaves out the
// entries about the server, the fleet and the desktop app, and every link to them, and reads a
// topic's `visitor` paragraphs and a chapter's `visitorBlurb` in place of those that mention them.
//
// Adding a parameter: one entry in params/. Adding anything else: one entry in
// the matching topics/ file, with `chapter` set. No other file changes.
import { setting } from "../settings/registry.js";
import { docShown, isStatic } from "../staticmode.js";
import type { BookEntry, Chapter, ChapterId, DocGroup, ParamDoc, TopicDoc } from "./types.js";
import { PARAM_DOCS, docById as paramById } from "./params/index.js";
import { START_TOPICS } from "./guide/start.js";
import { LAB_VIEW_TOPICS } from "./guide/labview.js";
import { RESULTS_TOPICS } from "./guide/results.js";
import { LAB_SHEET_TOPICS } from "./guide/labsheet.js";
import { WORK_SHEET_TOPICS } from "./guide/worksheet.js";
import { RUN_SHEET_TOPICS } from "./guide/runsheets.js";
import { COMPARE_TOPICS } from "./guide/compare.js";
import { MORE_TOPICS } from "./guide/more.js";
import { OVERVIEW_TOPICS } from "./topics/overview.js";
import { DIST_MODEL_TOPICS } from "./topics/distmodel.js";
import { DIST_FAMILY_TOPICS } from "./topics/distfamilies.js";
import { SCHED_MODEL_TOPICS } from "./topics/schedmodel.js";
import { BASIC_SCHED_TOPICS } from "./topics/basic.js";
import { PRIORITY_SCHED_TOPICS } from "./topics/priority.js";
import { TIMING_SCHED_TOPICS } from "./topics/timing.js";
import { ADVANCED_SCHED_TOPICS } from "./topics/advanced.js";

export type { BookEntry, Chapter, ChapterId, DocGroup, ParamDoc, TopicDoc };
export { DOC_GROUPS, PARAM_DOCS, anchorId, docByLabel, docFields, docForKey, docsInGroup } from "./params/index.js";

const ALL_CHAPTERS: readonly Chapter[] = [
  { id: "start", title: "Getting started", blurb: "What simlab does, the main window, and the Start view." },
  { id: "labview", title: "The Lab view", blurb: "Watching a week run, and reading its results." },
  {
    id: "sheets", title: "Lab view sheets", blurb: "The panels that set up the lab, the work and the rule, and run on a fleet.",
    visitorBlurb: "The panels that set up the lab, the work and the rule.",
  },
  { id: "compare", title: "Comparing labs", blurb: "The Compare view and its five studies." },
  {
    id: "more", title: "Settings, help and support", blurb: "All settings, the Help view, reporting a bug, and the desktop app.",
    visitorBlurb: "All settings, the Help view, and reporting a bug.",
  },
  { id: "overview", title: "Concepts", blurb: "What is simulated and how it is measured." },
  { id: "parameters", title: "Settings reference", blurb: "Every setting, with its default and range." },
  { id: "distributions", title: "Random distributions", blurb: "How a time or count is drawn, and the seven families." },
  { id: "schedulers", title: "Scheduling rules", blurb: "The 29 rules, and what each decides and ranks on." },
];

export const CHAPTERS: readonly Chapter[] = ALL_CHAPTERS.map((c) =>
  isStatic() && c.visitorBlurb ? { ...c, blurb: c.visitorBlurb } : c);

export const TOPICS: readonly TopicDoc[] = [
  ...START_TOPICS,
  ...LAB_VIEW_TOPICS,
  ...RESULTS_TOPICS,
  ...LAB_SHEET_TOPICS,
  ...WORK_SHEET_TOPICS,
  ...RUN_SHEET_TOPICS,
  ...COMPARE_TOPICS,
  ...MORE_TOPICS,
  ...OVERVIEW_TOPICS,
  ...DIST_MODEL_TOPICS,
  ...DIST_FAMILY_TOPICS,
  ...SCHED_MODEL_TOPICS,
  ...BASIC_SCHED_TOPICS,
  ...PRIORITY_SCHED_TOPICS,
  ...TIMING_SCHED_TOPICS,
  ...ADVANCED_SCHED_TOPICS,
].filter((t) => docShown(t.id));

const TOPICS_BY_ID = new Map(TOPICS.map((t) => [t.id, t]));

export function topicById(id: string): TopicDoc | undefined {
  return TOPICS_BY_ID.get(id);
}

export function topicsInChapter(chapter: ChapterId): TopicDoc[] {
  return TOPICS.filter((t) => t.chapter === chapter);
}

// An entry that tells the reader to run simlab (`simlab --lab`, `Command line: --lab ...`). Read
// from the text rather than listed by id, so a new entry naming a flag gets its link too.
const NAMES_COMMAND = /\bsimlab --?[a-z]|\bCommand line: --[a-z]/;

/** The static build's link to the install section (#94), for an entry naming a command. */
function installs(body: string[]): { install?: true } {
  return isStatic() && body.some((p) => NAMES_COMMAND.test(p)) ? { install: true } : {};
}

// A param's default and range are its facts line (its field names are not shown: the book is
// for people using the app, and All settings shows each command-line name). Its title is the
// label All settings gives its first field, so the drawer, the book and the settings rows name
// a setting one way; `doc.label` (the ribbon's) is left as the fallback for a field the
// registry does not hold.
function paramEntry(doc: ParamDoc): BookEntry {
  const parts = [`Default ${doc.default}`];
  if (doc.range) parts.push(`Range ${doc.range}`);
  return {
    id: doc.id,
    title: doc.title ?? setting(doc.fields[0] ?? "")?.label ?? doc.label,
    facts: parts.join(" · "),
    summary: doc.tip,
    body: [doc.body],
    see: (doc.see ?? []).filter(docShown),
    ...installs([doc.body]),
  };
}

/** A topic's paragraphs as this build shows them. */
function bodyOf(doc: TopicDoc): string[] {
  const v = doc.visitor;
  if (!isStatic() || !v) return doc.body;
  return doc.body.flatMap((p, i) => (i in v ? (v[i] === null ? [] : [v[i] as string]) : [p]));
}

function topicEntry(doc: TopicDoc): BookEntry {
  const see = (doc.see ?? []).filter(docShown);
  const body = bodyOf(doc);
  return { id: doc.id, title: doc.title, facts: doc.facts, summary: doc.summary, body, see, ...installs(body) };
}

/** Every entry of a chapter, flattened into what a renderer draws. */
export function chapterEntries(chapter: ChapterId): BookEntry[] {
  if (chapter === "parameters") return PARAM_DOCS.map(paramEntry);
  return topicsInChapter(chapter).map(topicEntry);
}

/** One param group, flattened — what the in-app drawer renders per group. */
export function groupEntries(group: DocGroup): BookEntry[] {
  return PARAM_DOCS.filter((d) => d.group === group).map(paramEntry);
}

/** Resolve an anchor id against BOTH registries — the one lookup links use. */
export function entryById(id: string): BookEntry | undefined {
  const param = paramById(id);
  if (param) return paramEntry(param);
  const topic = topicById(id);
  return topic ? topicEntry(topic) : undefined;
}

/** Title for a link, falling back to the raw id so a dead link is visible. */
export function entryTitle(id: string): string {
  return entryById(id)?.title ?? id;
}

export { paramById as docById };
