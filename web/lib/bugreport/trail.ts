// What the person did before the thing went wrong: a bounded list of button presses, control
// changes, server answers, errors and every moment a run left the screen. It is kept so a bug
// nobody has time to write up ("a series of clicks lost the simulation") still arrives with the
// clicks in it. Nothing leaves the page: a report is sent only by the person, who reads it first.
//
// Kept in sessionStorage, so a reload (often how a lost run is noticed) keeps the trail that led
// to it. Storage that refuses is not an error: the trail is then this page load's only.
export interface Entry {
  at: string;
  kind: "did" | "said" | "error";
  text: string;
}

/** Entries kept. */
export const KEEP = 80;
const LINE = 300;
const KEY = "simlab-trail";

function stored(): Entry[] {
  try {
    const read = JSON.parse(sessionStorage.getItem(KEY) ?? "[]");
    return Array.isArray(read) ? read.slice(-KEEP) : [];
  } catch {
    return [];
  }
}

let entries: Entry[] = stored();

function save(): void {
  try {
    sessionStorage.setItem(KEY, JSON.stringify(entries));
  } catch {
    // Private mode or a full quota: the in-memory trail still works.
  }
}

/** One line of the trail; a long one is cut, and says so. */
export function note(kind: Entry["kind"], text: string): void {
  const flat = text.replace(/\s+/g, " ").trim();
  const cut = flat.length > LINE ? `${flat.slice(0, LINE)}… (cut)` : flat;
  entries = [...entries, { at: new Date().toISOString().slice(11, 19), kind, text: cut }].slice(-KEEP);
  save();
}

/** The trail, oldest first. */
export function trail(): readonly Entry[] {
  return entries;
}

/** Test seam: an empty trail, in memory and in storage. */
export function resetTrail(): void {
  entries = [];
  save();
}
