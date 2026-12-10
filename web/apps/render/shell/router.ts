// The app's five views — Start, Lab, Compare, All settings, Help — switched in place: one
// pane per view in index.html (`data-pane`), every way in a `data-go` button. No page loads,
// so the run on screen, the params store and a deployed fleet all survive a view switch.
//
// The URL hash is left alone on purpose: `#doc-<id>` already means "open the parameter
// reference at this entry" (apps/docs), and a second meaning for the hash would break it.
export const VIEWS = ["start", "lab", "compare", "settings", "help"] as const;
export type View = (typeof VIEWS)[number];

let current: View = "lab";

function paint(): void {
  document.body.dataset.view = current;
  document.querySelectorAll<HTMLElement>("[data-pane]").forEach((p) => (p.hidden = p.dataset.pane !== current));
  document.querySelectorAll<HTMLElement>(".navb[data-go]").forEach((b) => {
    const on = b.dataset.go === current;
    b.classList.toggle("on", on);
    if (on) b.setAttribute("aria-current", "page");
    else b.removeAttribute("aria-current");
  });
  document.querySelectorAll<HTMLElement>("[data-lab-only]").forEach((e) => (e.hidden = current !== "lab"));
}

const shown: ((v: View) => void)[] = [];

export function showView(next: View): void {
  current = next;
  paint();
  for (const fn of shown) fn(current);
}

/** Hear each view switch; a view that computes when it is looked at (Compare) starts here. */
export function onViewShown(fn: (v: View) => void): void {
  shown.push(fn);
}

/** Wire every `data-go` button, present now or added later, and paint the first view. */
export function mountRouter(first: View = "lab"): void {
  document.addEventListener("click", (e) => {
    const go = (e.target as HTMLElement | null)?.closest<HTMLElement>("[data-go]")?.dataset.go;
    if (go && (VIEWS as readonly string[]).includes(go)) showView(go as View);
  });
  current = first;
  paint();
}
