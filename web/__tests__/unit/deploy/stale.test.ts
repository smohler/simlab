// S-179. Two cells, one screen, one moment, and one of them false: the header holds the last
// `up`/`status` answer, and `build` and `down` both make that answer a lie without touching it.
// MEASURED on the live 13-container 2x5 fleet — `Check fleet` wrote "Fleet: 10 device containers
// up", `Tear down` then wrote "containers up: 0" and `docker info` said `containers=0`, while the
// header still read "10 device containers up".
import { it, expect, beforeEach, afterEach, vi } from "vitest";
import { NOT_ASKED } from "../../../lib/deploysteps.js";
import { resetFidelityMode, setFidelityMode } from "../../../lib/fidelitymode.js";
import { mountView, press, replying, said, stubPanel } from "./harness.js";

// The answers the fleet actually gave, verbatim from the ticket's measurement.
const UP = JSON.stringify({ message: "Fleet: 10 devices up", containers_up: 10 });
const DOWN = JSON.stringify({ message: "Fleet down; the volume and its stamps remain", containers_up: 0 });
const BUILT = JSON.stringify({ message: "images built", containers_up: 0 });

async function checked(): Promise<void> {
  mountView();
  press("Check fleet");
  await vi.waitFor(() => expect(said("fleet")).toContain("10 devices up"));
}

beforeEach(() => {
  document.body.replaceChildren();
  resetFidelityMode();
  stubPanel();
  setFidelityMode("cloud");
});

afterEach(() => vi.unstubAllGlobals());

// The bug, exactly as measured. `—` is "not asked", NOT "nothing is up": writing `down`'s own
// 0 into the header would be the tab guessing what `status` would answer, and S-129 lets a
// run address a fleet somebody else started.
it("the fleet cell stops asserting a count once the fleet is torn down", async () => {
  replying(UP, DOWN);
  await checked();
  press("Tear down");
  await vi.waitFor(() => expect(said("tear-down")).toContain("Fleet down"));
  expect(said("fleet")).toBe(NOT_ASKED);
});

// `build` changes what the containers WOULD be, so an earlier status has expired too.
it("the fleet cell stales on a build", async () => {
  replying(UP, BUILT);
  await checked();
  press("Build images");
  await vi.waitFor(() => expect(said("build")).toContain("images built"));
  expect(said("fleet")).toBe(NOT_ASKED);
});

// A verb that FAILED changed nothing, so the cell still holds the last thing this tab
// measured — clearing it there would discard a true answer.
it("the fleet cell survives a failed teardown", async () => {
  replying(UP, { fail: "docker not found" });
  await checked();
  press("Tear down");
  await vi.waitFor(() => expect(said("tear-down")).toBe("docker not found"));
  expect(said("fleet")).toContain("10 devices up");
});
