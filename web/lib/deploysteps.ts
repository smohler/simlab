// The five lifecycle steps and their copy, moved out of `apps/render/deploy.ts` (S-179), which
// stood at 250 of its 250 lines with a one-line fix to land. Behaviour-preserving: the table is
// verbatim. It lives in `lib/` rather than beside its one consumer because `apps/render/` is at
// 16 files, the directory limit — the same reason `lib/baked.ts` holds the baked logic.
//
// This is data, not logic. Every decision about it stays in the tab: which steps get a button,
// what a verb means, what order they run in.
//
// `run` is deliberately NOT a verb: the four verbs are `fidelity::deploy::VERBS`, and running
// is /api/simulate at cloud fidelity. A fifth verb would be a second name for the run path the
// rest of the app already has.
export const STEPS = [
  {
    key: "configure",
    verb: null,
    action: null,
    note: "Set the Lab, Work and All settings. BAKED settings (amber names) are built into the containers; the rest take effect on the next run.",
  },
  {
    key: "build",
    verb: "build",
    action: "Build images",
    note: "Builds the images (minutes when cold); starts nothing.",
  },
  {
    key: "deploy",
    verb: "up",
    action: "Deploy fleet",
    note: "Starts the fleet and LEAVES IT UP for repeated runs.",
  },
  {
    key: "run",
    verb: null,
    action: null,
    note: "Press Run beside the lab: with Cloud selected it runs on the fleet and leaves it up.",
  },
  {
    key: "tear down",
    verb: "down",
    action: "Tear down",
    note: "Archives stamps and logs under target/fleet/archive, then stops the fleet.",
  },
] as const;

/** The `—` the header and every step's answer slot start in: "this tab has not asked". That is
 * not the same as "nothing is up" — S-129 lets a run address a fleet somebody else started, so
 * the tab can only ever report what it measured itself (S-179). */
export const NOT_ASKED = "—";
