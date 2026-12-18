// Link breakage for the served book, and coverage against the Rust source that
// defines what must be documented. The scheduler names and distribution variants
// are PARSED out of the sim, so adding a scheduler in Rust fails here until it
// has an entry — that is the whole point of these two suites.
import { describe, it, expect } from "vitest";
import { readFileSync } from "fs";
import { resolve } from "path";
import {
  CHAPTERS,
  PARAM_DOCS,
  TOPICS,
  anchorId,
  chapterEntries,
  entryById,
  topicById,
} from "../../../lib/docs/index.js";
import { mountBook, mountToc } from "../../../apps/book/index.js";

function src(path: string): string {
  return readFileSync(resolve(__dirname, "../../../../crates", path), "utf8");
}

/** Every name in registry.rs's four dispatch tables — the 31 reachable names. */
function schedulerNames(): string[] {
  const table = src("engine/src/scheduler/registry.rs").split("/// Valid names")[0];
  return [...table.matchAll(/^\s*\("([a-z]+)", \|\| Box::new\(.*\)\),$/gm)].map((m) => m[1]);
}

/** Every DistributionType variant declared in distributions.rs. */
function distributionVariants(): string[] {
  const body = src("model/src/distributions.rs").split("pub enum DistributionType {")[1].split("}")[0];
  return [...body.matchAll(/^\s*([A-Z]\w+),$/gm)].map((m) => m[1].toLowerCase());
}

/** Declaration order of the untagged DistributionParams enum: Beta's fields contain Uniform's,
 * so Beta must be declared first or a beta distribution reads as a uniform one. The book no
 * longer explains this (it concerns the code, not the app), but the beta and uniform entries
 * describe two different shapes, which holds only while the order does. */
