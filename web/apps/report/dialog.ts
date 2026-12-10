// "Report a bug": a dialog over whatever view is on screen, which it leaves exactly as it is (a
// sheet would switch to the Lab view). It shows the report as it will be sent, then hands it to GitHub's own
// new-issue page in a browser, where nothing is filed until the person submits it there.
import { body, issueLink, sentBody, type Report } from "../../lib/bugreport/issue.js";
import { trail } from "../../lib/bugreport/trail.js";
import { facts } from "./facts.js";
import { isStatic } from "../../lib/staticmode.js";

const $ = <T extends HTMLElement>(id: string): T => document.getElementById(id) as T;
const HOST_WAIT_MS = 2000;

let held: Pick<Report, "facts" | "trail" | "host"> = { facts: [], trail: [], host: [] };

// The host may be the thing that is broken, so it gets a short while to answer and no more.
async function hostLines(): Promise<string[]> {
  try {
    const res = await fetch("/api/console", { signal: AbortSignal.timeout(HOST_WAIT_MS) });
    return res.ok ? (await res.json()).lines : [`(the host answered ${res.status})`];
  } catch {
    return ["(the host did not answer)"];
  }
}

function report(): Report {
  return { title: $<HTMLInputElement>("report-subject").value, said: $<HTMLTextAreaElement>("report-said").value, ...held };
}

// The preview is what the link carries, cut and redacted as it will be, open from the start:
// the person reads exactly what goes to a public page before opening it (issue #65).
function paint(): void {
  const link = issueLink(report());
  $("report-preview").textContent = sentBody(link);
  $<HTMLAnchorElement>("report-send").href = link;
}

// Snapshotted at opening, before anything about writing the report can change it.
async function openReport(): Promise<void> {
  // A static build has no host to ask (#76): its report has no host block.
  held = { facts: facts(), trail: [...trail()], host: isStatic() ? undefined : ["(reading…)"] };
  $("report-copied").textContent = "";
  paint();
  $<HTMLDialogElement>("report").showModal();
  if (!held.host) return;
  held.host = await hostLines();
  paint();
}

async function copy(): Promise<void> {
  const told = $("report-copied");
  try {
    await navigator.clipboard.writeText(body(report()));
    told.textContent = "Copied.";
  } catch {
    $<HTMLDetailsElement>("report-details").open = true;
    getSelection()?.selectAllChildren($("report-preview"));
    told.textContent = "Select and copy it below.";
  }
}

export function mountReport(): void {
  const dialog = $<HTMLDialogElement>("report");
  if (!dialog) return;
  $("report-open").addEventListener("click", () => void openReport());
  $("report-cancel").addEventListener("click", () => dialog.close());
  $("report-copy").addEventListener("click", () => void copy());
  dialog.addEventListener("input", paint);
  // Escape closes the dialog only: the page's own keys (a bench drill-in's "back") are not for it.
  dialog.addEventListener("keydown", (e) => e.stopPropagation());
}
