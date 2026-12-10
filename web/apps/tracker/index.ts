// Tracker module - experiment detail panel and highlighting
// Re-exports public API from submodules

export { trackerWidth, pickTracked, isTrackedStale } from "./state.js";
export { mountTracker, trackerOpen } from "./toggle.js";
export { updatePanel } from "./panel.js";
export { drawHighlight } from "./highlight.js";
