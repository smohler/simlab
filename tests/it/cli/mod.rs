//! Public surfaces: the `simlab` binary's flags, the `--experiments` protocol file, the
//! HTTP routes, and the recorded whole-run scalars that pin engine output; and the developer
//! surface `checkgate`: the quality gate's verdict and the pinned toolchain.

mod carriers;
mod daybatch;
mod checkgate;
mod classrefusal;
mod defaultrun;
mod inputs;
mod lab;
mod load;
mod outputs;
mod pick;
mod planned;
mod portequiv;
mod protocol;
#[cfg(feature = "server")]
mod server;
mod sizing;
mod smoke;
mod workcells;
