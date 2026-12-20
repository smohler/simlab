// The bench overview: the Lab view's 2D facility past `DETAIL_MAX_BENCHES` benches (layout.ts).
// "this UI really only makes sense for a 5 bench lab. what about 20 benches huh" (user,
// 2026-11-29). So a big lab is a grid of compact tiles, one per bench, its name above it and one
// mark per instrument inside it, its class's icon (lib/icons.ts), drawn by its state right now
// (lib/benchstate.ts): hollow idle, solid busy, solid with a plate at its corner when plates
// queue, dark and struck through when down. No path
// history (across fifty benches it was a felt of lines), only the carries under way (transitlayer.ts).
//
// The tiles are DOM, laid over the canvas (`#bench-grid` inside `#stage`), so the grid wraps and
// stretches with CSS (benches.css), every tile is a focusable button, and the canvas keeps only
// the hourly chart directly below them. The grid fills the stage above that series: its
// rows stretch to take the height, and `fit` picks the largest tile size at which every bench
// fits without scrolling — five benches get big tiles, fifty get the smallest size that still
// fits, and the grid scrolls only when even the smallest does not. Clicking a tile DRILLS IN: the canvas draws that one bench
// as it draws a small lab, plates and paths included, and the instrument editor works there as
// it does everywhere. "All benches", or Escape, goes back.
import type { NodeTraits, SimOutput } from "../../../lib/types.js";
import { nodeStates, type NodeState } from "../../../lib/benchstate.js";
import { instrumentNames, type ClassId } from "../../../lib/labsheet/classes.js";
import { classIdOf } from "../../../lib/icons.js";
import { nodeIdOf } from "../../../lib/labmodel.js";
import { cellOf, countIn, tileGroups, type TileGroup } from "../../../lib/labsheet/cells.js";
import { facilityMode, type FacilityMode } from "../layout.js";
import { benchName } from "../views.js";
import type { RenderState } from "../state.js";
import { hideTransit, marksMoved, paintTransit } from "../stage/transitlayer.js";
import { fleet, watching } from "../live/index.js";
import { classIcon, ICON_TONE } from "../widgets/classicon.js";
import { currentLab, selection } from "../editor/store.js";

// Spelled out, so every rule in benches.css is findable by its name.
const STATE: Readonly<Record<NodeState, string>> = { idle: "mark-idle", busy: "mark-busy", queued: "mark-queued", waiting: "mark-wait", down: "mark-down" };
/** Storage first and trash last, the order a plate meets them. */
const ORDER: ClassId[] = ["st", "ss", "ms", "ml", "sl", "tr"];

/** The tile sizes, largest first (benches.css `grid-size-*`). Spelled out, as KIND is. */
const SIZES = ["grid-size-0", "grid-size-1", "grid-size-2", "grid-size-3", "grid-size-4"];

interface Mark {
  el: HTMLElement;
  kind: string;
}

interface Tile {
  button: HTMLButtonElement;
  name: string;
  marks: Map<number, Mark>;
  said: string;
}

let graph: SimOutput["graph"] | null = null;
let tiles: Tile[] = [];
let shown: NodeState[] = [];
let picked: number | null = null;
let onFocus: (bench: number | null) => void = () => {};

const byId = (id: string): HTMLElement | null => document.getElementById(id);

function markFor(node: number, t: NodeTraits, name: string): Mark {
  const el = document.createElement("span");
  const id = classIdOf(t);
  const kind = ICON_TONE[id];
  el.className = `mark ${kind} ${STATE.idle}`;
  el.dataset.node = String(node);
  el.title = name;
  el.appendChild(classIcon(id));
  return { el, kind };
}

function tileFor(data: SimOutput, bench: number): Tile {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "bench-tile";
  button.dataset.bench = String(bench);
  const name = benchName(data, bench);
  const label = document.createElement("span");
  label.className = "tile-name";
  label.textContent = name;
  const row = document.createElement("span");
  row.className = "tile-marks";
  const nodes = data.graph.nodes.filter((n) => n.bench === bench);
  nodes.sort((a, b) => ORDER.indexOf(classIdOf(a.traits)) - ORDER.indexOf(classIdOf(b.traits)) || a.id - b.id);
  const names = instrumentNames(data.graph);
  const marks = new Map(nodes.map((n) => [n.id, markFor(n.id, n.traits, names.get(n.id)!)]));
  row.append(...[...marks.values()].map((m) => m.el));
  button.append(label, row);
  button.addEventListener("click", () => onFocus(bench));
  return { button, name, marks, said: "" };
}

/** A bench's tile, or one copy of a workcell zone: its benches' tiles together under "cell 2 of 3". */
function groupFor(g: TileGroup): HTMLElement {
  if (!g.cell) return tiles[g.benches[0]].button;
  const box = document.createElement("div");
  box.className = "cell-copy";
  box.setAttribute("role", "group");
  const label = document.createElement("span");
  label.className = "copy-label";
  label.textContent = `${g.cell.zone} ${g.cell.copy} of ${g.cell.of}`;
  box.setAttribute("aria-label", label.textContent);
  const row = document.createElement("div");
  row.className = "cell-benches";
  row.append(...g.benches.map((b) => tiles[b].button));
  box.append(label, row);
  return box;
}

function build(grid: HTMLElement, data: SimOutput, count: number): void {
  graph = data.graph;
  tiles = [...Array(count).keys()].map((b) => tileFor(data, b));
  shown = [];
  grid.replaceChildren(...tileGroups(data.graph, count).map(groupFor));
  fit(grid);
}

/** The largest size at which every tile fits without scrolling, else the smallest, which scrolls.
 * The browser measures, so no breakpoint guesses a stage height. A grid with no height (the Lab
 * view hidden) is left alone: the ResizeObserver in mountBenchGrid fits it once it has one. */
