// A bug report as GitHub takes it: a prefilled new-issue page the person reviews and submits
// under their own account. No token ships with the app and no server of ours is in between.
//
// A URL that long is refused, so the link carries as much as fits (`LINK_MAX`) by dropping the
// OLDEST lines first, and says how many it dropped; "Copy report" carries all of them.
import { redact } from "./redact.js";
import type { Entry } from "./trail.js";

/** The desktop window opens this page in the browser (crates/desktop/src/window.rs) and nothing else. */
export const NEW_ISSUE = "https://github.com/smohler/simlab/issues/new";
/** GitHub answers 414 somewhere above 8 000 characters of URL. */
export const LINK_MAX = 7500;

export interface Report {
  title: string;
  said: string;
  /** Label and value, e.g. what is running and what is on screen. */
  facts: [string, string][];
  trail: readonly Entry[];
  /** The host's own printed lines (`/api/console`); absent where there is no host (a static
   * build, #76), and then the report has no Host output block at all. */
  host?: readonly string[];
}

function block(title: string, lines: readonly string[], dropped: number): string {
  const cut = dropped ? [`(${dropped} older lines left out)`] : [];
  const text = [...cut, ...lines].join("\n").replaceAll("```", "'''");
  return `### ${title}\n\`\`\`text\n${text || "(nothing)"}\n\`\`\``;
}

function newest<T>(all: readonly T[], keep: number): readonly T[] {
  return keep >= all.length ? all : all.slice(all.length - keep);
}

/** The issue's text, with at most `keep` of the newest lines of each list. */
export function body(r: Report, keep = Infinity): string {
  const did = newest(r.trail, keep);
  const facts = r.facts.map(([k, v]) => `${k}: ${v}`);
  const parts = [
    block("State", facts, 0),
    block("What led to it (UTC, oldest first)", did.map((e) => `${e.at} ${e.kind.padEnd(5)} ${e.text}`), r.trail.length - did.length),
  ];
  if (r.host) {
    const host = newest(r.host, keep);
    parts.push(block("Host output", host, r.host.length - host.length));
  }
  return `### What happened\n${r.said.trim() || "(not described)"}\n\n${redact(parts.join("\n\n"))}`;
}

function link(title: string, text: string): string {
  return `${NEW_ISSUE}?${new URLSearchParams({ labels: "bug", title, body: text })}`;
}

// Cut by characters, not code units: half an emoji does not encode.
function cutToFit(title: string, text: string): string {
  const chars = [...text];
  let n = chars.length;
  while (n > 0 && link(title, chars.slice(0, n).join("") + CUT).length > LINK_MAX) n = Math.floor(n * 0.9);
  return link(title, chars.slice(0, n).join("") + CUT);
}

const CUT = "\n\n(cut to fit a link; paste the full report here)";

/** What `link` actually carries as the issue's body: what the person is shown before sending. */
export function sentBody(link: string): string {
  return new URL(link).searchParams.get("body") ?? "";
}

/** The prefilled new-issue link: the most of the report that fits. */
export function issueLink(r: Report): string {
  const title = [...(r.title.trim() || "Bug report")].slice(0, 120).join("");
  for (let keep = Math.max(r.trail.length, r.host?.length ?? 0); keep > 0; keep--) {
    const url = link(title, body(r, keep));
    if (url.length <= LINK_MAX) return url;
  }
  const bare = link(title, body(r, 0));
  return bare.length <= LINK_MAX ? bare : cutToFit(title, body(r, 0));
}
