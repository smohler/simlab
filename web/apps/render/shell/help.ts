// Help: the topic list on the left and one topic beside it, from lib/help/topics.ts. A file
// topic is its file's text in rows, each beside what that part means; a list topic is named
// entries with the class's icon or a swatch in the figure's own colour (help.css `tone-*`).
//
// Linkable from anywhere: a `data-help="<topic>"` button on any view opens Help at that topic
// ("Every field, in Help", "About params.json"), and `showHelp` does the same
// from code. The two references under the list (the parameter drawer, the served book) are
// static in index.html, because apps/docs binds its toggle by id.
import { HELP_TOPICS, helpTopic, type HelpTable, type HelpTopic, type Tone } from "../../../lib/help/topics.js";
import { ICONS } from "../../../lib/icons.js";
import type { ClassId } from "../../../lib/labsheet/classes.js";
import { classIcon } from "../widgets/classicon.js";
import { CLI_INSTALL, isStatic } from "../../../lib/staticmode.js";
import { showView } from "./router.js";

// Spelled out, not built from the tone, so every class help.css styles is findable by name.
const TONE_CLASS: Record<Exclude<Tone, ClassId>, string> = {
  accent: "tone-accent", util: "tone-util", eff: "tone-eff", ink: "tone-ink",
};

let current = HELP_TOPICS[0].id;

function el<K extends keyof HTMLElementTagNameMap>(tag: K, cls: string, text = ""): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  node.className = cls;
  node.textContent = text;
  return node;
}

function fileRows(t: HelpTopic): HTMLElement {
  const box = el("div", "help-file");
  for (const r of t.rows ?? []) {
    const row = el("div", "help-row");
    const code = el("div", "help-code");
    code.appendChild(el("pre", "code", r.code));
    row.append(code, el("div", "help-row-note", r.note));
    box.appendChild(row);
  }
  return box;
}

/** A class's icon, or a figure's swatch. */
function mark(tone: Tone): Element {
  return tone in ICONS ? classIcon(tone as ClassId) : el("span", `swatch ${TONE_CLASS[tone as keyof typeof TONE_CLASS]}`);
}

function listItems(t: HelpTopic): HTMLElement {
  const list = el("dl", "help-list");
  for (const it of t.items ?? []) {
    const item = el("div", "help-item");
    const name = el("dt", "help-item-name");
    name.append(mark(it.tone), document.createTextNode(it.name));
    item.append(name, el("dd", "help-item-text", it.text));
    list.appendChild(item);
  }
  return list;
}

/** A reference table, closed until it is wanted. */
function table(t: HelpTable): HTMLElement {
  const box = el("details", "help-table");
  box.appendChild(el("summary", "help-table-title", t.title));
  const list = el("dl", "help-table-rows");
  for (const r of t.rows) {
    const name = el("dt", "help-table-name");
    if (r.tone) name.append(mark(r.tone));
    name.append(document.createTextNode(r.name));
    list.append(name, el("dd", "help-table-text", r.text));
  }
  box.appendChild(list);
  return box;
}

function tables(all: HelpTable[]): HTMLElement {
  const box = el("div", "help-tables");
  box.append(...all.map(table));
  return box;
}

// A visitor to the static build has the page and not yet the command line a topic names (#80).
function installNote(): HTMLElement {
  const note = el("p", "help-note", "The simlab command line is not part of this page: ");
  const link = el("a", "link", "install it");
  link.href = CLI_INSTALL;
  link.target = "_blank";
  link.rel = "noopener";
  note.append(link, document.createTextNode("."));
  return note;
}

function paint(): void {
  const t = helpTopic(current);
  const main = document.getElementById("help-main");
  main?.replaceChildren(
    el("h1", "page-title", t.title),
    el("p", "help-intro", t.intro),
    t.rows ? fileRows(t) : listItems(t),
    ...(t.tables ? [tables(t.tables)] : []),
    ...t.notes.map((n) => el("p", "help-note", n)),
    ...(t.cli && isStatic() ? [installNote()] : []),
  );
  document.querySelectorAll<HTMLElement>(".help-topic").forEach((b) => {
    b.classList.toggle("on", b.dataset.help === t.id);
    if (b.dataset.help === t.id) b.setAttribute("aria-current", "true");
    else b.removeAttribute("aria-current");
  });
}

/** Open Help at a topic (`lab`, `exp`, `params`, `classes`, `results`). */
export function showHelp(topic: string): void {
  current = helpTopic(topic).id;
  paint();
  showView("help");
}

/** Fill the topic list and wire every `data-help` button, present now or added later. */
export function mountHelp(): void {
  const list = document.getElementById("help-topics");
  for (const t of HELP_TOPICS) {
    const b = el("button", "spec help-topic", t.name);
    b.type = "button";
    b.dataset.help = t.id;
    list?.appendChild(b);
  }
  document.addEventListener("click", (e) => {
    const topic = (e.target as HTMLElement | null)?.closest<HTMLElement>("[data-help]")?.dataset.help;
    if (topic) showHelp(topic);
  });
  paint();
}
