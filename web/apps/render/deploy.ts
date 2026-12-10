// Deploy (S-106b; a ribbon tab from S-144, a sheet of the Lab view since the ribbon went): the
// fleet's lifecycle as the five steps it is — configure, build, deploy, run, tear down.
//
// It replaces the FIDELITY select the Layout tab used to carry. A select was the
// wrong shape: switching it changed nothing about a fleet, while a real cloud run
// needs images built, containers up, and something left running afterwards to look
// at. Those are steps, in an order, each of which can fail on its own.
//
// The step table itself moved to `lib/deploysteps.ts` (S-179) when this file hit 250 of its
// 250 lines; the move was behaviour-preserving and took only data with it.
//
// No business logic here. Every step POSTs one verb to /api/deploy (S-106a) and
// renders what came back — `message` and `containers_up` — verbatim. The tab does
// not parse those sentences, does not decide what a verb means, and does not gate
// one step behind another: `fidelity::deploy` owns the lifecycle, and a RUN with no
// fleet is answered by the run path itself (S-129), not guessed at here.
import { collectParams, readSeed } from "./state.js";
import { bakedDrift, driftText, lockBaked, readBaked } from "../../lib/baked.js";
import { num, onStoreChange } from "../../lib/settings/store.js";
import { fidelityMode, onFidelityChange } from "../../lib/fidelitymode.js";
import { buildModeToggle, paintFleetOnly, paintModeNote } from "../../lib/modetoggle.js";
import { NOT_ASKED, STEPS } from "../../lib/deploysteps.js";
import { answerJson } from "../../lib/http/answer.js";

const VIEW_ID = "deploy-view";
const STATUS_KEY = "fleet";
const CONFIGURE = "configure";

const UNKNOWN =
  "This tab deployed nothing: a running fleet's baked values may differ. Build to be sure.";
const MATCHES = "Baked settings match the fleet this tab deployed.";
// Replaces MATCHES, not appended to it: a locked control cannot drift, so "matches" is vacuous,
// and `.deploy-said` shows ~2 lines before it scrolls — the way out has to be inside them.
const LOCKED =
  "Baked settings are locked while this tab's fleet is up; tear it down to change them.";
const REBUILD =
  "Rebuild needed: Build images, then Deploy fleet. Until then runs use the fleet's baked values, not these:";

// What the baked controls read when THIS tab last built or deployed. `null` means this
// tab deployed nothing — which is not the same as "nothing is deployed": S-129 lets a run
// address a fleet somebody else started, and the tab cannot know what that one was built
// with. Both cases are stated, neither is guessed.
let deployed: Record<string, string> | null = null;

// How many containers the last `up` or `status` counted, for the run readout to render on the
// ADOPT path (S-163). A run that brings its own fleet up reports a count; a run that addresses
// a fleet already listening does not — `queue::run` is handed a queue and never counts
// containers — so this is the only place the number exists. `null` follows `deployed`'s rule
// exactly: it means this tab has not measured, never that nothing is up.
let fleetCount: number | null = null;

let unsubscribe: (() => void) | null = null;

function el(tag: string, cls: string, text?: string): HTMLElement {
  const node = document.createElement(tag);
  node.className = cls;
  if (text !== undefined) node.textContent = text;
  return node;
}

function sayId(key: string): string {
  return `deploy-say-${key.replace(" ", "-")}`;
}

// One column per step: its name and button on the first line, then what it does, then the
// slot the server's own answer is written into. The BUTTON is appended second on purpose —
// the step is a two-column grid and CSS auto-placement follows DOM order, so this is what
// puts it beside the name instead of on a line of its own (S-144, 1440x793).
function stepRow(step: (typeof STEPS)[number]): HTMLElement {
  const row = el("li", "deploy-step");
  row.appendChild(el("span", "deploy-step-name", step.key));
  if (step.action) row.appendChild(actionButton(step.key, step.action));
  row.appendChild(el("p", "deploy-step-note", step.note));
  const said = el("p", "deploy-said", NOT_ASKED);
  said.id = sayId(step.key);
  row.appendChild(said);
  return row;
}

function actionButton(key: string, label: string): HTMLElement {
  const btn = document.createElement("button");
  btn.className = "apollo-btn apollo-btn-secondary deploy-act";
  btn.dataset.step = key;
  btn.textContent = label;
  return btn;
}

function say(key: string, text: string, failed = false): void {
  const node = document.getElementById(sayId(key));
  if (!node) return;
  node.textContent = text;
  node.classList.toggle("deploy-failed", failed);
}

// Every button, not only the pressed one: a build and a teardown at the same time
// is two bridges driving one cluster.
function busy(on: boolean): void {
  const view = document.getElementById(VIEW_ID);
  view
    ?.querySelectorAll<HTMLButtonElement>(".deploy-act")
    .forEach((b) => (b.disabled = on));
}

type Answer = { message: string; containers_up: number };

async function postVerb(verb: string): Promise<Answer> {
  // The two clocks are FacilitySpec fields: baked into the fleet this verb builds.
  const clocks = { time_factor: num("time_factor"), time_budget_secs: num("time_budget") };
  const body = JSON.stringify({ params: collectParams(), seed: readSeed(), verb, ...clocks });
  const res = await fetch("/api/deploy", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body,
  });
  return answerJson<Answer>(res);
}

