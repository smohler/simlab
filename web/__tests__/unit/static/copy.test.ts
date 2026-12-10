// #80: the static build is read by visitors with no simlab server, no fleet and no desktop app,
// and usually no command line yet. Its docs say nothing about the first three, and every Help
// topic that names a simlab command links to where the command line is installed.
import { afterEach, describe, expect, it, vi } from "vitest";

const g = globalThis as { SIMLAB_STATIC?: string };
const SERVER_TALK = /\b(cloud|fleet|desktop|deploy\w*|logs|the (?:host|server))\b/i;

afterEach(() => {
  delete g.SIMLAB_STATIC;
  vi.resetModules();
});

async function book(kind: "static" | "served") {
  if (kind === "static") g.SIMLAB_STATIC = "1";
  const docs = await import("../../../lib/docs/index.js");
  const entries = docs.CHAPTERS.flatMap((c) => docs.chapterEntries(c.id));
  const text = [
    ...docs.CHAPTERS.map((c) => `${c.id}: ${c.blurb}`),
    ...entries.flatMap((e) => [e.title, e.facts ?? "", e.summary, ...e.body].map((t) => `${e.id}: ${t}`)),
  ];
  return text.filter((t) => SERVER_TALK.test(t));
}

describe("the book", () => {
  it("says nothing of the server, the fleet or the desktop app in a static build", async () => {
    expect((await book("served")).length).toBeGreaterThan(0);
    vi.resetModules();
    expect(await book("static")).toEqual([]);
  });
});

// #94: an entry that tells the reader to run simlab links to the install section in the static
// build, in the book and the drawer alike (one renderer), and the served page adds no link.
async function installLinks(kind: "static" | "served") {
  if (kind === "static") g.SIMLAB_STATIC = "1";
  const { CLI_INSTALL } = await import("../../../lib/staticmode.js");
  const docs = await import("../../../lib/docs/index.js");
  const { entrySection } = await import("../../../apps/docs/entry.js");
  const entries = docs.CHAPTERS.flatMap((c) => docs.chapterEntries(c.id));
  const naming = entries.filter((e) => /\bsimlab --?[a-z]|--[a-z]+[ =]\S/.test(e.body.join(" "))).map((e) => e.id);
  const linked = entries
    .filter((e) => entrySection(e).querySelector(`a[href="${CLI_INSTALL}"]`))
    .map((e) => e.id);
  return { naming, linked };
}

describe("the book's command-line mentions", () => {
  it("link to the install section in a static build", async () => {
    const { naming, linked } = await installLinks("static");
    expect(naming).toEqual(expect.arrayContaining(["guide-files", "lab", "experiments"]));
    expect(linked).toEqual(naming);
  });

  it("have no such link where the page is served with simlab", async () => {
    const { naming, linked } = await installLinks("served");
    expect(naming.length).toBeGreaterThan(0);
    expect(linked).toEqual([]);
  });
});

describe("Help", () => {
  it("links each topic naming a simlab command to the install section", async () => {
    g.SIMLAB_STATIC = "1";
    const { CLI_INSTALL } = await import("../../../lib/staticmode.js");
    const { HELP_TOPICS } = await import("../../../lib/help/topics.js");
    const { mountHelp, showHelp } = await import("../../../apps/render/shell/help.js");
    document.body.innerHTML = '<div id="help-topics"></div><div id="help-main"></div>';
    mountHelp();
    const naming = HELP_TOPICS.filter((t) => /\bsimlab -/.test([t.intro, ...t.notes].join(" ")));
    expect(naming.map((t) => t.id)).toEqual(["lab", "exp", "params"]);
    for (const t of HELP_TOPICS) {
      showHelp(t.id);
      const link = document.querySelector<HTMLAnchorElement>(`#help-main a[href="${CLI_INSTALL}"]`);
      expect(!!link, t.id).toBe(naming.includes(t));
    }
  });

  it("has no such link where the page is served with simlab", async () => {
    const { mountHelp, showHelp } = await import("../../../apps/render/shell/help.js");
    document.body.innerHTML = '<div id="help-topics"></div><div id="help-main"></div>';
    mountHelp();
    showHelp("lab");
    expect(document.querySelector("#help-main a")).toBeNull();
  });
});
