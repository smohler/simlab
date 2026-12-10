// Tooltip stamping. The TEXT no longer lives here — it comes from the central
// parameter reference in `lib/docs/params/`, keyed by the exact label text the tab
// builders render (`.cell-label` / `.dist-field-label` textContent). This file
// only does the DOM work: `data-tip` for the hover portal in `lib/tooltips.ts`,
// plus `data-doc` so the label links back to its section in the docs drawer.
//
// To edit or add a tooltip, edit the entry in `lib/docs/params/` — one record
// carries the hover line, the long-form docs body, the default and the range.
import { docByLabel } from "../../lib/docs/index.js";
import type { ParamDoc } from "../../lib/docs/index.js";

const LABEL_SELECTOR = ".cell-label, .dist-field-label";

// The link back into the docs drawer IS the label: `data-doc` on the label
// itself, which apps/docs picks up through one delegated document listener. No
// extra "?" node — the param cells are a column flex, so an appended element
// would land between the label and its input and every cell would need CSS
// surgery. `[data-doc]` gets the dotted underline in styles/docs.css instead.
function stamp(label: HTMLElement, doc: ParamDoc): void {
  label.setAttribute("data-tip", doc.tip);
  label.dataset.doc = doc.id;
}

/** Stamp the tip + docs link on every labelled control under `root`. */
export function applyTooltips(root: HTMLElement): void {
  root.querySelectorAll<HTMLElement>(LABEL_SELECTOR).forEach((lab) => {
    const doc = docByLabel((lab.textContent ?? "").trim());
    if (doc) stamp(lab, doc);
  });
}
