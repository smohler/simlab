// What All settings shows: a group (or everything), a search over each setting's label, its
// command-line name and its description, and optionally only the values changed from the
// command-line default. Pure, so the view (apps/render/settings/view.ts) only hides rows.
import { settingsIn } from "./registry.js";
import { GROUPS, type Group, type Setting } from "./types.js";

export interface SettingsFilter {
  group: Group | "all";
  /** As `normalizeQuery` leaves it; empty matches everything. */
  query: string;
  changedOnly: boolean;
}

/** The query as it is matched: case and surrounding space do not count. */
export function normalizeQuery(text: string): string {
  return text.trim().toLowerCase();
}

/** Whether a setting counts as changed: a fixed constant never does, whatever it holds. */
export function countsAsChanged(s: Setting, isChanged: (key: string) => boolean): boolean {
  return s.scope !== "fixed" && isChanged(s.key);
}

export function matchesFilter(s: Setting, f: SettingsFilter, isChanged: (key: string) => boolean): boolean {
  const hay = `${s.label} ${s.cli} ${s.desc}`.toLowerCase();
  return (f.group === "all" || s.group === f.group)
    && (!f.query || hay.includes(f.query))
    && (!f.changedOnly || countsAsChanged(s, isChanged));
}

/** The group index: Everything, then the eight groups, each with how many settings it holds. */
export function groupIndex(): { id: Group | "all"; name: string; count: number }[] {
  const groups = GROUPS.map((g) => ({ id: g, name: g as string, count: settingsIn(g).length }));
  return [{ id: "all", name: "Everything", count: groups.reduce((n, g) => n + g.count, 0) }, ...groups];
}