async function runVerb(key: string, verb: string): Promise<void> {
  busy(true);
  say(key, "working…");
  try {
    const out = await postVerb(verb);
    say(key, `${out.message} [containers up: ${out.containers_up}]`);
    remember(verb, out.containers_up);
  } catch (e) {
    say(key, e instanceof Error ? e.message : String(e), true);
  } finally {
    busy(false);
    reportDrift();
  }
}

// Only build and up put a fleet on disk with baked values in it, and only down removes
// one. `status` answers a question and changes nothing, so it must not claim the page's
// current values are a running fleet's.
//
// The COUNT tracks the other two verbs, because those are the two with a count to have
// (`fidelity::deploy::describe`, pinned by `deploytests.rs`): `build` starts nothing and
// `down` ends everything, so taking 0 from either would read as a bring-up that failed
// rather than as news — and would say 0 while a fleet somebody else started is still up.
//
// And the header's own cell is STALED by those same two verbs (S-179). It holds the last
// `up`/`status` answer, and both of these make that answer a lie: `down` stops the fleet, and
// `build` changes what the containers would be. Measured on the live 13-container 2x5 fleet:
// `Check fleet` said "10 device containers up", `Tear down` then said "containers up: 0" with
// `docker info` agreeing — while the header still read 10.
// Reset to NOT_ASKED, never to a number: `down`'s own `containers_up: 0` is not evidence about
// what `status` would now answer, which is exactly why the count above comes from `up`/`status`
// alone. `fleetCount` deliberately survives a `build` — a build stops nothing, so an earlier
// count is still true, and only the *sentence* about the fleet has expired.
function remember(verb: string, containers: number): void {
  if (verb === "build" || verb === "up") deployed = readBaked();
  if (verb === "up" || verb === "status") fleetCount = containers;
  if (verb === "down") deployed = fleetCount = null;
  if (verb === "build" || verb === "down") say(STATUS_KEY, NOT_ASKED);
}

/** What the last `up`/`status` counted, or `null` if this tab has not asked (S-163). */
export function fleetContainers(): number | null {
  return fleetCount;
}

// The whole point of the ticket: a baked change offers a rebuild instead of looking like it
// took, under `configure` because that is the step it sends you back to. S-180 closes the
// controls instead — Cloud only (Local sweeps), on `deployed` so an ADOPTED fleet stays editable.
function reportDrift(): void {
  const locked = fidelityMode() === "cloud" && !!deployed;
  lockBaked(locked);
  if (!deployed) return say(CONFIGURE, UNKNOWN);
  const drifted = bakedDrift(deployed);
  if (!drifted.length) return say(CONFIGURE, locked ? LOCKED : MATCHES);
  say(CONFIGURE, `${REBUILD} ${driftText(deployed, drifted)}`, true);
}

// Only the three docker verbs have buttons here. RUN is the nav's Run button at cloud
// fidelity (S-144) — a second control for it was a second name for one action.
function onAction(e: Event): void {
  const key = (e.target as HTMLElement)?.dataset?.step;
  if (!key) return;
  if (key === STATUS_KEY) return void runVerb(key, "status");
  const step = STEPS.find((s) => s.key === key);
  if (step?.verb) void runVerb(key, step.verb);
}

// `status` is a question, not a step, so it sits in the header rather than in the
// lifecycle list — it changes nothing and can be asked at any point.
// No heading: the sheet is already titled Deploy, and an h2 saying it again is
// noise (user, 2026-09-03). The whole row is the fleet's, so Local hides it entirely
// rather than leaving an empty ruled strip.
function header(): HTMLElement {
  const head = el("div", "deploy-head");
  head.dataset.fleetOnly = "";
  const said = el("p", "deploy-said", NOT_ASKED);
  said.id = sayId(STATUS_KEY);
  head.appendChild(said);
  head.appendChild(actionButton(STATUS_KEY, "Check fleet"));
  return head;
}

// Takes only its host: RUN moved to the nav button, so this view no longer drives the
// sim and has no use for `state` or the canvas (S-144).
export function mountDeploy(main: HTMLElement): HTMLElement {
  // A fresh mount knows nothing: a reload does not inherit what a previous page deployed,
  // and claiming it did is exactly the silent-relaunch this view exists to prevent.
  deployed = fleetCount = null;
  const view = el("section", "deploy-view");
  view.id = VIEW_ID;
  // No `hidden` and no canvas juggling (S-144): the sheet owns showing this, and
  // the 2D lab stays drawn beside it the whole time you deploy.
  view.appendChild(header());
  view.appendChild(buildModeToggle());
  const list = el("ol", "deploy-steps");
  list.dataset.fleetOnly = "";
  STEPS.forEach((s) => list.appendChild(stepRow(s)));
  view.appendChild(list);
  // Logs left for its own pane (S-172): past `tear down` it sat at y=989 of a 793 px fold.
  view.addEventListener("click", onAction);
  main.appendChild(view);
  // Every baked value lives in the params store, the seed included (CLIENT_SEEDS), so one
  // subscription hears a drift whichever view made it. `reportDrift` sets the lock, which the
  // store also announces; the second pass finds the lock already set and announces nothing.
  // A remount (the tests mount one per case) replaces the subscription rather than adding one.
  unsubscribe?.();
  unsubscribe = onStoreChange(() => reportDrift());
  // `reportDrift` rides along so a mode switch repaints the lock and states `configure` (S-180).
  const repaint = (): void => (paintModeNote(), paintFleetOnly(view), reportDrift());
  repaint();
  onFidelityChange(repaint);
  return view;
}
