//! The event core, run whole (rebuild slice 5a2), on declared labs (`lab`) and two test transports
//! (`fleet`: a polling stand-in for the cloud fleet that can refuse, and a scripted failure):
//!
//! Moved from `src/sim/engine/core/tests/` (crates phase 1, behaviour-preserving): `lab` reads
//! the timetable through `report::schedule::rows`, a layer above the engine, so the helper and
//! every test built on it became integration tests.
//! - `fcfsrun`: native fcfs on a small lab, the timetable worked by hand; native random.
//! - `hold`: Q3, park only when others wait, continue in place, hold a time-sensitive step.
//! - `failure`: a failure drains back through routing; a job whose whole class is down waits in
//!   a queue for the repair; a cloud refusal answered the same way.
//! - `repair`: the first repair in a class re-offers work waiting at a still-down instrument; a
//!   week of failing services under the fair-share rules.
//! - `hours`: outside the lab's hours no new experiment starts, and one under way runs on.
//! - `carry`: carriers carry one load at a time, wait for their shift, and report their work
//!   and the deliveries that came late.
//! - `doors`: holding at a full door, blocking by a finished plate, stowing for a sibling.
//! - `swap`: a unit at a blocked door swaps, and small labs with no room anywhere all finish.
//! - `hotel`: a plate hotel takes the finished plate out, swaps, and never overfills.
//! - `timetable`: under a plan fixed before the run, a failure's work waits for its repair and an
//!   instrument may wait for the entry its plan serves next.
//! - `types`: a step that names an instrument type is served only by that type.
//! - `order`: local and the fleet stand-in settle a generated week identically.
//! - `unchanged`: a lab without carriers or stacks runs a seeded week exactly as before them.
//! - `snapshot`: a week stopped at an instant and continued is the run itself; with failures off
//!   it differs only after the instant; it continues under another rule.

mod carry;
mod doors;
mod failure;
mod fcfsrun;
mod fleet;
mod hold;
mod hotel;
mod hours;
mod lab;
mod order;
mod repair;
mod snapshot;
mod swap;
mod timetable;
mod types;
mod unchanged;
