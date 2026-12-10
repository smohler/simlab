// One doc entry, rendered. Shared by the in-app drawer (apps/docs) and the
// served book (apps/book) so both surfaces emit the same DOM and the same
// `doc-<id>` anchors — that shared anchor is the whole reason a tooltip can link
// into either one.
import { anchorId, entryTitle } from "../../lib/docs/index.js";
import type { BookEntry } from "../../lib/docs/index.js";
import { CLI_INSTALL } from "../../lib/staticmode.js";

export function el(tag: string, cls: string, text?: string): HTMLElement {
  const node = document.createElement(tag);
  node.className = cls;
  if (text !== undefined) node.textContent = text;
  return node;
}

/** A link to another entry, live in both surfaces: native hash navigation in
 * the book, intercepted by the drawer's delegated data-doc listener in the app. */
export function docLink(id: string, cls = "doc-see-link"): HTMLAnchorElement {
  const a = el("a", cls, entryTitle(id)) as HTMLAnchorElement;
  a.href = `#${anchorId(id)}`;
  a.dataset.doc = id;
  return a;
}

function seeLine(ids: string[]): HTMLElement {
  const line = el("p", "doc-see", "See also: ");
  ids.forEach((id, i) => {
    if (i > 0) line.append(document.createTextNode(", "));
    line.append(docLink(id));
  });
  return line;
}

/** The static build's note on an entry naming a simlab command (#94), as Help says it. */
function installLine(): HTMLElement {
  const line = el("p", "doc-see", "The simlab command line is not part of this page: ");
  const a = el("a", "doc-see-link", "install it") as HTMLAnchorElement;
  a.href = CLI_INSTALL;
  a.target = "_blank";
  a.rel = "noopener";
  line.append(a, document.createTextNode("."));
  return line;
}

/** `<section id="doc-x">` with heading, facts line, body paragraphs, see-also. */
export function entrySection(entry: BookEntry, heading = "h4"): HTMLElement {
  const section = el("section", "doc-entry");
  section.id = anchorId(entry.id);
  section.append(el(heading, "doc-label", entry.title));
  if (entry.facts) section.append(el("p", "doc-meta", entry.facts));
  for (const para of entry.body) section.append(el("p", "doc-body", para));
  if (entry.install) section.append(installLine());
  if (entry.see.length) section.append(seeLine(entry.see));
  return section;
}
