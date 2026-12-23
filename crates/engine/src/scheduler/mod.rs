pub(crate) mod advanced;
mod basic;
mod carrier;
// The rule interface (ENGINE_PLAN 2): `session` holds the stateless `Scheduler` and its per-run
// `Session`, `compose` the shared routers and picks, `keyed` a rule made of a key. `engine::run`
// drives the event core with a `Scheduler`; all 35 rules are native (`registry.rs`).
pub mod compose;
pub mod context;
pub mod keyed;
pub mod session;
pub use crate::inputs;
pub mod planned;
mod priced;
mod priority;
mod timing;
mod registry;
pub mod rng;
pub(crate) mod shares;
pub mod switching;

pub use advanced::{benchaware, mct, Heft};
pub use basic::{balanced, shortestqueue, Fcfs, Random, Lcfs, RoundRobin};
pub use carrier::{ucf, Car, Mixed, Ucf};
pub use priced::{Ewr, Ldr, Prw};
pub use priority::{priority, Adaptive, Cfs, Lookahead, Lottery, Mlfq, Momentum, Multilevel, Stride};
pub use timing::{dms, edf, hrrn, ljf, lrtf, rms, sjf, srtf, Coffman, Llf, Wfq};
pub use keyed::Routed;
pub use context::{AdmitCtx, Candidate, CarrierView, CarryCtx, HoldCtx, MoveView, PickCtx, RouteCtx};
pub use session::{Fork, Init, Scheduler, Served, Session};
pub use registry::{from_name, names, try_from_name};
pub use switching::{Switch, Switching};
pub use planned::{day_problem, plan_day, DayPlanner, Following, Form, Planned, Recorder, Repair, Replanned, Simulation};

// The six scheduler counters and their `record_*` bump helpers were removed here
// (task 6): nothing in the tree ever called a `record_*`, so `print_scheduler_profile`
// reported `Calls: 0` for all three sites on every run — a report claiming a
// measurement nobody was taking. `just test::prof` (samply) covers these three functions
// without instrumentation: `schedule_entry_time` alone is 82.75% inclusive at the
// task-5 knee. No live counter was touched.

#[cfg(test)]
mod tests;
