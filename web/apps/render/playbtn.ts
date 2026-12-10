// The one playback button (#play): Play, Pause, or Replay once the week has ended. It only
// moves the replay clock over the run already on screen, so it never dispatches anything, in
// Local or in Cloud; recomputing the week is Run's, and Run is Cloud's alone (controls.ts).
import type { RenderState } from "./state.js";

type PlayAction = "play" | "pause" | "replay";

const LOOK: Record<PlayAction, [glyph: string, label: string]> = {
  play: ["▶", "Play"],
  pause: ["❚❚", "Pause"],
  replay: ["↻", "Replay"],
};

/** What a press would do now. */
function playAction(state: RenderState): PlayAction {
  if (state.playing) return "pause";
  const span = state.simData?.results.sim_span;
  return span !== undefined && state.simTime >= span ? "replay" : "play";
}

/** Label and icon say what a press will do. Cheap when unchanged, so `tick` calls it per frame:
 * `playing` is set in several places (a run applying, a run leaving the screen, the week's end). */
export function updatePlayBtn(state: RenderState): void {
  const btn = document.getElementById("play");
  const action = playAction(state);
  if (!btn || btn.dataset.action === action) return;
  const [glyph, label] = LOOK[action];
  btn.dataset.action = action;
  btn.setAttribute("aria-label", label);
  btn.title = label;
  const icon = Object.assign(document.createElement("span"), { textContent: glyph });
  icon.setAttribute("aria-hidden", "true");
  btn.replaceChildren(icon, ` ${label}`);
}

/** Replay rewinds to minute 0 of the run on screen and plays it; nothing is run again. */
export function pressPlay(state: RenderState): void {
  if (playAction(state) === "replay") state.simTime = 0;
  state.playing = !state.playing;
  state.lastFrame = performance.now();
  updatePlayBtn(state);
}
