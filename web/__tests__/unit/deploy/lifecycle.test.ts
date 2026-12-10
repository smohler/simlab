// The Deploy view's fleet lifecycle (S-144) and its baked-vs-free marking (S-133).
import { describe, it, expect, beforeEach, afterEach, vi } from "vitest";
import { setLock, setValue } from "../../../lib/settings/store.js";
import { resetFidelityMode, setFidelityMode } from "../../../lib/fidelitymode.js";
import { mountView, press, replying, said, stubPanel } from "./harness.js";

const UP = JSON.stringify({ verb: "up", message: "fleet up in 12.0s", containers_up: 8, startup_secs: 12 });


beforeEach(() => {
  document.body.replaceChildren();
  resetFidelityMode();
  stubPanel();
});

afterEach(() => vi.unstubAllGlobals());

describe("mountDeploy", () => {
  // Only the three docker verbs get buttons, plus the header's status: configure is the
  // panel above, and RUN is the nav's own Run button at cloud fidelity (S-144).
  it("renders the five steps with buttons for the docker verbs only", () => {
    const view = mountView();
    const names = [...view.querySelectorAll(".deploy-step-name")].map((n) => n.textContent);
    expect(names).toEqual(["configure", "build", "deploy", "run", "tear down"]);
    const labels = [...view.querySelectorAll(".deploy-act")].map((b) => b.textContent);
    expect(labels).toEqual(["Check fleet", "Build images", "Deploy fleet", "Tear down"]);
  });

  // The fleet lifecycle is Cloud's; Local has nothing to build or tear down.
  it("hides every fleet step in Local and shows them in Cloud", () => {
    const view = mountView();
    const steps = view.querySelector<HTMLElement>(".deploy-steps")!;
    const note = view.querySelector<HTMLElement>(".deploy-local-note")!;
    expect([steps.hidden, note.hidden]).toEqual([true, false]);
    setFidelityMode("cloud");
    expect([steps.hidden, note.hidden]).toEqual([false, true]);
  });
});

describe("deploy actions", () => {
  beforeEach(() => setFidelityMode("cloud"));

  it("posts one verb to /api/deploy and reports the server's own answer", async () => {
    const fetch = replying(UP);
    mountView();
    press("Deploy fleet");
    await vi.waitFor(() => expect(said("deploy")).toContain("fleet up"));
    const [url, init] = fetch.mock.calls[0];
    expect(url).toBe("/api/deploy");
    expect(JSON.parse(init.body).verb).toBe("up");
    expect(said("deploy")).toContain("containers up: 8");
  });

  // The header's status button is not one of STEPS, and looking it up there is
  // what made it silently do nothing during development.
  it("asks for status from the header button", async () => {
    const fetch = replying(UP);
    mountView();
    press("Check fleet");
    await vi.waitFor(() => expect(said("fleet")).toContain("fleet up"));
    expect(JSON.parse(fetch.mock.calls[0][1].body).verb).toBe("status");
  });

  it("renders a failed verb as the failure it was", async () => {
    replying({ fail: "docker not found" });
    mountView();
    press("Build images");
    await vi.waitFor(() => expect(said("build")).toBe("docker not found"));
    expect(document.getElementById("deploy-say-build")!.classList).toContain("deploy-failed");
  });
});

// S-133. A device draws its failures from the FAIL_RATE it was BUILT with, so a baked
// change that reads as applied is a lie the panel tells for free.
describe("baked vs free", () => {
  async function deployed(): Promise<void> {
    replying(UP);
    mountView();
    press("Deploy fleet");
    await vi.waitFor(() => expect(said("configure")).toContain("match"));
  }

  // A lock is announced by the store too; the drift report must not answer its own lock.
  it("states the drift once per change, never for a lock alone", async () => {
    await deployed();
    setLock("lab", ["bpa_num"], "set by the lab");
    expect(said("configure")).toContain("match");
  });

  it("offers a rebuild naming the drift for a baked change, never for a free one", async () => {
    await deployed();
    setValue("b2b_time", 99);
    expect(said("configure")).toContain("match");
    setValue("fail_rate", 0.9);
    expect(said("configure")).toContain("Rebuild needed");
    expect(said("configure")).toContain("fail_rate 0.1 -> 0.9");
  });

  // The seed is baked (CLIENT_SEEDS: the devices' own failure draws). It sat in the nav,
  // outside the ribbon, and needed its own listener; in the store it is one more key.
  it("catches a changed seed, which is baked", async () => {
    await deployed();
    setValue("seed", 778);
    expect(said("configure")).toContain("seed 777 -> 778");
  });

  // `status` changes nothing, so it must not claim the panel's current values are the
  // running fleet's — and `down` leaves nothing to compare against.
  it("only build and up claim a deployment, and down drops the claim", async () => {
    replying(UP);
    mountView();
    press("Check fleet");
    await vi.waitFor(() => expect(said("fleet")).toContain("fleet up"));
    expect(said("configure")).toContain("deployed nothing");
    press("Build images");
    await vi.waitFor(() => expect(said("configure")).toContain("match"));
    press("Tear down");
    await vi.waitFor(() => expect(said("configure")).toContain("deployed nothing"));
  });
});
