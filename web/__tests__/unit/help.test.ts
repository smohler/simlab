// The Help view: its five approved topics, in order, each a file topic (rows of the file's text
// beside notes) or a list topic (named entries with a swatch tone); the examples it shows
// read cleanly; and a `data-help` button anywhere opens Help at that topic.
import { describe, it, expect, beforeEach } from "vitest";
import { HELP_TOPICS, helpTopic } from "../../lib/help/topics.js";
import { readParamsFile } from "../../lib/settings/paramsfile.js";
import { mountRouter } from "../../apps/render/shell/router.js";
import { mountHelp, showHelp } from "../../apps/render/shell/help.js";

const code = (id: string): string => helpTopic(id).rows!.map((r) => r.code).join("\n");

describe("the help topics", () => {
  it("are the five approved topics, in order", () => {
    expect(HELP_TOPICS.map((t) => [t.id, t.name])).toEqual([
      ["lab", "Lab file"], ["exp", "Experiment file"], ["params", "Settings file"],
      ["classes", "Instrument classes"], ["results", "Results"],
    ]);
    for (const t of HELP_TOPICS) expect(!!t.rows !== !!t.items, t.id).toBe(true);
  });

  it("falls back to the first topic for an id none has", () => {
    expect(helpTopic("nope").id).toBe("lab");
  });

  it("states every class as capacity x duration, never as a kind", () => {
    expect(helpTopic("classes").items!.map((i) => i.name)).toEqual(["Storage", "Single/Short", "Single/Long", "Multi/Short", "Multi/Long", "Trash"]);
    const kinds = helpTopic("exp").tables!.find((t) => t.title === "Step kinds")!.rows;
    expect(kinds.map((k) => k.name).slice(0, 6)).toEqual(["Storage", "Single/Short", "Single/Long", "Multi/Short", "Multi/Long", "Trash"]);
    expect(kinds.map((k) => k.name).join(" ")).not.toMatch(/liquid|incubate|measure/);
  });

  it("explains utilization, execution efficiency and balance as the geometric mean", () => {
    const items = helpTopic("results").items!;
    expect(items.map((i) => i.name)).toEqual(["Average experiment", "Waiting", "Rerouted", "Utilization", "Execution efficiency", "Balance"]);
    expect(items.find((i) => i.name === "Balance")!.text).toMatch(/^The geometric mean of the two above/);
  });

  it("shows an experiment file and a settings file that parse", () => {
    const exp = JSON.parse(code("exp"));
    expect(Object.keys(exp.experiments[0])).toEqual(["submit_time", "samples", "deadline", "steps"]);
    expect(exp.experiments[0].steps.map((s: { kind: string }) => s.kind)).toEqual(["Multi/Long", "Single/Long"]);
    expect(readParamsFile(code("params"))).toMatchObject({ ignored: [] });
  });

  it("keeps every lab-file instrument on one line, which is all TOML 1.0 allows", () => {
    const inline = code("lab").split("\n").filter((l) => l.includes("{ name"));
    expect(inline).toHaveLength(3);
    for (const l of inline) expect(l.trim(), l).toMatch(/^\{ name = .*\},?$/);
  });
});

describe("reference text", () => {
  it("is rows to look up, never a paragraph", () => {
    const rows = HELP_TOPICS.flatMap((t) => (t.tables ?? []).flatMap((x) => x.rows));
    for (const r of rows) expect(r.text.split(" ").length, r.name).toBeLessThanOrEqual(16);
    for (const n of HELP_TOPICS.flatMap((t) => t.notes)) expect(n.split(" ").length, n).toBeLessThanOrEqual(25);
  });
});

describe("the help view", () => {
  beforeEach(() => {
    document.body.innerHTML = `
      <button class="navb" data-go="help">Help</button>
      <div data-pane="help" hidden><div id="help-topics"></div><article id="help-main"></article></div>
      <div data-pane="settings"><button id="link" data-help="params">About params.json</button></div>`;
    mountRouter("settings");
  });

  it("lists the topics and opens one from a data-help link on another view", () => {
    mountHelp();
    expect([...document.querySelectorAll(".help-topic")].map((b) => b.textContent)).toHaveLength(5);
    document.getElementById("link")!.click();
    expect((document.querySelector('[data-pane="help"]') as HTMLElement).hidden).toBe(false);
    expect(document.querySelector("#help-main h1")!.textContent).toBe("Settings file");
    expect(document.querySelectorAll("#help-main .help-row")).toHaveLength(4);
    expect(document.querySelector(".help-topic.on")!.textContent).toBe("Settings file");
  });

  it("draws the classes with an icon per entry", () => {
    showHelp("classes");
    const icons = [...document.querySelectorAll("#help-main .class-icon")].map((s) => s.getAttribute("class"));
    expect(icons).toEqual(["st", "ss", "sl", "ms", "ml", "tr"].map((id) => `class-icon icon-${id}`));
    showHelp("results");
    expect(document.querySelectorAll("#help-main .swatch")).toHaveLength(6);
    expect(document.querySelectorAll("#help-main .class-icon")).toHaveLength(0);
  });
});
