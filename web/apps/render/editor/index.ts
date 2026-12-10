// The lab editor, mounted onto the page: click an instrument on the 2D facility to inspect and
// edit it, drag it onto another bench to move it, and export the result as a TOML lab the CLI
// runs as-is (`simlab --lab`). The Lab sheet (labsheet.ts) holds the rest: the tables, the
// inspector, import, save and discard.
import type { RenderState } from "../state.js";
import { bindPointer } from "./pointer.js";
import { onLabChange, readGraphFrom } from "./store.js";

export { drawEditorOverlay } from "./overlay.js";

/** `rerun` is called on every change to the lab; the caller debounces it. */
export function mountEditor(state: RenderState, canvas: HTMLCanvasElement, rerun: () => void): void {
  readGraphFrom(() => state.simData?.graph ?? null);
  bindPointer(state, canvas);
  onLabChange(rerun);
}
