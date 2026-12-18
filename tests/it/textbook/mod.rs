//! Textbook acceptance tests: each of the 30 rules against the defining behaviour of the
//! algorithm its name claims, run through the full engine on a scenario where that
//! behaviour must show, with the expected outcome worked out by hand in the test.
//!
//! These replace the old "all 30 give different numbers" suites (`distinct/`,
//! `sched/classes.rs`, `sched/deepqueue/`), which a label with no physical effect could
//! satisfy. The 2026-11-28 audit found that no rule passed its textbook test; each test was
//! written to fail first and kept `#[ignore]` until its rule was rebuilt (2026-11-28/29), and
//! every one now passes un-ignored. A new rule, or a change to one, starts here the same way:
//! a hand-worked property that fails before the change. Never weaken an assertion to make one
//! pass.

mod harness_facts;
mod deadline;
mod placement;
mod length;
mod share;
mod basic;
mod priced;
mod carrier;
mod workcells;
