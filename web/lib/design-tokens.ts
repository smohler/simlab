/* SIMLAB CANVAS TOKENS — the dark-field scale.
 *
 * Not a duplicate of src/styles/tokens.css. That file styles the DOM chrome;
 * this one paints the canvases (sim, gantt, flow diagram, dist preview). One
 * scheme across both: `field` here IS --color-paper there, and the two must
 * move together or the canvas reads as a second theme cut into the page.
 *
 * Values are sRGB hex with the OKLCH they were derived from in the comment.
 * OKLCH is the source of truth; hex is what ships, because canvas2d support for
 * oklch() lags the CSS support the chrome relies on, and jsdom drops it
 * outright (a swatch set to an oklch string reads back as "").
 *
 * The node ramp separates on lightness as well as hue (0.83 / 0.76 / 0.72 / 0.66 /
 * 0.62 / 0.57) and stays off the red-green axis, so it survives deuteranopia.
 * The old set (#ffff00 / #00ffff / #cc00ff / #0066ff / #ff3366) was five
 * full-chroma hues at one lightness, labelled colorblind-friendly, and was not.
 *
 * Every key here has a reader; add none speculatively.
 */

const NODE = {
  storage: "#f3bd5c", // oklch(0.83 0.13 80)  Storage — sand
  singleShort: "#dd84af", // oklch(0.72 0.12 350) Single/Short — rose
  singleLong: "#708ee2", // oklch(0.66 0.13 268) Single/Long — indigo
  multiShort: "#30c8cf", // oklch(0.76 0.12 200) Multi/Short — cyan
  multiLong: "#9858b3", // oklch(0.57 0.15 315) Multi/Long — violet
  trash: "#d55753", // oklch(0.62 0.16 25)  Trash — brick
};

export const DESIGN = {
  colors: {
    field: "#13161d", // oklch(0.2 0.014 265)  canvas ground
    ink: "#e6e8ec", // oklch(0.93 0.006 265) primary text on field
    muted: "#8f9299", // oklch(0.66 0.01 265)  secondary text
    subtle: "#5b5e63", // oklch(0.48 0.01 265)  tertiary text
    rule: "#2b2e34", // oklch(0.3 0.012 265)  grid, dividers
    accent: "#6dbdff", // oklch(0.78 0.14 250)  util series line
    warning: "#f0a646", // oklch(0.78 0.14 70)

    // Class colors (simulation): storage, the four processing classes, trash
    nodeStorage: NODE.storage,
    nodeSingleShort: NODE.singleShort,
    nodeSingleLong: NODE.singleLong,
    nodeMultiShort: NODE.multiShort,
    nodeMultiLong: NODE.multiLong,
    nodeTrash: NODE.trash,

    // The moving payload. Near-white and the brightest thing on the field, so a
    // dot reads while it sits on ANY node hue. It used to be chartYellow, one
    // step from the sand storage node, and vanished on exactly the class
    // every experiment starts and ends at.
    dot: "#f7f2ea", // oklch(0.97 0.01 85)
    dotRerouted: "#d55753", // oklch(0.62 0.16 25)  the anomaly reads as alarm

    // The tracked experiment's path. Selection by value, not by hue: every hue
    // on this canvas already means a node kind, and the accent drawn at 2.5px
    // across the whole facility was the loudest thing on screen for what is a
    // secondary affordance (the tracker sidebar is the primary one).
    trackedStroke: "rgba(247, 242, 234, 0.6)",

    // Chart/visualization colors (gantt series)
    chartBlue: "#59aaf8", // oklch(0.72 0.14 250)
    chartPurple: "#a878db", // oklch(0.66 0.15 305)
    chartGreen: "#69c27e", // oklch(0.74 0.13 150)
    chartYellow: "#f1c961", // oklch(0.85 0.13 88)

    // Node states. nodeStroke is darker than the field so a node reads as
    // sitting on the bench rather than cut out of it.
    nodeDown: "#70312e", // oklch(0.4 0.09 25)
    nodeStroke: "#080b11", // oklch(0.15 0.014 265)

    // Path strokes. Structure, so the normal one is neutral and stays out of the
    // node ramp; rerouting is the anomaly, so it is the louder of the two.
    reroutedPathStroke: "rgba(213, 87, 83, 0.22)",
    normalPathStroke: "rgba(230, 232, 236, 0.05)",

    // An instrument a container has an operation OPEN on, right now (S-164). The
    // dot's own hue, because it means the same thing a dot means — payload here —
    // and off the node ramp for the same reason the dot is. A ring, not a dot, so
    // a live cloud run cannot be mistaken for a replay: nothing is interpolated.
    liveRing: "rgba(247, 242, 234, 0.85)",

    // The edges the fleet has reported travelling. Solid since S-165 — every segment is one
    // operation's own origin-to-target hop, which the facility charged transit for — and faint
    // because it is the run's history under the rings, not the run's current work.
    liveTrail: "rgba(247, 242, 234, 0.22)",

    // A plate's carry between benches: the dot's hues at nothing, where its trail began.
    carryTail: "rgba(247, 242, 234, 0)",
    carryTailRerouted: "rgba(213, 87, 83, 0)",

    // The hours the lab is closed, over the hourly chart: a step still running shows through.
    closed: "rgba(8, 11, 17, 0.55)",

    // The lab editor. Both are the accent, because both mean what the accent means —
    // current selection — and neither appears unless the user has picked something:
    // the ring is the instrument the inspector is editing, the wash the bench a drag
    // would drop it on.
    selectRing: "#6dbdff", // oklch(0.78 0.14 250)
    dropTarget: "rgba(109, 189, 255, 0.12)",
  },

  canvas: {
    // Mono, because bench labels are identifiers. Medium weight, not 700 —
    // a bold uppercase label per bench competed with the dots.
    benchLabelFont: "500 12px 'IBM Plex Mono', ui-monospace, monospace",
    // Flow diagram node ids, one step down. Was a bare "8px monospace", below
    // the size anything is readable at on a HiDPI screen.
    flowLabelFont: "10px 'IBM Plex Mono', ui-monospace, monospace",
    nodeRadius: 13,
    dotRadius: 4,
    // The cap on a plate's radius when one bench has the stage: it grows with the icons, but must
    // not cover one.
    focusDotRadius: 6,
    // The cap on a node's radius when one bench is drilled into and has the whole stage: the
    // token size above reads as specks on a bench that wide.
    focusNodeRadius: 22,
    // The live ring sits OUTSIDE the node, clear of its stroke, so a busy
    // instrument still shows its own kind colour underneath.
    liveRingGap: 2,
    liveRingWidth: 2,
    liveTrailWidth: 1.5,
    carryWidth: 2,
  },
};

// Helper to get node color by traits
const NODE_COLOR_MAP: Record<string, string> = {
  "multisample-shortduration": NODE.multiShort,
  "multisample-longduration": NODE.multiLong,
  "singlesample-longduration": NODE.singleLong,
  "singlesample-shortduration": NODE.singleShort,
  "storage-shortduration": NODE.storage,
  "storage-longduration": NODE.storage,
  "trash-shortduration": NODE.trash,
  "trash-longduration": NODE.trash,
};

export function getNodeColor(capacity: string, duration: string): string {
  return NODE_COLOR_MAP[`${capacity}-${duration}`] || NODE.storage;
}
