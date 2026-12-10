// The CLI log source (S-172): what the HOST process has printed. The other half of "I can view
// the CLI logs OR the cloud logs" (user, 2026-09-08), and the one that needs no fleet.
//
// GET /api/console (S-171) reads `crate::journal` out of the server's own memory, so unlike the
// archive it answers with `docker ps` empty, it answers for a local run, and it answers DURING a
// run — the fleet progress lines are written while the `POST /api/simulate` that produced them is
// still open. So this source TAILS while the archive does not. MEASURED 2026-09-09 against a live
// 25-device fleet: polled every 2 s across one cloud run, `next` grew 0 -> 2 -> 3 and the lines
// were the host's own `fleet: N visits done, ...`.
//
// A local run writes nothing here and that is not a fault: every journal writer is in the cloud
// and deprecation paths (`transport/progress`, `fidelity/*`, `parameters/serde`), so "this process
// has printed nothing yet" is the honest answer and is said in those words.
import { appendRows, say, type LogLine } from "./dom.js";
import type { Source } from "./source.js";
import { answerJson } from "../../../lib/http/answer.js";

interface Tail {
  lines: string[];
  /** Global index of `lines[0]`. Greater than the `since` asked for means the server's bound
   *  discarded `from - since` lines before this poll arrived. */
  from: number;
  /** Cursor for the next poll, and how many lines this process has ever written. */
  next: number;
}

/** Real milliseconds between polls, the same cadence and for the same reason as S-164's fleet
 *  watch (`live/index.ts`): the route reads numbers already in the server's memory — no
 *  container, no Postgres — so it is cheap enough to hold for hours. */
export const EVERY_MS = 1000;

const NOTE =
  "What the host has printed. Local runs print nothing here.";

let cursor = 0;
let dropped = 0;

/** `host`, on every row, because that is the attribution: these lines did not come from a
 *  container and a row that does not say so is indistinguishable from one that did. */
function asLines(t: Tail): LogLine[] {
  return t.lines.map((line) => ({ service: "host", stamped: "", line }));
}

function summary(): string {
  if (!cursor) return "host — this process has printed nothing yet";
  const cut = dropped ? `, ${dropped} older line(s) dropped by the server's bound` : "";
  return `host — ${cursor} line(s) so far${cut}`;
}

async function poll(): Promise<void> {
  const res = await fetch(`/api/console?since=${cursor}`);
  const t = await answerJson<Tail>(res);
  dropped += Math.max(0, t.from - cursor);
  cursor = t.next;
  appendRows(asLines(t));
  say(summary());
}

export const CONSOLE: Source = {
  key: "cli",
  label: "CLI logs",
  action: "Read now",
  note: NOTE,
  fleetOnly: false,
  live: true,
  load: poll,
  reset: () => {
    cursor = 0;
    dropped = 0;
  },
};
