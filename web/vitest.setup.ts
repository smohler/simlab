import { vi } from "vitest";

// Mock WASM module globally
vi.mock("./pkg/simlab_wasm.js", () => ({
  default: vi.fn().mockResolvedValue(undefined),
  simulate: vi.fn(),
  simulate_experiments: vi.fn(),
  simulate_lab: vi.fn(),
  summarize: vi.fn(),
  week_file: vi.fn(),
  describe_experiments: vi.fn(),
  sample_dags: vi.fn(),
  lab_from_toml: vi.fn(),
  lab_to_toml: vi.fn(),
  lab_step: vi.fn(),
  load_point: vi.fn(),
  lab_zones: vi.fn(),
  zone_step: vi.fn(),
}));

// Mock canvas for rendering tests. Absent under `@vitest-environment node` (the HTTP suite).
if (typeof HTMLCanvasElement !== "undefined") HTMLCanvasElement.prototype.getContext = vi.fn(() => ({
  fillStyle: "",
  strokeStyle: "",
  lineWidth: 1,
  font: "",
  textAlign: "start",
  textBaseline: "alphabetic",
  fillRect: vi.fn(),
  strokeRect: vi.fn(),
  clearRect: vi.fn(),
  fillText: vi.fn(),
  strokeText: vi.fn(),
  measureText: vi.fn(() => ({ width: 100 })),
  beginPath: vi.fn(),
  closePath: vi.fn(),
  setLineDash: vi.fn(),
  moveTo: vi.fn(),
  lineTo: vi.fn(),
  arc: vi.fn(),
  stroke: vi.fn(),
  fill: vi.fn(),
  save: vi.fn(),
  restore: vi.fn(),
  translate: vi.fn(),
  rotate: vi.fn(),
  scale: vi.fn(),
  setTransform: vi.fn(),
})) as any;
