// #79: a host with no simlab server (a static host, a proxy) answers /api/* with a whole HTML
// page. Deploy and both Logs sources say the status, as a run's failure already did; only a
// route's own plain-text refusal is shown as its words.
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { hideLogs, mountLogs } from "../../../apps/render/logs/index.js";
import { resetFidelityMode, setFidelityMode } from "../../../lib/fidelitymode.js";
import { mountView, press, said, stubPanel } from "./harness.js";

const PAGE = "<!DOCTYPE html><html><body><h1>404</h1><p>There isn't a page here.</p></body></html>";
const STATUS = "the server answered 404 Not Found";

beforeEach(() => {
  resetFidelityMode();
  document.body.innerHTML = "";
  stubPanel();
  vi.stubGlobal("fetch", vi.fn(async () =>
    new Response(PAGE, { status: 404, statusText: "Not Found", headers: { "content-type": "text/html" } })));
});

afterEach(() => {
  hideLogs();
  vi.unstubAllGlobals();
});

const logsSaid = () => document.getElementById("logs-said")!.textContent ?? "";
const read = () => document.querySelector<HTMLButtonElement>(".logs-act")!.click();

it("a deploy step says the status, not the page", async () => {
  mountView();
  press("Build images");
  await vi.waitFor(() => expect(said("build")).toBe(STATUS));
});

it("the host's log says the status, not the page", async () => {
  mountLogs(document.body);
  read();
  await vi.waitFor(() => expect(logsSaid()).toBe(STATUS));
});

it("the fleet's archived log says the status, not the page", async () => {
  mountLogs(document.body);
  setFidelityMode("cloud");
  document.querySelector<HTMLButtonElement>('[data-source="cloud"]')!.click();
  read();
  await vi.waitFor(() => expect(logsSaid()).toBe(STATUS));
});

it("a host that answers 200 with its page says so, not a JSON syntax error", async () => {
  vi.stubGlobal("fetch", vi.fn(async () =>
    new Response(PAGE, { status: 200, statusText: "OK", headers: { "content-type": "text/html" } })));
  mountView();
  press("Build images");
  await vi.waitFor(() => expect(said("build")).toBe("the server answered 200 OK with no JSON"));
});
