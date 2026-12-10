import { it, expect, vi } from "vitest";
import { debounce } from "../../lib/debounce.js";

// Every slider drag re-runs the sim through this; a leading-edge or per-call fire
// would launch one simulation per input event.
it("debounce fires once on the trailing edge with the latest args", () => {
  vi.useFakeTimers();
  const fn = vi.fn();
  const d = debounce(fn, 150);
  d(1);
  vi.advanceTimersByTime(100);
  d(2); // resets the clock
  vi.advanceTimersByTime(100);
  expect(fn).not.toHaveBeenCalled(); // 200ms elapsed but never 150 quiet
  vi.advanceTimersByTime(50);
  expect(fn).toHaveBeenCalledExactlyOnceWith(2);
  vi.useRealTimers();
});
