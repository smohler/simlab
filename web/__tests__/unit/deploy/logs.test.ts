// The Logs tab (S-172): two named sources — the fleet's archive (`/api/logs`, S-107) and
// the host's own journal tail (`/api/console`, S-171).
import { describe, it, expect, beforeEach, afterEach, vi } from "vitest";
import { hideLogs, mountLogs } from "../../../apps/render/logs/index.js";
import { resetFidelityMode, setFidelityMode } from "../../../lib/fidelitymode.js";
import { replying, stubPanel } from "./harness.js";

const json = (b: unknown) => JSON.stringify(b);

// Settles the read: a macrotask runs after every promise the read chained, however many.
function press(): Promise<void> {
  document.querySelector<HTMLButtonElement>(".logs-act")!.click();
  return new Promise((done) => setTimeout(done, 0));
}

const pick = (key: string) =>
  document.querySelector<HTMLButtonElement>(`[data-source="${key}"]`)!.click();
const said = () => document.getElementById("logs-said")!.textContent ?? "";
const rows = () => [...document.querySelectorAll<HTMLElement>(".logs-row")];
const line = (service: string, text: string) =>
  ({ service, stamped: "2026-01-01T00:00:00Z", line: text });
const calls = () => (globalThis.fetch as ReturnType<typeof vi.fn>).mock.calls.map((c) => c[0]);

beforeEach(() => {
  resetFidelityMode();
  document.body.innerHTML = "";
  stubPanel();
  mountLogs(document.body);
});

// The tail is real `setInterval`, so a test that leaves it running polls into the next test.
afterEach(() => {
  hideLogs();
  vi.unstubAllGlobals();
});

describe("the source toggle", () => {
  // Switching to Local with the archive selected would leave a hidden source selected and its
  // action button live — a read whose own toggle is off screen.
  it("offers the cloud source only in Cloud, and falls back to the CLI when Cloud is left", () => {
    const cloud = document.querySelector<HTMLElement>('[data-source="cloud"]')!;
    expect(cloud.hidden).toBe(true);
    setFidelityMode("cloud");
    expect(cloud.hidden).toBe(false);
    pick("cloud");
    setFidelityMode("local");
    expect(document.querySelector('[data-source="cli"].active')).not.toBeNull();
  });

  // Two processes, one list: interleaved, a host line and a container line become
  // indistinguishable, which is the one thing two named sources exist to prevent.
  it("clears the rows and the status when the source changes", async () => {
    setFidelityMode("cloud");
    replying(json({ workflow: "simtile-greedy-777", lines: [line("device-1", "ready")] }));
    pick("cloud");
    await press();
    expect(rows()).toHaveLength(1);
    pick("cli");
    expect(rows()).toHaveLength(0);
    expect(said()).toBe("—");
  });
});

describe("the cloud source", () => {
  beforeEach(() => {
    setFidelityMode("cloud");
    pick("cloud");
  });

  // The workflow id must come from the server: it is spelled in the host and the guest
  // already, and a copy computed here is the one that drifts.
  it("posts to /api/logs and renders rows under the workflow id the server echoed", async () => {
    replying(json({ workflow: "simtile-edf-9", lines: [line("device-1", "ready")] }));
    await press();
    expect(calls()).toEqual(["/api/logs"]);
    expect(rows()[0].textContent).toContain("device-1");
    expect(rows()[0].textContent).toContain("ready");
    expect(said()).toContain("simtile-edf-9");
  });

  // An archive with nothing in it is a fact about that run, not a failure to read it.
  it("states an empty archive, and marks only a refusal failed", async () => {
    replying(json({ workflow: "simtile-greedy-777", lines: [] }), { fail: "nothing has been built" });
    await press();
    expect(said()).toContain("nothing was archived");
    expect(document.getElementById("logs-said")!.className).not.toContain("deploy-failed");
    await press();
    expect(said()).toContain("nothing has been built");
    expect(document.getElementById("logs-said")!.className).toContain("deploy-failed");
  });

  // 500 lines rendered, 600 reported: a truncation nobody mentions reads as a short run.
  it("keeps the tail of a long archive and says how long it was", async () => {
    const lines = Array.from({ length: 600 }, (_, i) => line("device-1", `l${i}`));
    replying(json({ workflow: "simtile-greedy-777", lines }));
    await press();
    expect(rows()).toHaveLength(500);
    expect(rows()[0].textContent).toContain("l100");
    expect(said()).toContain("600 line(s), showing the last 500");
  });
});

describe("the CLI source", () => {
  beforeEach(() => pick("cli"));

  // A tail that re-read from 0 would show every line again on every poll; one that appended
  // without advancing would double them. The cursor is what makes it a tail.
  it("advances the cursor so a second read appends instead of repeating", async () => {
    replying(json({ lines: ["one"], from: 0, next: 1 }), json({ lines: ["two"], from: 1, next: 2 }));
    await press();
    await press();
    expect(calls()).toEqual(["/api/console?since=0", "/api/console?since=1"]);
    expect(rows().map((r) => r.textContent)).toEqual(["hostone", "hosttwo"]);
  });

  // `from > since` is the server's bound admitting it discarded lines. Unsaid, the gap reads
  // as a quiet host rather than as a lost middle.
  it("reports the lines the server's bound dropped", async () => {
    replying(json({ lines: ["late"], from: 40, next: 41 }));
    await press();
    expect(said()).toContain("40 older line(s) dropped");
  });
});
