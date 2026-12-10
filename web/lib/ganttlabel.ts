// An instrument row's label on the Gantt: its class's icon and its id. Apart from gantt.ts, which
// is over its size limit.
import { DESIGN } from "./design-tokens";
import { classIdOf } from "./icons";
import { nodeColor, type SimOutput } from "./types";
import { drawIcon } from "../utils/canvas";

export function drawResourceLabel(ctx: CanvasRenderingContext2D, simData: SimOutput, nodeId: number, right: number, y: number): void {
  const traits = simData.graph.nodes.find((n) => n.id === nodeId)?.traits;
  const at = { x: right - 9, y: y + 3 };
  if (traits) drawIcon(ctx, at, classIdOf(traits), 4, { fill: nodeColor(traits), ground: DESIGN.colors.field });
  ctx.fillStyle = DESIGN.colors.ink;
  ctx.font = "8px monospace";
  ctx.textAlign = "right";
  ctx.fillText(String(nodeId), right - 18, y + 6);
}
