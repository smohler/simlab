import { describe, it, expect } from "vitest";
import { dotNodeId } from "../../apps/render/simulation.js";
import { interpolateDotPosition } from "../../utils/canvas.js";
import type { DotPath, Pt } from "../../lib/types.js";

// The animated sample flow: at any sim time a dot is either PARKED at a node
// (dotNodeId returns it, arrivals[i] <= t <= departures[i]) or GLIDING between
// two nodes (interpolateDotPosition returns a point, departures[i] < t <
// arrivals[i+1]). The two are mutually exclusive — that exclusion IS the flow.
function dot(steps: number[], arrivals: number[], departures: number[]): DotPath {
  return { dot_id: 0, steps, arrivals, departures, measured: true, trashed: false } as DotPath;
}

const pos = new Map<number, Pt>([
  [0, { x: 0, y: 0 }],
  [1, { x: 100, y: 0 }],
]);

describe("animated sample flow", () => {
  // steps aligned with stamps (offset 0 — the real engine shape, verified against
  // /api/simulate: retrieve/return stamp steps[0], so steps.len == arrivals.len).
  const d = dot([0, 1], [0, 10], [5, 15]);

  it("parks at the node while processed and interpolates during transit", () => {
    expect(dotNodeId(d, 2)).toBe(0);
    expect(dotNodeId(d, 7)).toBeNull();
    expect(interpolateDotPosition(d, 7, pos)!.x).toBeCloseTo(40); // (7-5)/(10-5) = 0.4
  });

  it("parked and in-transit are mutually exclusive at every sampled time", () => {
    for (let t = 0; t <= 15; t += 0.5) {
      const parked = dotNodeId(d, t) !== null;
      const gliding = interpolateDotPosition(d, t, pos) !== null;
      expect(parked && gliding).toBe(false);
    }
  });
});
