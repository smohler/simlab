//! Cross-scheduler unit tests of the shared, rule-independent code (the input refusal and report), tested once. The per-rule and distinctness tests that
//! used to live here pinned workarounds (2026-11-28 audit, P7) and were deleted;
//! textbook behaviour is pinned in `tests/it/textbook/`.

mod inputs;
mod shares;
// `capacity.rs` (the old storage-entry scan's tests) went with the scan in rebuild slice 5b.
