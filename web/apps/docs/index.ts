// The docs panel: a drawer over the sim that renders the parameter chapter of
// the reference from lib/docs. It is generated, never hand-written, so a doc
// entry and its link target come into existence together. The rest of the
// reference (model, distributions, schedulers) is the served book, docs.html.
//
// Links in: any element carrying data-doc="<id>" (stamped on every param label
// by apps/render/descriptions.ts) and the URL hash #doc-<id>, so a doc entry is
// linkable from outside the app too.
import { DOC_GROUPS, anchorId, docById, groupEntries } from "../../lib/docs/index.js";
import type { BookEntry, DocGroup } from "../../lib/docs/index.js";
import { el, entrySection } from "./entry.js";

function groupSection(group: DocGroup, entries: BookEntry[]): HTMLElement {
  const wrap = el("section", "doc-group");
  wrap.append(el("h3", "doc-group-title", group));
  for (const entry of entries) wrap.append(entrySection(entry));
  return wrap;
}

/** Render every group into `root`. Idempotent: replaces prior content. */
export function mountDocs(root: HTMLElement): void {
  root.replaceChildren();
  root.append(el("p", "doc-intro", "What each setting does, with its default and range. All settings is where to change them."));
  for (const group of DOC_GROUPS) root.append(groupSection(group, groupEntries(group)));
}

function panelEl(): HTMLElement | null {
  return document.getElementById("docs-panel");
}

// The nav tab reflects drawer state, so "Docs" reads as selected while open.
function markNav(open: boolean): void {
  document.getElementById("docs-toggle")?.classList.toggle("active", open);
}

/** Open the drawer, scrolled to `id` when given. */
export function openDocs(id?: string): void {
  const panel = panelEl();
  if (!panel) return;
  panel.hidden = false;
  document.body.classList.add("docs-open");
  markNav(true);
  if (!id) return;
  const entry = document.getElementById(anchorId(id));
  entry?.scrollIntoView({ block: "start" });
  entry?.classList.add("doc-entry-target");
}

export function closeDocs(): void {
  const panel = panelEl();
  if (!panel) return;
  panel.hidden = true;
  document.body.classList.remove("docs-open");
  markNav(false);
}

export function toggleDocs(): void {
  const panel = panelEl();
  if (!panel) return;
  if (panel.hidden) openDocs();
  else closeDocs();
}

function clearTargetHighlight(): void {
  document
    .querySelectorAll(".doc-entry-target")
    .forEach((e) => e.classList.remove("doc-entry-target"));
}

// One delegated listener for the whole document: every data-doc affordance,
// present now or added later, opens the drawer at its entry.
function bindDocLinks(): void {
  document.addEventListener("click", (ev) => {
    const link = (ev.target as HTMLElement | null)?.closest<HTMLElement>("[data-doc]");
    if (!link) return;
    // Only a real anchor needs its hash navigation suppressed; a param label
    // carrying data-doc must keep whatever native click behaviour it has.
    if (link.tagName === "A") ev.preventDefault();
    clearTargetHighlight();
    openDocs(link.dataset.doc);
  });
}

function bindChrome(): void {
  document.getElementById("docs-toggle")?.addEventListener("click", toggleDocs);
  document.getElementById("docs-close")?.addEventListener("click", closeDocs);
  document.addEventListener("keydown", (ev) => {
    if (ev.key === "Escape") closeDocs();
  });
}

// #doc-<id> in the URL opens the drawer at that entry on load.
function openFromHash(): void {
  const id = location.hash.replace(/^#doc-/, "");
  if (id && id !== location.hash && docById(id)) openDocs(id);
}

/** Mount the drawer content and wire every way in and out of it. */
export function initDocs(): void {
  const body = document.getElementById("docs-body");
  if (body) mountDocs(body);
  bindDocLinks();
  bindChrome();
  openFromHash();
}
