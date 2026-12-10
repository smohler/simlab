// All settings: every setting the run takes, from the registry (lib/settings/registry.ts),
// grouped, searchable, and filterable to what differs from the command-line default — with
// the command line that runs the same thing. Rows are built once and filtered by hiding, so a
// control keeps its state (an open distribution, a half-typed number) across a search. What
// is shown is decided by lib/settings/filter.ts; this file only places it.
import { GROUPS, type Group } from "../../../lib/settings/types.js";
import { settingsIn } from "../../../lib/settings/registry.js";
import { groupIndex, matchesFilter, normalizeQuery, type SettingsFilter } from "../../../lib/settings/filter.js";
import { isChanged, onStoreChange } from "../../../lib/settings/store.js";
import { commandLine, type Said } from "../../../lib/settings/params.js";
import { showView } from "../shell/router.js";
import { fileButtons } from "./files.js";
import { mountRows, type Row } from "./rows.js";

const filter: SettingsFilter = { group: "all", query: "", changedOnly: false };
let apply: () => void = () => {};

function el<K extends keyof HTMLElementTagNameMap>(tag: K, cls: string, text = ""): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  node.className = cls;
  node.textContent = text;
  return node;
}

function groupNav(): HTMLElement {
  const nav = el("nav", "set-groups");
  nav.setAttribute("aria-label", "Setting groups");
  for (const g of groupIndex()) {
    const b = el("button", "spec set-group");
    b.type = "button";
    b.dataset.group = g.id;
    b.append(el("span", "", g.name), el("span", "set-count", String(g.count)));
    b.addEventListener("click", () => showSettings(g.id));
    nav.appendChild(b);
  }
  return nav;
}

function head(say: (t: Said) => void): HTMLElement {
  const row = el("div", "set-head");
  const help = el("button", "link", "About params.json");
  help.type = "button";
  help.dataset.help = "params";
  row.append(el("h1", "page-title", "All settings"), el("div", "fill"), help, ...fileButtons(say));
  return row;
}

function filters(): HTMLElement {
  const row = el("div", "set-filters");
  const search = el("input", "pick set-search");
  search.type = "search";
  search.placeholder = "Find a setting";
  search.setAttribute("aria-label", "Find a setting");
  search.addEventListener("input", () => ((filter.query = normalizeQuery(search.value)), apply()));
  const label = el("label", "set-check");
  const box = el("input", "");
  box.type = "checkbox";
  box.addEventListener("change", () => ((filter.changedOnly = box.checked), apply()));
  label.append(box, document.createTextNode("Changed values only"));
  row.append(search, label);
  return row;
}

function rowsWithHeads(host: HTMLElement): { rows: Row[]; heads: Map<Group, HTMLElement> } {
  const heads = new Map<Group, HTMLElement>();
  const rows: Row[] = [];
  for (const g of GROUPS) {
    const h = el("h2", "set-group-head", g);
    heads.set(g, h);
    host.appendChild(h);
    rows.push(...mountRows(host, settingsIn(g)));
  }
  return { rows, heads };
}

function commandBox(): [HTMLElement, HTMLElement] {
  const box = el("div", "set-command");
  const text = el("span", "set-command-text");
  box.append(el("span", "set-command-label", "As a command"), text);
  return [box, text];
}

function saidLine(): [HTMLElement, (t: Said) => void] {
  const said = el("p", "set-said");
  said.setAttribute("role", "status");
  return [said, (t) => ((said.textContent = t.text), said.classList.toggle("set-said-error", t.error))];
}

export function mountSettingsView(root: HTMLElement): void {
  const main = el("div", "set-main");
  const [said, say] = saidLine();
  const [cmd, cmdText] = commandBox();
  const list = el("div", "set-rows");
  const none = el("p", "set-none", "No setting matches that.");
  main.append(head(say), said, filters(), cmd, list, none);
  root.append(groupNav(), main);
  const { rows, heads } = rowsWithHeads(list);
  apply = () => {
    rows.forEach((r) => (r.el.hidden = !matchesFilter(r.setting, filter, isChanged)));
    heads.forEach((h, g) => (h.hidden = filter.group !== "all" || !rows.some((r) => r.setting.group === g && !r.el.hidden)));
    none.hidden = rows.some((r) => !r.el.hidden);
    root.querySelectorAll<HTMLElement>(".set-group").forEach((b) => b.classList.toggle("on", b.dataset.group === filter.group));
    cmdText.textContent = commandLine();
  };
  onStoreChange(() => apply());
  apply();
}

/** Open All settings at one group ("Every lab setting"), or everything. */
export function showSettings(group: Group | "all" = "all"): void {
  filter.group = group;
  apply();
  showView("settings");
}
