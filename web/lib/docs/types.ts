// The shape of one parameter's documentation entry. This is the ONLY place a
// param is explained: the tooltip (`tip`), the docs panel body (`body`), the
// panel label it attaches to (`label`) and the JSON/Rust fields it writes
// (`fields`) all live on one record, so a rename cannot half-happen.
//
// `id` is the anchor slug: the docs panel renders `id="doc-<id>"` and the
// tooltip link stamps `data-doc="<id>"`. Both come from here, so a link can
// only break if an entry is deleted — which the tests catch.
export type DocGroup =
  | "Timing"
  | "Layout"
  | "Reliability"
  | "Demand"
  | "Workload"
  | "Streams"
  | "Scheduler"
  | "Run";

export interface ParamDoc {
  /** Anchor slug, kebab-case. Must be unique across the registry. */
  id: string;
  /** The heading in the book and the drawer, when the setting's All settings label does not
   * fit an entry that covers several settings (a range's two ends, the five class shares). */
  title?: string;
  /** Exact control-label text the panel renders (`.cell-label` textContent). */
  label: string;
  group: DocGroup;
  /** Param fields written by this control. `[]` = not a sim param (Run group). */
  fields: string[];
  /** Value the panel starts at, with units. */
  default: string;
  /** Admissible span, when the param has one. */
  range?: string;
  /** One line, shown on hover. */
  tip: string;
  /** What it is and what moving it changes. Plain prose, no markdown. */
  body: string;
  /** Ids of related entries; rendered as links and checked by the tests. */
  see?: string[];
}

/** Chapters of the served book, in reading order: the guide to the app, then the reference. */
export type ChapterId =
  | "start"
  | "labview"
  | "sheets"
  | "compare"
  | "more"
  | "overview"
  | "parameters"
  | "distributions"
  | "schedulers";

// Everything the book documents that is NOT a single control: how to use each part of the
// app, the model, the 7 distribution families, the 29 rules. Same anchor rule as ParamDoc, so
// `see` may cross freely between the two kinds. Nothing here names a source file: the book is
// read by people using the app, not by people editing it.
export interface TopicDoc {
  /** Anchor slug, unique across BOTH registries. */
  id: string;
  title: string;
  chapter: ChapterId;
  /** One plain line of key facts under the title (a rule's admission and routing). */
  facts?: string;
  /** One line, used in the table of contents. */
  summary: string;
  /** Body paragraphs. Plain prose, no markdown. */
  body: string[];
  /** The static build's text (#80) for the paragraphs that speak of the server, a fleet or the
   * desktop app, by index into `body`; null leaves that paragraph out. */
  visitor?: Record<number, string | null>;
  see?: string[];
}

export interface Chapter {
  id: ChapterId;
  title: string;
  blurb: string;
  /** The static build's blurb, where `blurb` speaks of a fleet or the desktop app. */
  visitorBlurb?: string;
}

/** A ParamDoc or a TopicDoc flattened into what the book renderer draws. */
export interface BookEntry {
  id: string;
  title: string;
  /** Key facts shown under the title: a setting's default and range, a rule's decisions. */
  facts?: string;
  summary: string;
  body: string[];
  see: string[];
  /** The static build only (#94): the entry names a simlab command, so it links to where the
   * command line is installed. */
  install?: boolean;
}
