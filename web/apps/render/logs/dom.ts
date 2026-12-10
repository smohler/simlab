// The DOM both log sources share (S-172). One row shape and one status line, so a host line
// and a container line are told apart by what the row SAYS it is rather than by which pane it
// happens to be in — that attribution is the whole point of having two sources.

export interface LogLine {
  service: string;
  stamped: string;
  line: string;
}

export const SAID_ID = "logs-said";
export const ROWS_ID = "logs-rows";

// A fleet's archive is unbounded and the DOM is not, and a live tail runs for as long as a
// run does. The TAIL is kept — the newest lines are the ones just produced — and how many
// were left out is stated, because a silent truncation reads as a short run.
export const MAX_ROWS = 500;

export function el(tag: string, cls: string, text?: string): HTMLElement {
  const node = document.createElement(tag);
  node.className = cls;
  if (text !== undefined) node.textContent = text;
  return node;
}

export function slot(tag: string, cls: string, id: string, text?: string): HTMLElement {
  const node = el(tag, cls, text);
  node.id = id;
  return node;
}

export function say(text: string, failed = false): void {
  const node = document.getElementById(SAID_ID);
  if (!node) return;
  node.textContent = text;
  node.classList.toggle("deploy-failed", failed);
}

// The container's own wall clock stays a string, as `logs::LogLine::stamped` keeps it: it is
// not sim time, and formatting the two alike invites comparing them. The host's journal has no
// clock at all, so those rows drop the column rather than fill it with an invented time —
// `.logs-row-nostamp` is what keeps the remaining two columns aligned.
function row(line: LogLine): HTMLElement {
  const item = el("li", line.stamped ? "logs-row" : "logs-row logs-row-nostamp");
  item.appendChild(el("span", "logs-service", line.service));
  if (line.stamped) item.appendChild(el("span", "logs-stamp", line.stamped));
  item.appendChild(el("span", "logs-line", line.line));
  return item;
}

export function clearRows(): void {
  const rows = document.getElementById(ROWS_ID);
  if (rows) rows.textContent = "";
}

// Appends, then drops from the FRONT past the bound: a tail that grows for an hour must not
// grow the DOM for an hour, and the newest lines are the ones worth keeping.
export function appendRows(lines: LogLine[]): void {
  const rows = document.getElementById(ROWS_ID);
  if (!rows) return;
  lines.forEach((l) => rows.appendChild(row(l)));
  while (rows.childElementCount > MAX_ROWS) rows.removeChild(rows.firstChild!);
}