function fit(grid: HTMLElement): void {
  if (grid.hidden || grid.clientHeight === 0) return;
  marksMoved();
  for (const size of SIZES) {
    grid.className = `bench-grid ${size}`;
    if (grid.scrollHeight <= grid.clientHeight + 1) return;
  }
}

/** "Bench 7: 2 busy, 1 queueing, 1 down. Open this bench." Rewritten only when it changes. */
function sayTile(tile: Tile, states: NodeState[]): void {
  const n = (s: NodeState): number => [...tile.marks.keys()].filter((id) => states[id] === s).length;
  const parts = [`${n("busy")} busy`, `${n("waiting") + n("queued")} queueing`, `${n("idle")} idle`];
  if (n("down")) parts.push(`${n("down")} down`);
  const said = `${tile.name}: ${parts.join(", ")}. Open this bench.`;
  if (said !== tile.said) tile.button.setAttribute("aria-label", (tile.said = said));
}

function selectedNode(): number | null {
  const ref = selection();
  const lab = ref && currentLab();
  return ref && lab ? nodeIdOf(lab, ref) : null;
}

function paintMarks(states: NodeState[]): void {
  const sel = selectedNode();
  for (const tile of tiles) {
    for (const [id, m] of tile.marks) {
      if (shown[id] !== states[id]) m.el.className = `mark ${m.kind} ${STATE[states[id]]}`;
      m.el.classList.toggle("mark-sel", id === sel);
    }
    sayTile(tile, states);
  }
  shown = states;
}

function liveBusy(): number[] {
  const f = watching() ? fleet() : null;
  return f ? f.active.map((op) => op.node) : [];
}

function paintOverview(state: RenderState, grid: HTMLElement): void {
  const data = state.simData!;
  const count = Math.max(0, ...data.graph.nodes.map((n) => n.bench + 1));
  if (data.graph !== graph || tiles.length !== count) build(grid, data, count);
  const r = data.results;
  paintMarks(nodeStates(data.graph.nodes.length, r.experiments, r.failures, state.simTime, liveBusy()));
  paintTransit(grid, data, state.simTime, state.speed);
}

/** What the 2D view is showing now, or null when it is not (a Gantt, or no run). */
function currentMode(state: RenderState): FacilityMode | null {
  return state.viewMode === "2d" && state.simData ? facilityMode(state.simData.graph, state.focus) : null;
}

function paintChrome(state: RenderState, mode: FacilityMode | null): void {
  byId("bench-crumb")!.hidden = mode !== "bench";
  const key = byId("stage-key");
  if (key) key.hidden = mode !== "overview";
  const hint = byId("stage-hint");
  if (hint) hint.textContent = mode === "overview" ? "Click a bench." : "Click an instrument.";
  if (mode === "bench") byId("bench-name")!.textContent = benchName(state.simData!, state.focus!);
  paintCell(mode === "bench" ? state : null);
}

let cellSaid: [SimOutput | null, number | null] = [null, null];

/** On a copy of a workcell drilled into: which copy, and how many experiments ran in it. */
function paintCell(state: RenderState | null): void {
  const line = byId("bench-cell");
  const data = state?.simData ?? null;
  const focus = state?.focus ?? null;
  if (!line || (cellSaid[0] === data && cellSaid[1] === focus)) return;
  cellSaid = [data, focus];
  const cell = data && focus !== null ? cellOf(data.graph, focus) : null;
  line.hidden = !cell;
  if (!cell) return;
  const n = countIn(data!.results.experiments, data!.graph, cell);
  line.textContent = `${cell.zone} ${cell.copy} of ${cell.of} · ${n} experiment${n === 1 ? "" : "s"}`;
}

/** Each frame: show the tiles, the drill-in's back control, or neither, and repaint the marks. */
export function paintBenches(state: RenderState): void {
  const grid = byId("bench-grid");
  if (!grid) return;
  const mode = currentMode(state);
  // A run that no longer has the bench drilled into (fewer benches, or few enough to draw them
  // all) drops it, so a later run with that bench again does not reopen it unasked.
  if ((mode === "all" || mode === "overview") && state.focus != null) state.focus = null;
  grid.hidden = mode !== "overview";
  paintChrome(state, mode);
  if (mode !== "overview") return hideTransit();
  paintOverview(state, grid);
  // Back from a drill-in, by keyboard or not: focus lands on the tile that was opened.
  if (picked !== null) tiles[picked]?.button.focus();
  picked = null;
}

function typing(t: EventTarget | null): boolean {
  return t instanceof HTMLElement && (t.isContentEditable || ["INPUT", "SELECT", "TEXTAREA"].includes(t.tagName));
}

/** `focus` is called with the bench to drill into, or null to go back to the overview. */
export function mountBenchGrid(state: RenderState, focus: (bench: number | null) => void): void {
  const back = (): void => {
    picked = state.focus ?? null;
    focus(null);
  };
  onFocus = focus;
  document.querySelectorAll(".mark-key").forEach((m) => m.appendChild(classIcon("st")));
  byId("bench-back")?.addEventListener("click", back);
  // The grid's own box is the stage less the series band, so it resizes with the window, a sheet
  // opening beside it, and a view switch or a back from a drill-in that first gives it a size.
  const grid = byId("bench-grid");
  grid?.addEventListener("scroll", marksMoved);
  if (grid && typeof ResizeObserver !== "undefined") new ResizeObserver(() => fit(grid)).observe(grid);
  document.addEventListener("keydown", (e) => {
    if (e.key !== "Escape" || e.defaultPrevented || typing(e.target)) return;
    if (currentMode(state) === "bench" && document.body.dataset.view === "lab") back();
  });
}
