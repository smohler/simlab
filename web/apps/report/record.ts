// The recorder behind the trail (lib/bugreport/trail.ts): page-wide listeners, so no button has
// to know it exists, and one added later is recorded too. Capture phase, so a handler that stops
// the event or throws cannot hide the press that caused it.
//
// What is written: a pressed control's name, a chosen value of a select, slider, number or
// checkbox, each server answer (a poll only when it fails), uncaught errors. NOT what is typed in
// a text field, which may hold anything.
import { note } from "../../lib/bugreport/trail.js";

const PRESSABLE = "button, a[href], summary, [role=button], canvas";
const VALUED = new Set(["select-one", "range", "number", "checkbox", "radio"]);
const POLLS = ["/api/console", "/api/progress"];
const OWN = "#report, #report-open";

function name(e: Element): string {
  const said = e.getAttribute("aria-label") || e.textContent?.trim() || e.getAttribute("title") || e.id;
  return `${e.tagName.toLowerCase()} "${(said || "unnamed").slice(0, 60)}"`;
}

function where(): string {
  return `[${document.body.dataset.view ?? "?"}, ${document.body.dataset.fidelity ?? "?"}]`;
}

function onClick(ev: Event): void {
  const hit = (ev.target as Element | null)?.closest?.(PRESSABLE);
  if (hit && !hit.closest(OWN)) note("did", `press ${name(hit)} ${where()}`);
}

function onChange(ev: Event): void {
  const t = ev.target as HTMLInputElement | null;
  if (!t || !VALUED.has(t.type) || t.closest(OWN)) return;
  const value = t.type === "checkbox" ? String(t.checked) : t.value;
  note("did", `set ${t.id || t.name || t.getAttribute("aria-label") || t.type} = ${value} ${where()}`);
}

/** `/api/deploy` is named with its verb: which step it was is the whole question. */
export function requestName(url: string, init?: RequestInit): string {
  const method = init?.method ?? "GET";
  const verb = typeof init?.body === "string" && url.includes("/api/deploy") ? /"verb":"(\w+)"/.exec(init.body)?.[1] : null;
  return `${method} ${url.split("?")[0]}${verb ? ` ${verb}` : ""}`;
}

async function answered(what: string, res: Response, started: number, poll: boolean): Promise<void> {
  if (res.ok && poll) return;
  const took = `${((performance.now() - started) / 1000).toFixed(1)} s`;
  const why = res.ok ? "" : `: ${await res.clone().text().catch(() => "")}`;
  note(res.ok ? "said" : "error", `${what} -> ${res.status} in ${took}${why}`);
}

/** `fetch`, recorded: the same answer or the same rejection, whatever the recorder makes of it. */
export function recorded(real: typeof fetch): typeof fetch {
  return async (input, init) => {
    const url = input instanceof Request ? input.url : String(input);
    const what = requestName(url, init);
    const poll = POLLS.some((p) => url.includes(p));
    const started = performance.now();
    if (!poll) note("said", `${what} sent`);
    try {
      const res = await real(input, init);
      void answered(what, res, started, poll);
      return res;
    } catch (e) {
      note("error", `${what} got no answer: ${e}`);
      throw e;
    }
  };
}

function failure(e: unknown): string {
  return e instanceof Error ? `${e.message} ${e.stack ?? ""}` : String(e);
}

export function startRecording(): void {
  note("said", "page loaded");
  document.addEventListener("click", onClick, true);
  document.addEventListener("change", onChange, true);
  window.addEventListener("error", (e) => note("error", failure(e.error ?? e.message)));
  window.addEventListener("unhandledrejection", (e) => note("error", failure(e.reason)));
  window.fetch = recorded(window.fetch.bind(window));
}
