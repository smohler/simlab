// The served reference book: docs.html. Generated from lib/docs — every chapter,
// every entry, plus a table of contents. Nothing here is hand-written prose.
//
// Navigation is native: each entry is a `<section id="doc-<id>">` and every link
// is an `<a href="#doc-<id>">`, so the browser does the scrolling and a URL is a
// permalink. The sim's tooltips point at the same anchors, which is why the
// drawer and this page can never disagree about where an entry lives.
import { CHAPTERS, anchorId, chapterEntries } from "../../lib/docs/index.js";
import type { BookEntry, Chapter } from "../../lib/docs/index.js";
import { el, docLink, entrySection } from "../docs/entry.js";

function tocChapter(chapter: Chapter, entries: BookEntry[]): HTMLElement {
  const wrap = el("section", "toc-chapter");
  const heading = el("a", "toc-chapter-title", chapter.title) as HTMLAnchorElement;
  heading.href = `#chapter-${chapter.id}`;
  const list = el("ul", "toc-list");
  for (const entry of entries) list.append(tocItem(entry));
  wrap.append(heading, list);
  return wrap;
}

function tocItem(entry: BookEntry): HTMLElement {
  const item = el("li", "toc-item");
  item.append(docLink(entry.id, "toc-link"));
  return item;
}

function chapterSection(chapter: Chapter, entries: BookEntry[]): HTMLElement {
  const wrap = el("section", "book-chapter");
  wrap.id = `chapter-${chapter.id}`;
  wrap.append(el("h2", "book-chapter-title", chapter.title), el("p", "book-blurb", chapter.blurb));
  for (const entry of entries) wrap.append(entrySection(entry, "h3"));
  return wrap;
}

/** Render the table of contents into `root`. Idempotent. */
export function mountToc(root: HTMLElement): void {
  root.replaceChildren();
  for (const chapter of CHAPTERS) root.append(tocChapter(chapter, chapterEntries(chapter.id)));
}

/** Render every chapter into `root`. Idempotent. */
export function mountBook(root: HTMLElement): void {
  root.replaceChildren();
  for (const chapter of CHAPTERS) root.append(chapterSection(chapter, chapterEntries(chapter.id)));
}

// The hash may name an entry the browser cannot reach yet, because the sections
// are built after load. Re-run the jump once the DOM exists.
function jumpToHash(): void {
  const id = location.hash.slice(1);
  if (id) document.getElementById(id)?.scrollIntoView({ block: "start" });
}

export function initBook(): void {
  const toc = document.getElementById("book-toc");
  const body = document.getElementById("book-body");
  if (toc) mountToc(toc);
  if (body) mountBook(body);
  jumpToHash();
}

/** Anchor for an entry, re-exported so a caller can build a deep link. */
export { anchorId };

if (typeof document !== "undefined" && document.getElementById("book-body")) initBook();
