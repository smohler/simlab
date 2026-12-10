// #82: what a crawler, a link preview or a browser without JavaScript gets from the two pages.
// Until JavaScript runs, index.html is its header and nothing else, so it has to carry a
// description, preview tags, its icons and a short static intro of its own.
import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { beforeAll, describe, expect, it } from "vitest";

const WEB = resolve(__dirname, "../../..");
const page = (name: string): Document =>
  new DOMParser().parseFromString(readFileSync(resolve(WEB, name), "utf8"), "text/html");
const meta = (doc: Document, key: string): string =>
  doc.querySelector(`meta[name="${key}"], meta[property="${key}"]`)?.getAttribute("content") ?? "";

describe("index.html", () => {
  let doc: Document;
  beforeAll(() => (doc = page("index.html")));

  it("describes itself to search engines and link previews", () => {
    expect(meta(doc, "description").length).toBeGreaterThan(50);
    for (const k of ["og:title", "og:description", "og:type", "og:url", "twitter:card", "twitter:title", "twitter:description"])
      expect(meta(doc, k), k).not.toBe("");
  });

  it("names a preview image by an absolute address that the page ships", () => {
    for (const k of ["og:image", "twitter:image"]) {
      const url = new URL(meta(doc, k));
      expect(url.protocol).toBe("https:");
      expect(existsSync(resolve(WEB, url.pathname.split("/").pop()!)), k).toBe(true);
    }
  });

  it("links an SVG icon and an apple-touch icon that exist", () => {
    const svg = doc.querySelector('link[rel="icon"][type="image/svg+xml"]')?.getAttribute("href");
    const touch = doc.querySelector('link[rel="apple-touch-icon"]')?.getAttribute("href");
    for (const href of [svg, touch]) {
      expect(href).toBeTruthy();
      expect(existsSync(resolve(WEB, href!)), href!).toBe(true);
    }
  });

  it("says it needs JavaScript when there is none", () => {
    expect(doc.querySelector("noscript")?.textContent ?? "").toMatch(/JavaScript/);
  });

  it("has a static intro where the Start view mounts, which says what simlab is", () => {
    const start = doc.getElementById("view-start")!;
    expect(start.querySelector("h1")?.textContent).toBe("simlab");
    expect(start.textContent ?? "").toMatch(/simulat/);
  });
});

describe("docs.html", () => {
  it("is titled like the app, and describes itself", () => {
    const doc = page("docs.html");
    expect(doc.title).toBe("simlab · reference");
    expect(meta(doc, "description").length).toBeGreaterThan(30);
  });
});
