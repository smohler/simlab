//! The carrier rules, for labs that state `[[carrier]]`: `ucf` orders the moves waiting for a
//! carrier (`Session::carry`); `car` routes with the carriers in view and places an experiment's
//! storage (`place.rs`), with ucf as its carrier order; `mixed` is car with ewr's cost and prw's
//! order at the instruments that have a plate hotel. `units.rs` is what they read of the units.

mod car;
mod mixed;
mod place;
pub mod ucf;
mod units;

pub use car::Car;
pub use mixed::Mixed;
pub use ucf::Ucf;
