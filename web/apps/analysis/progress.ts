// The line a batch of runs shows while it works: a bar and "Ranking the rules: 12 of 29".
// Hidden when nothing is running, and announced politely to a screen reader as it moves.
import { el } from "../render/editor/dom.js";
import type { Progress } from "./client.js";

export interface ProgressLine {
  el: HTMLElement;
  show(p: Progress): void;
  hide(): void;
}

/** `what` names the work, as the start of the line: "Ranking the rules". */
export function progressLine(what: string): ProgressLine {
  const box = el("div", "run-progress");
  box.setAttribute("role", "status");
  box.setAttribute("aria-live", "polite");
  const bar = el("progress", "run-progress-bar");
  const text = el("span", "run-progress-text");
  box.append(bar, text);
  box.hidden = true;
  return {
    el: box,
    show(p) {
      box.hidden = p.done >= p.total;
      bar.max = Math.max(1, p.total);
      bar.value = p.done;
      text.textContent = `${what}: ${p.done} of ${p.total}`;
    },
    hide() {
      box.hidden = true;
    },
  };
}
