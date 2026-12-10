// S-180: while THIS tab has a cloud fleet up, the baked controls are closed, not merely
// marked. S-133 gave them a warning colour and after-the-fact drift text, which still
// presented an edit as if something could take it — and nothing can: the value is container
// environment, a device draws from what it was BUILT with (S-133b), and a run against a
// fleet of the wrong shape is REFUSED rather than relaunched (S-167).
//
// Three of these pin the ways it could be wrong rather than the feature: Local must stay
// editable (it is the mode that sweeps), the ADOPT path must stay editable (matching the
// panel to a fleet started elsewhere is the only way to run against one), and a locked
// control must still reach `collectParams`.
import { describe, it, expect, beforeEach, afterEach, vi } from "vitest";
import { collectParams } from "../../../apps/render/state.js";
import { BAKED_KEYS } from "../../../lib/baked.js";
import { lockReason } from "../../../lib/settings/store.js";
import { resetFidelityMode, setFidelityMode } from "../../../lib/fidelitymode.js";
import { mountView, press, replying, said, stubPanel } from "./harness.js";

const UP = JSON.stringify({ verb: "up", message: "fleet up in 12.0s", containers_up: 10 });

// The lock is the store's (every view showing a baked setting disables it from there).
function lockedKeys(): string[] {
  return BAKED_KEYS.filter((k) => lockReason(k) !== null);
}

// Asserted at its size: `toEqual([])` against an empty list would pass for a lock that never ran.
function allBaked(): string[] {
  expect(BAKED_KEYS.length, "no baked setting at all — the registry, not the lock, is broken").toBe(12);
  return [...BAKED_KEYS];
}

async function deploy(label = "Deploy fleet", cell = "deploy"): Promise<void> {
  replying(UP);
  mountView();
  press(label);
  await vi.waitFor(() => expect(said(cell)).toContain("fleet up"));
}

beforeEach(() => {
  document.body.replaceChildren();
  resetFidelityMode();
  stubPanel();
});

afterEach(() => vi.unstubAllGlobals());

describe("baked controls while a cloud fleet is up", () => {
  it("lock once this tab deploys, cell included, and free on tear down", async () => {
    setFidelityMode("cloud");
    await deploy();
    expect(lockedKeys()).toEqual(allBaked());
    expect(lockReason("b2b_time")).toBeNull();

    press("Tear down");
    await vi.waitFor(() => expect(said("configure")).toContain("deployed nothing"));
    expect(lockedKeys()).toEqual([]);
  });

  // A lock closes the setting to edits, not to reads: a locked lab still describes the fleet
  // it is locked to. If this fails, a cloud run would post a facility of zeros and be refused.
  it("still report their values to collectParams", async () => {
    setFidelityMode("cloud");
    await deploy();
    const params = collectParams();
    expect(params.fail_rate).toBe(0.1);
    expect(params.bpa_num).toBe(2);
    expect(params.ipb_num).toBe(4);
    expect(params.storage_capacity).toBe(10);
  });
});

describe("what must stay editable", () => {
  it("never locks in Local, which is the mode that sweeps", async () => {
    await deploy();
    expect(lockedKeys()).toEqual([]);
  });

  it("frees them when the page switches back to Local, and re-locks in Cloud", async () => {
    setFidelityMode("cloud");
    await deploy();
    setFidelityMode("local");
    expect(lockedKeys()).toEqual([]);
    setFidelityMode("cloud");
    expect(lockedKeys()).toEqual(allBaked());
  });

  // The ADOPT path (S-129/S-163): `status` counts containers but this tab did not build
  // them, so it cannot know what they were baked with. Locking here would forbid the one
  // action that makes an adopted fleet runnable — editing the panel to MATCH its shape.
  it("does not lock a fleet it only counted", async () => {
    setFidelityMode("cloud");
    await deploy("Check fleet", "fleet");
    expect(said("configure")).toContain("deployed nothing");
    expect(lockedKeys()).toEqual([]);
  });
});
