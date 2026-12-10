//! Engine profiling counters. Gated on `feature = "profiling"` AND
//! `not(wasm32)`: the feature is what the other instrumented modules gate
//! on, and `Instant` is unavailable on wasm. Before this, the gate was wasm-only,
//! so every native release build paid for counters it never read (finding 5).
//!
//! Rebuild slice 5b: the old walk's two counters (`run_one`, history pruning) went with the
//! walk. These measure the event core: the time inside `core::run`'s loop, and how many
//! instants it processed.

use std::sync::atomic::{AtomicU64, Ordering};

pub(crate) static ENGINE_CORE_NS: AtomicU64 = AtomicU64::new(0);
pub(crate) static ENGINE_INSTANTS: AtomicU64 = AtomicU64::new(0);

pub fn print_engine_profile() {
    let core_ms = ENGINE_CORE_NS.load(Ordering::Relaxed) as f64 / 1_000_000.0;
    let instants = ENGINE_INSTANTS.load(Ordering::Relaxed);
    eprintln!("\n=== ENGINE Profiling ===");
    eprintln!("event core loop: {core_ms:.2}ms over {instants} instants");
}
