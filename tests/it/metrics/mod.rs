//! The two headline metrics and the walk physics they are computed from: execution
//! efficiency against transport, utilization against true occupancy, and the
//! reservation calendar's identities.

mod busyratchet;
mod byexperiment;
mod classuse;
mod conservation;
mod corelab;
mod deadlines;
mod idleaudit;
mod inflight;
mod levers;
mod reroutelatency;
mod saturation;
mod singlehold;
mod syncwait;
mod transitblind;
mod utilaudit;
mod utilmono;
