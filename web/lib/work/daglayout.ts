// One experiment's dependency graph laid out for drawing, from the engine's own graphs (WASM
// `sample_dags`, wasm/src/work.rs). Layered: a step's column is its depth (one past the
// deepest step it waits for), so everything a step waits for is to its left. Boxes stack
// centred in their column; each edge is a cubic curve from the right edge of a dependency to
// the left edge of its dependent. Pure numbers and strings — the page (apps/render/work/)
// turns them into SVG.
export interface DagStepJson {
  /** Capacity x duration ("Multi/Long"). Every step names one: each experiment's plan is drawn
   * at arrival (rebuild slice 4), so no class is left for the walk to pick. */
  class: string;
  samples: number[];
  deps: number[];
  /** The plan's figure, drawn at arrival; 0 is the instrument's own time. */
  minutes?: number;
}

export interface DagJson {
  samples: number;
  rounds: number;
  steps: DagStepJson[];
  /** The plates the plan discards after their last step. */
  trash?: number[];
}

export interface DagBox {
  x: number;
  y: number;
  /** The class's tone (`st`, `ss`, `sl`, `ms`, `ml`, `tr`). */
  tone: string;
  label: string;
  /** What the box is, said in words, for a tooltip. */
  title: string;
}

export interface DagDrawing {
  title: string;
  sub: string;
  aria: string;
  w: number;
  h: number;
  boxes: DagBox[];
  /** SVG path data, one per dependency. */
  edges: string[];
}

/** Box size (an icon and its label), column pitch and row pitch, in px. */
export const BOX = { w: 64, h: 24, cx: 92, ry: 32 } as const;

const TONES: Readonly<Record<string, string>> = {
  Storage: "st", "Single/Short": "ss", "Single/Long": "sl", "Multi/Short": "ms", "Multi/Long": "ml", Trash: "tr",
};

/** A class's tone. The engine names only storage, the four processing classes and trash, so any
 * other is refused by name rather than drawn in a colour that means nothing. */
export function toneOf(cls: string): string {
  const tone = TONES[cls];
  if (tone === undefined) throw new Error(`unknown instrument class "${cls}"`);
  return tone;
}

/** Each step's column: 0 for a step that waits for nothing. Deps point backwards. */
export function levels(steps: readonly DagStepJson[]): number[] {
  const lvl: number[] = [];
  steps.forEach((s, i) => (lvl[i] = s.deps.length ? 1 + Math.max(...s.deps.map((d) => lvl[d])) : 0));
  return lvl;
}

/** Step indices by column, in step order within each. */
export function columns(lvl: readonly number[]): number[][] {
  const cols: number[][] = [];
  lvl.forEach((l, i) => (cols[l] ??= []).push(i));
  return cols;
}

/** The plates a step takes: "all", else 1-based and joined ("1+3"). */
export function platesLabel(ps: readonly number[], samples: number): string {
  return ps.length === samples ? "all" : ps.map((p) => p + 1).join("+");
}

/** Rounds in one group of steps on the same class waiting on the same steps: a round deals
 * each plate to exactly one of its steps, so a plate that appears k times means k rounds. */
function roundsIn(steps: readonly DagStepJson[], group: number[]): number {
  const seen = new Map<number, number>();
  for (const i of group) for (const p of steps[i].samples) seen.set(p, (seen.get(p) ?? 0) + 1);
  return Math.max(1, ...seen.values());
}

/** The most rounds running side by side in one column: steps on a different class, or waiting
 * on different steps, are different rounds; within one such group, `roundsIn`. */
export function sideBySide(steps: readonly DagStepJson[], cols: readonly number[][]): number {
  const rounds = (col: number[]) => {
    const groups = new Map<string, number[]>();
    for (const i of col) {
      const key = `${steps[i].class}|${steps[i].deps.join(",")}`;
      groups.set(key, [...(groups.get(key) ?? []), i]);
    }
    return [...groups.values()].reduce((n, g) => n + roundsIn(steps, g), 0);
  };
  return Math.max(1, ...cols.map(rounds));
}

const WORDS = ["", "one", "two", "three", "four", "five", "six", "seven", "eight"];
const count = (n: number, one: string): string => `${n} ${one}${n === 1 ? "" : "s"}`;

function title(dag: DagJson, cols: number[][]): string {
  const base = `${count(dag.samples, "plate")}, ${count(dag.rounds, "round")}`;
  const k = sideBySide(dag.steps, cols);
  return k > 1 ? `${base}, ${WORDS[k] ?? k} run side by side` : base;
}

function boxTitle(s: DagStepJson, label: string): string {
  const plates = label === "all" ? "every plate" : `plate ${label}`;
  return `${s.class}, ${plates}`;
}

function edge(a: DagBox, b: DagBox): string {
  const [x1, y1, x2, y2] = [a.x + BOX.w, a.y + BOX.h / 2, b.x, b.y + BOX.h / 2];
  const mx = (x1 + x2) / 2;
  return `M${x1} ${y1} C${mx} ${y1} ${mx} ${y2} ${x2} ${y2}`;
}

export function layoutDag(dag: DagJson): DagDrawing {
  const cols = columns(levels(dag.steps));
  const widest = Math.max(...cols.map((c) => c.length));
  const h = widest * BOX.ry - (BOX.ry - BOX.h);
  const boxes: DagBox[] = [];
  cols.forEach((col, l) => col.forEach((i, k) => {
    const label = platesLabel(dag.steps[i].samples, dag.samples);
    const y = (h - col.length * BOX.ry + (BOX.ry - BOX.h)) / 2 + k * BOX.ry;
    boxes[i] = { x: l * BOX.cx, y, tone: toneOf(dag.steps[i].class), label, title: boxTitle(dag.steps[i], label) };
  }));
  const edges = dag.steps.flatMap((s, i) => s.deps.map((d) => edge(boxes[d], boxes[i])));
  const n = dag.steps.length;
  const at = widest === 1 ? "one at a time" : `up to ${widest} at once`;
  const sub = `${count(n, "step")}, ${at}`;
  return { title: title(dag, cols), sub, aria: `Experiment graph: ${sub}`, w: (cols.length - 1) * BOX.cx + BOX.w, h, boxes, edges };
}
