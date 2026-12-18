//! How each instrument OPERATES, in the event core (`graph::NodeOps`, issues #25-#29): its own
//! hours ([`hours`]), its failures ([`breakdown`]), its drawn service times (`draws`), its setup ([`setup`]), its batches
//! ([`batch`]) and the operators who load and unload it ([`operators`]).

pub mod batch;
pub mod breakdown;
mod draws;
mod hours;
pub mod operators;
pub mod setup;
