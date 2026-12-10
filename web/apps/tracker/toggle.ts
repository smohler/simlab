// "Sample experiment": one experiment followed across the lab, in a column of its own and ringed on
// the canvas. Closed until asked for: the stage keeps the room (user, 2026-11-30). Never put
// anything else in that column, or it is hidden with it (a run's failure is runstatus.ts's).
const button = (): HTMLElement | null => document.getElementById("sample");

export function trackerOpen(): boolean {
  return document.body.classList.contains("tracker-open");
}

/** `onOpen` picks the experiment to follow. */
export function mountTracker(onOpen: () => void): void {
  button()?.addEventListener("click", () => {
    const open = document.body.classList.toggle("tracker-open");
    document.getElementById("tracker")!.hidden = !open;
    button()!.setAttribute("aria-expanded", String(open));
    button()!.classList.toggle("active", open);
    if (open) onOpen();
  });
}
