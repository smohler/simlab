// The CLOUD log source: a finished run's container output, on screen after the fleet is gone.
// S-107b's panel, MOVED here by S-172 and not rewritten — only its summary now names which
// process spoke, because it has a peer that looks like it.
//
// POST /api/logs (S-107a) is the one route that answers with nothing running — the bridge archives
// the fleet's logs under `target/fleet/archive/<workflow>/` at teardown, and that outlives the fleet. That is
// also why this source is `fleetOnly`: it is a question about a fleet that ran.
//
// It renders what came back and computes nothing. The workflow id is ECHOED by the server, never
// rebuilt here: `simtile-<scheduler>-<seed>` is already spelled in the host
// (`fidelity::workflow`) and again in the guest (`net/bridge`'s `input::workflow`), and a third
// copy in TypeScript is the one that would drift in silence — a wrong id reads as "this run
// logged nothing", which is indistinguishable from the truthful empty answer. MEASURED
// 2026-09-09: the archive held `simtile-greedy-4242` while a read for `simtile-greedy-42`
// answered 0 lines, and those are the same two shapes.
import { collectParams, readSeed } from "../state.js";
import { appendRows, clearRows, MAX_ROWS, say, type LogLine } from "./dom.js";
import type { Source } from "./source.js";
import { answerJson } from "../../../lib/http/answer.js";

interface LogsOutput {
  workflow: string;
  lines: LogLine[];
}

const NOTE =
  "What this rule and seed's fleet printed, archived under target/fleet/archive at teardown. Empty means nothing was archived.";

// Same request shape as /api/deploy and /api/simulate, minus the verb: the route takes a params
// blob and a seed, because scheduler + seed IS which run is being asked about.
async function fetchLogs(): Promise<LogsOutput> {
  const body = JSON.stringify({ params: collectParams(), seed: readSeed() });
  const res = await fetch("/api/logs", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body,
  });
  return answerJson<LogsOutput>(res);
}

function summary(out: LogsOutput, shown: number): string {
  const head = `containers — ${out.workflow}: ${out.lines.length} line(s)`;
  if (!out.lines.length) return `${head} — nothing was archived under that id`;
  return shown < out.lines.length ? `${head}, showing the last ${shown}` : head;
}

// Replaces rather than appends: this is one whole archive read, not a tail, so a second press
// must not show the same lines twice.
function render(out: LogsOutput): void {
  clearRows();
  const shown = out.lines.slice(-MAX_ROWS);
  appendRows(shown);
  say(summary(out, shown.length));
}

export const CLOUD: Source = {
  key: "cloud",
  label: "Cloud logs",
  action: "Show run logs",
  note: NOTE,
  fleetOnly: true,
  live: false,
  load: () => fetchLogs().then(render),
  reset: () => {},
};
