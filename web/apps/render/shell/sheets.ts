// Sheets: the Lab view's panels. One opens between the spec column and the lab, which then
// shrinks to a live preview beside it (body.sheet-open, shell.css), so you see the facility you
// are changing while you change it — the reason Deploy stayed beside the canvas in S-144.
//
// A sheet is registered once with its own pane, which is mounted for the page's lifetime and
// only shown or hidden: Deploy and Logs keep state (a fleet's answers, a log tail) that a
// re-render would lose. Any `data-sheet` button opens one, from any view. A sheet the build
// does not offer (Deploy and Logs in a static build, #76, or on a host with no checkout, #6) is
// still mounted, since its pane's parts are looked up by id, but its buttons are hidden and it
// never opens.
import { isStatic, setCheckout, sheetShown } from "../../../lib/staticmode.js";
import { answerJson } from "../../../lib/http/answer.js";
import { showView } from "./router.js";

export interface Sheet {
  id: string;
  title: string;
  pane: HTMLElement;
  /** Beside the title: a choice that shapes the whole sheet (the Lab sheet's Approximate/Exact). */
  lead?: HTMLElement[];
  /** Header buttons and links, beside Done. */
  actions?: HTMLElement[];
  /** The close button's word: Done, or Cancel for a sheet that changes nothing until it is
   * confirmed (Import a lab). */
  doneLabel?: string;
  onShow?: () => void;
  onHide?: () => void;
}

const sheets = new Map<string, Sheet>();
let open: string | null = null;

function paint(): void {
  const host = document.getElementById("sheet");
  if (!host) return;
  const sheet = open ? sheets.get(open)! : null;
  host.hidden = !sheet;
  document.body.classList.toggle("sheet-open", !!sheet);
  document.getElementById("sheet-title")!.textContent = sheet?.title ?? "";
  document.getElementById("sheet-lead")!.replaceChildren(...(sheet?.lead ?? []));
  document.getElementById("sheet-actions")!.replaceChildren(...(sheet?.actions ?? []));
  document.getElementById("sheet-done")!.textContent = sheet?.doneLabel ?? "Done";
  for (const s of sheets.values()) s.pane.hidden = s !== sheet;
  document.querySelectorAll<HTMLElement>(".spec[data-sheet]").forEach((b) => b.classList.toggle("on", b.dataset.sheet === open));
}

function change(next: string | null): void {
  if (next === open) return;
  if (open) sheets.get(open)!.onHide?.();
  open = next;
  paint();
  if (open) sheets.get(open)!.onShow?.();
}

/** Make a sheet available; its pane goes into the sheet body, hidden until opened. */
export function registerSheet(sheet: Sheet): void {
  sheet.pane.classList.add("sheet-pane");
  sheet.pane.hidden = true;
  document.getElementById("sheet-body")?.appendChild(sheet.pane);
  sheets.set(sheet.id, sheet);
  if (!sheetShown(sheet.id)) hideButtons(sheet.id);
}

function hideButtons(id: string): void {
  document.querySelectorAll<HTMLElement>(`[data-sheet="${id}"]`).forEach((b) => (b.hidden = true));
}

/** Withdraw every sheet no longer offered, closing it if it is open: Deploy and Logs once the
 *  host says it has no checkout to bring a fleet up from (#6). */
export function withdrawSheets(): void {
  for (const id of sheets.keys()) {
    if (sheetShown(id)) continue;
    hideButtons(id);
    if (open === id) change(null);
  }
}

/** Ask the server whether it has a checkout to bring a fleet up from (#6). An installed app's
 *  has none: Deploy and Logs go, as on the static page. A host that does not answer keeps them. */
export function askHost(): Promise<void> {
  if (isStatic()) return Promise.resolve();
  return Promise.resolve()
    .then(() => fetch("/api/host"))
    .then((res) => answerJson<{ checkout: boolean }>(res))
    .then((host) => (setCheckout(host.checkout), withdrawSheets()))
    .catch(() => undefined);
}

export function openSheet(id: string): void {
  if (!sheets.has(id) || !sheetShown(id)) return;
  showView("lab");
  change(id);
}

export function closeSheet(): void {
  change(null);
}

/** Wire every `data-sheet` button, present now or added later, and the Done button. */
export function mountSheets(): void {
  document.addEventListener("click", (e) => {
    const id = (e.target as HTMLElement | null)?.closest<HTMLElement>("[data-sheet]")?.dataset.sheet;
    if (id) openSheet(id);
  });
  document.getElementById("sheet-done")?.addEventListener("click", closeSheet);
  paint();
}
