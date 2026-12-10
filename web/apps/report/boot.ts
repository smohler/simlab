// Imported FIRST by the page (apps/render/index.ts), and importing nothing of it, so the recorder
// and the button are working before the WASM loads and stay working if the page fails to start.
import { mountReport } from "./dialog.js";
import { startRecording } from "./record.js";

startRecording();
mountReport();
