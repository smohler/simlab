// The Lab view's sheets: Lab, Work and Rules from the spec column, Deploy and Logs from the
// stage bar. The Lab sheet (and the Import a lab sheet it opens) is the lab editor's own,
// in editor/labsheet.ts; the Work sheet is work/sheet.ts; the Rules sheet, the ranking of all
// 34 rules, is the analysis worker's (apps/analysis/ranksheet.ts). Deploy and Logs are the
// panes the ribbon's last two tabs used to be, mounted unchanged.
import { registerLabSheet } from "../editor/labsheet.js";
import { registerWorkSheet } from "../work/sheet.js";
import { mountDeploy } from "../deploy.js";
import { hideLogs, mountLogs, showLogs } from "../logs/index.js";
import { registerRankSheet } from "../../analysis/ranksheet.js";
import { askHost, registerSheet } from "./sheets.js";

function pane(): HTMLDivElement {
  return document.createElement("div");
}

// Registered before they are filled: Deploy and Logs look their slots up by id as they mount,
// so their panes have to be in the document first.
export function registerLabSheets(): void {
  registerLabSheet();
  registerWorkSheet();
  registerRankSheet();
  const deploy = pane();
  registerSheet({ id: "deploy", title: "Deploy", pane: deploy });
  mountDeploy(deploy);
  // The tail polls only while the pane is on screen (S-172).
  const logs = pane();
  registerSheet({ id: "logs", title: "Logs", pane: logs, onShow: showLogs, onHide: hideLogs });
  mountLogs(logs);
  // An installed app's server has no checkout, so the two go again once it has said so (#6).
  void askHost();
}