function paramsOrder(): string[] {
  const body = src("model/src/distributions.rs").split("pub enum DistributionParams {")[1].split("\n}")[0];
  return [...body.matchAll(/^\s*([A-Z]\w+) \{/gm)].map((m) => m[1].toLowerCase());
}

function mounted(mount: (root: HTMLElement) => void): HTMLElement {
  const root = document.createElement("div");
  mount(root);
  return root;
}

describe("combined registry", () => {
  const ids = [...PARAM_DOCS.map((d) => d.id), ...TOPICS.map((t) => t.id)];

  it("keeps one anchor namespace with no collisions", () => {
    const dupes = ids.filter((id, i) => ids.indexOf(id) !== i);
    expect(dupes, `ids used twice: ${dupes.join(", ")}`).toEqual([]);
  });

  it("resolves every see-also across BOTH registries", () => {
    const all = [...PARAM_DOCS, ...TOPICS];
    const broken = all.flatMap((d) =>
      (d.see ?? []).filter((id) => !entryById(id)).map((id) => `${d.id} -> ${id}`),
    );
    expect(broken, `dangling see-also: ${broken.join(", ")}`).toEqual([]);
  });

});

// Coverage against the sim. These are the tests that make the book a reference
// rather than a snapshot of what someone remembered to write down.
describe("sim coverage", () => {
  // Entries about the family as a whole rather than one scheduler. Everything
  // else in the schedulers chapter must be a name the registry can resolve.
  const CONCEPTS = ["sched-model", "sched-metadata", "sched-classes", "sched-preempt", "sched-capacity", "sched-collapse"];

  it("documents all 31 schedulers", () => {
    const names = schedulerNames();
    expect(names).toHaveLength(31);
    const missing = names.filter((n) => !topicById(`sched-${n}`));
    expect(missing, `undocumented schedulers: ${missing.join(", ")}`).toEqual([]);
  });

  it("documents no scheduler the sim does not have", () => {
    const names = schedulerNames();
    const stale = TOPICS.filter((t) => t.chapter === "schedulers")
      .map((t) => t.id)
      .filter((id) => !CONCEPTS.includes(id) && !names.includes(id.replace(/^sched-/, "")));
    expect(stale, `entries for unknown schedulers: ${stale.join(", ")}`).toEqual([]);
  });

  it("documents all 7 distribution variants", () => {
    const variants = distributionVariants();
    expect(variants).toHaveLength(7);
    const missing = variants.filter((v) => !topicById(`dist-${v}`));
    expect(missing, `undocumented variants: ${missing.join(", ")}`).toEqual([]);
  });

  it("declares Beta before Uniform in DistributionParams, so the beta entry's shapes reach the sim", () => {
    const order = paramsOrder();
    expect(order, "DistributionParams variants not found").toHaveLength(7);
    expect(order.indexOf("beta")).toBeLessThan(order.indexOf("uniform"));
  });
});

// The book is an application help document: it is read by people using the app, so it names
// no source file, module path or function, and shows no source location.
describe("written for people using the app", () => {
  const SOURCE = /\.(rs|ts|js)\b|crates\/|src\/|apps\/|lib\/|::|\w+\(\)|Results\.|serde|`/;
  const entries = CHAPTERS.flatMap((c) => chapterEntries(c.id));

  it("names no source file, path or function in any entry", () => {
    const leaks = entries
      .flatMap((e) => [e.title, e.facts ?? "", e.summary, ...e.body].map((t) => [e.id, t] as const))
      .filter(([, t]) => SOURCE.test(t))
      .map(([id, t]) => `${id}: ${t.match(SOURCE)![0]}`);
    expect(leaks, `source references: ${leaks.join(", ")}`).toEqual([]);
  });

  it("opens with the guide to the app, before the reference chapters", () => {
    const ids = CHAPTERS.map((c) => c.id);
    expect(ids.slice(0, 5)).toEqual(["start", "labview", "sheets", "compare", "more"]);
    for (const id of ids) expect(chapterEntries(id).length, `empty chapter ${id}`).toBeGreaterThan(0);
  });

  it("documents every view, sheet and panel of the app", () => {
    const want = [
      "guide-start", "guide-lab-layout", "guide-lab-sheet", "guide-import-lab", "guide-work-sheet",
      "guide-rules-sheet", "guide-deploy", "guide-logs", "guide-local-cloud", "guide-bench-grid",
      "guide-this-week", "guide-sample", "guide-playback", "guide-compare", "guide-settings",
      "guide-help", "guide-report", "guide-desktop",
    ];
    expect(want.filter((id) => !topicById(id))).toEqual([]);
  });
});

describe("book DOM", () => {
  it("renders a section for every entry of every chapter", () => {
    const root = mounted(mountBook);
    const all = CHAPTERS.flatMap((c) => chapterEntries(c.id));
    const missing = all.filter((e) => !root.querySelector(`#${anchorId(e.id)}`));
    expect(missing.map((e) => e.id), "entries with no section").toEqual([]);
  });

  it("resolves every see-also link to a section in the same page", () => {
    const root = mounted(mountBook);
    const dead = [...root.querySelectorAll<HTMLAnchorElement>(".doc-see-link")]
      .map((a) => a.getAttribute("href")!)
      .filter((href) => !root.querySelector(href));
    expect(dead, `see-also links with no target: ${dead.join(", ")}`).toEqual([]);
  });

  it("renders a table of contents whose links all land", () => {
    const toc = mounted(mountToc);
    const body = mounted(mountBook);
    const links = [...toc.querySelectorAll<HTMLAnchorElement>(".toc-link")];
    expect(links).toHaveLength(PARAM_DOCS.length + TOPICS.length);
    const dead = links.map((a) => a.getAttribute("href")!).filter((h) => !body.querySelector(h));
    expect(dead, `toc links with no target: ${dead.join(", ")}`).toEqual([]);
  });

});

it("docs.html carries the mount points and bundle, and the sim links to it", () => {
  const html = readFileSync(resolve(__dirname, "../../../docs.html"), "utf8");
  expect(html).toContain('id="book-toc"');
  expect(html).toContain('id="book-body"');
  expect(html).toContain('src="docs.js"');
  const index = readFileSync(resolve(__dirname, "../../../index.html"), "utf8");
  expect(index).toContain('href="./docs.html"');
});
