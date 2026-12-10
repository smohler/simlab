// The Logs pane (S-172; a ribbon tab of its own then, a sheet of the Lab view now), reading two sources.
//
// The user's words, 2026-09-08: "In the deploy tab at the very bottom there is view logs? We
// should pull that view out to a tab equal to 'Deploy' where I can view the CLI logs OR the cloud
// logs", and then "So it should go Scheduler, Deploy, Logs". It WAS the bottom section of the
// deploy view: MEASURED in Chrome at 1440x793, its rect was y=989..1193 — past the bottom of a
// 793 px fold and past the deploy pane's own 32vh cap, so the only way to read it was to scroll
// the pane.
//
// `fleetOnly` moved DOWN with it, onto the cloud SOURCE rather than onto this panel: the archive
// is a question about a fleet that ran, the host's own lines are worth reading in Local mode too.
// So Local offers one source and Cloud offers both, and neither mode shows an empty panel. It is
// painted here rather than with `paintFleetOnly`, which asserts a `.mode-toggle` in the view it
// is given — one belongs in Deploy, where the mode is CHOSEN, and a second would be a second
// control for one page-global setting.
import { fidelityMode, onFidelityChange } from "../../../lib/fidelitymode.js";
import { CLOUD } from "./cloud.js";
import { CONSOLE, EVERY_MS } from "./console.js";
import { clearRows, el, ROWS_ID, SAID_ID, say, slot } from "./dom.js";
import type { Source } from "./source.js";

const SOURCES: Source[] = [CONSOLE, CLOUD];
const NOTE_ID = "logs-note";

let selected: Source = CONSOLE;
let timer: ReturnType<typeof setInterval> | null = null;
let panel: { view: HTMLElement; btn: HTMLButtonElement } | null = null;
// Whether the Logs sheet is the open one. A tail is only ever armed while it is: the
// fleet-only fallback below re-selects a source from a fidelity change, and the mode is CHOSEN
// on the Deploy tab — so without this, leaving Cloud while looking at Deploy starts a poll a
// second for a pane that is not on screen.
let visible = false;

function stopTail(): void {
  if (timer === null) return;
  clearInterval(timer);
  timer = null;
}

// Only the action button is disabled while a read is in flight, never the lifecycle's: a read
// brings postgres up alone and takes nothing down, so it is safe beside a build. A failed read
// STOPS the tail — a route answering 500 once a second would overwrite the reason with itself.
function load(btn: HTMLButtonElement): void {
  btn.disabled = true;
  void selected
    .load()
    .catch((e) => {
      stopTail();
      say(e instanceof Error ? e.message : String(e), true);
    })
    .finally(() => {
      btn.disabled = false;
    });
}

function startTail(): void {
  stopTail();
  if (!panel || !selected.live || !visible) return;
  const btn = panel.btn;
  timer = setInterval(() => load(btn), EVERY_MS);
}

function paintSelection(): void {
  if (!panel) return;
  panel.view.querySelectorAll<HTMLButtonElement>("[data-source]").forEach((b) => {
    const on = b.dataset.source === selected.key;
    b.classList.toggle("active", on);
    b.setAttribute("aria-selected", String(on));
  });
  document.getElementById(NOTE_ID)!.textContent = selected.note;
  panel.btn.textContent = selected.action;
}

// Switching source CLEARS the rows. The two sources answer different questions about different
// processes, so interleaving their lines in one list would be the one thing two sources exist to
// prevent — and each forgets its cursor, so a re-selection re-reads rather than resumes.
function choose(next: Source): void {
  stopTail();
  selected = next;
  selected.reset();
  clearRows();
  say("—");
  paintSelection();
  startTail();
}

// Hidden, not disabled, and for `paintFleetOnly`'s stated reason: a greyed-out "Cloud logs" in
// Local still implies Local might one day archive some.
function paintSources(): void {
  if (!panel) return;
  const cloud = fidelityMode() === "cloud";
  panel.view.querySelectorAll<HTMLElement>("[data-fleet-only]").forEach((e) => {
    e.hidden = !cloud;
  });
  if (selected.fleetOnly && !cloud) choose(CONSOLE);
}

function sourceButton(src: Source): HTMLButtonElement {
  const b = document.createElement("button");
  b.className = "apollo-btn apollo-btn-secondary logs-source";
  b.textContent = src.label;
  b.dataset.source = src.key;
  b.setAttribute("role", "tab");
  if (src.fleetOnly) b.dataset.fleetOnly = "";
  b.addEventListener("click", () => choose(src));
  return b;
}

function toggle(): HTMLElement {
  const bar = el("div", "logs-sources");
  bar.setAttribute("role", "tablist");
  SOURCES.forEach((src) => bar.appendChild(sourceButton(src)));
  return bar;
}

// Reads once, then re-arms: `load` stops the tail on a failure, so pressing again is how a tail
// that gave up gets going, and on a live source it also restarts the cadence from now.
function actionButton(): HTMLButtonElement {
  const btn = document.createElement("button");
  btn.className = "apollo-btn apollo-btn-secondary logs-act";
  btn.textContent = selected.action;
  btn.addEventListener("click", () => {
    load(btn);
    startTail();
  });
  return btn;
}

export function mountLogs(host: HTMLElement): HTMLElement {
  const view = el("section", "logs-panel");
  panel = { view, btn: actionButton() };
  view.appendChild(toggle());
  view.appendChild(slot("p", "deploy-step-note", NOTE_ID, selected.note));
  view.appendChild(panel.btn);
  view.appendChild(slot("p", "deploy-said", SAID_ID, "—"));
  view.appendChild(slot("ol", "logs-rows", ROWS_ID));
  host.appendChild(view);
  paintSelection();
  paintSources();
  onFidelityChange(paintSources);
  return view;
}

/** The tail must not outlive the pane being looked at: a poll a second for a list nobody can see
 *  is a request a second forever. Called when the Logs sheet opens and closes. */
export function showLogs(): void {
  visible = true;
  startTail();
}

export function hideLogs(): void {
  visible = false;
  stopTail();
}
