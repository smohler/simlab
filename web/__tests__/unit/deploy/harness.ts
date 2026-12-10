// Shared DOM and fetch stubs for the deploy/logs/ownership suites. Moved out of the five
// files that each carried a private copy; behaviour-preserving. Not a test file: vitest
// includes only `*.test.ts`.
import { expect, vi } from "vitest";
import { mountDeploy } from "../../../apps/render/deploy.js";
import { resetStore, setValues } from "../../../lib/settings/store.js";
import type { RenderState } from "../../../apps/render/state.js";

// The values these suites start from, written into the params store the way a control would.
// Every baked value lives there now, the seed included, so nothing is mounted to hold them.
const VALUES: Record<string, number> = {
  b2b_time: 10, i2i_time: 2, bpa_num: 2, ipb_num: 4, dist_balance: 0.5,
  storage_capacity: 10, fail_rate: 0.1, downtime: 30, total_experiments: 3, seed: 777,
};

export function stubPanel(over: Record<string, number> = {}): void {
  resetStore();
  setValues({ ...VALUES, ...over });
}

export function mountView(): HTMLElement {
  const main = document.createElement("main");
  main.id = "main-content";
  document.body.appendChild(main);
  return mountDeploy(main);
}

export function press(label: string): void {
  const btn = [...document.querySelectorAll<HTMLButtonElement>(".deploy-act")].find(
    (b) => b.textContent === label,
  );
  expect(btn, `no button labelled ${label}`).toBeDefined();
  btn!.click();
}

export function said(key: string): string {
  return document.getElementById(`deploy-say-${key}`)!.textContent ?? "";
}

type Reply = string | { fail: string };

// One reply per call, in order, the last repeating. `{ fail }` is a 500 with that body, in
// plain text as the routes' own refusals are (`Custom<String>`).
export function replying(...replies: Reply[]) {
  let i = 0;
  const fetch = vi.fn().mockImplementation(() => {
    const r = replies[Math.min(i++, replies.length - 1)];
    const ok = typeof r === "string";
    const body = ok ? r : r.fail;
    const headers = new Headers({ "content-type": ok ? "application/json" : "text/plain; charset=utf-8" });
    const text = () => Promise.resolve(body);
    return Promise.resolve({ ok, status: ok ? 200 : 500, headers, text, json: () => text().then(JSON.parse) });
  });
  vi.stubGlobal("fetch", fetch);
  return fetch;
}

export function idleState(): RenderState {
  return {
    simData: null, layout: null, simTime: 0, speed: 10, playing: false,
    lastFrame: 0, viewMode: "2d", nodeR: 8, dotR: 3, owner: "local",
  };
}
