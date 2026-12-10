//! The class a priority names when no class is declared (rebuild slice 9). multilevel and mlfq
//! both read it, so the two say the same thing: the 1-10 priority scale is cut into three bands,
//! class 0 the TOP queue (8-10), class 1 the middle (4-7), class 2 the bottom (0-3). Higher
//! priority means more urgent everywhere in simlab, so a high priority lands in the top class.

/// The number of classes (queues, levels).
pub const CLASSES: u8 = 3;

/// The class of an experiment: its declared `class` (clamped to the last class), else the band
/// of its `priority`, else the bottom class (a job that says nothing about its urgency is
/// background work). `None` priority and `None` class never reach a file run (`inputs::check`
/// refuses it); a generated run draws priorities.
pub fn class_of(class: Option<u8>, priority: Option<u8>) -> u8 {
    match (class, priority) {
        (Some(c), _) => c.min(CLASSES - 1),
        (None, Some(8..)) => 0,
        (None, Some(4..=7)) => 1,
        _ => CLASSES - 1,
    }
}

/// The class a PRIORITY alone names: mlfq's starting queue.
pub fn band(priority: Option<u8>) -> u8 {
    class_of(None, priority)
}
