// Link breakage in the DOM: every path from a control to its documentation, and
// back. If a label is renamed, a tab drops a control, or a doc entry is deleted,
// one of these fails instead of the app quietly serving a dead "?" link.
import { describe, it, expect } from "vitest";
import { readFileSync } from "fs";
import { resolve } from "path";
import { anchorId, docByLabel } from "../../../lib/docs/index.js";
import { mountDocs, openDocs } from "../../../apps/docs/index.js";
import { applyTooltips } from "../../../apps/render/descriptions.js";
import { mountRows } from "../../../apps/render/settings/rows.js";
import { SETTINGS } from "../../../lib/settings/registry.js";
import { resetStore } from "../../../lib/settings/store.js";

function mountedDocs(): HTMLElement {
  const root = document.createElement("div");
  mountDocs(root);
  return root;
}

// Every setting row's name is its label; the reference links from there.
function settingLabels(): HTMLElement[] {
  resetStore();
  const root = document.createElement("div");
  mountRows(root, SETTINGS);
  return [...root.querySelectorAll<HTMLElement>(".set-label")];
}

// index.html's own labelled controls (the stage bar's Speed) that no settings row renders.
function staticNavLabels(): string[] {
  const html = readFileSync(resolve(__dirname, "../../../index.html"), "utf8");
  return [...html.matchAll(/class="cell-label"[^>]*>([^<]+)</g)].map((m) => m[1].trim());
}

describe("control -> docs links", () => {
  it("gives every setting a tip and a docs link", () => {
    const bad = settingLabels()
      .filter((l) => !l.hasAttribute("data-tip") || !l.dataset.doc)
      .map((l) => l.textContent);
    expect(bad, `settings without tip/docs link: ${bad.join(", ")}`).toEqual([]);
  });

  it("points every stamped link at a section the docs panel renders", () => {
    const docs = mountedDocs();
    const dead = settingLabels()
      .filter((l) => l.dataset.doc)
      .map((l) => l.dataset.doc!)
      .filter((id) => !docs.querySelector(`#${anchorId(id)}`));
    expect(dead, `settings linking nowhere: ${dead.join(", ")}`).toEqual([]);
  });

  it("documents the static nav controls in index.html too", () => {
    const undocumented = staticNavLabels().filter((t) => !docByLabel(t));
    expect(undocumented, `nav labels with no entry: ${undocumented.join(", ")}`).toEqual([]);
  });

  it("is idempotent — re-running keeps the label text as the lookup key", () => {
    const root = document.createElement("div");
    root.innerHTML = `<div class="control-cell"><label class="cell-label">BENCHES</label></div>`;
    applyTooltips(root);
    applyTooltips(root);
    const lab = root.querySelector<HTMLElement>(".cell-label")!;
    expect(lab.textContent).toBe("BENCHES");
    expect(lab.dataset.doc).toBe("bpa-num");
  });
});

it("opening the drawer unhides it and marks the requested entry", () => {
  document.body.innerHTML = `<aside id="docs-panel" hidden><div id="docs-body"></div></aside>`;
  const body = document.getElementById("docs-body")!;
  mountDocs(body);
  openDocs("dist-balance");
  expect(document.getElementById("docs-panel")!.hidden).toBe(false);
  expect(body.querySelector("#doc-dist-balance")!.className).toContain("doc-entry-target");
});
