// What the editor adds to the facility drawing: a ring on the selected instrument, and
// during a drag the bench it would land on plus the instrument following the pointer.
// Drawn after the facility so it sits on top, and only on the 2D view.
import type { Ctx, Layout } from "../../../lib/types.js";
import { nodeColor } from "../../../lib/types.js";
import { DESIGN } from "../../../lib/design-tokens.js";
import { classIdOf } from "../../../lib/icons.js";
import { drawIcon, iconRing } from "../../../utils/canvas.js";
import { nodeIdOf } from "../../../lib/labmodel.js";
import type { RenderState } from "../state.js";
import { benchAt, dragging } from "./pointer.js";
import { currentLab, selection } from "./store.js";

function ring(ctx: Ctx, layout: Layout, node: number, r: number): void {
  const p = layout.pos.get(node);
  if (!p) return;
  ctx.strokeStyle = DESIGN.colors.selectRing;
  ctx.lineWidth = 2;
  ctx.beginPath();
  ctx.arc(p.x, p.y, iconRing(r) + 2, 0, 2 * Math.PI);
  ctx.stroke();
}

function dragGhost(ctx: Ctx, state: RenderState, layout: Layout): void {
  const d = dragging();
  const node = d && state.simData?.graph.nodes[d.node];
  if (!d || !node) return;
  const bench = benchAt(layout, d.at);
  if (bench !== null) {
    const r = layout.benches[bench];
    ctx.fillStyle = DESIGN.colors.dropTarget;
    ctx.fillRect(r.x, r.y, r.w, r.h);
  }
  const paint = { fill: nodeColor(node.traits), ground: DESIGN.colors.nodeStroke, stroke: DESIGN.colors.selectRing };
  drawIcon(ctx, d.at, classIdOf(node.traits), state.nodeR + 2, paint);
}

export function drawEditorOverlay(ctx: Ctx, state: RenderState): void {
  const layout = state.layout;
  if (state.viewMode !== "2d" || !layout) return;
  // The lab only when something is selected: on the random layout `currentLab` converts the
  // whole graph, and this runs every frame.
  const ref = selection();
  const lab = ref && currentLab();
  if (ref && lab) ring(ctx, layout, nodeIdOf(lab, ref), state.nodeR);
  dragGhost(ctx, state, layout);
}
