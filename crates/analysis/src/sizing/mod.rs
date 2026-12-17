//! "What lab do I need?" (`grow`) and "How much can my lab do?" (`load`): the same week measured on
//! one lab after another, or on one lab at one count after another.
//!
//! **Nothing here grades a lab** (user, 2026-11-30: "It is not fair to assign a passing grade. We
//! can only measure and judge for ourselves"). There is no pass mark, no best row and no declared
//! maximum: each row is what a run measured, and the person picks. A limit exists only where they
//! state one (how many instruments, when an experiment is due).
//!
//! Every row is an ordinary run of an ordinary lab on the week's own seed, through the scenario
//! functions every front end takes, so `simlab --lab` on a row's lab reads the row's figures.

mod busiest;
mod figures;
pub mod grow;
pub mod load;
mod needs;
mod shortage;
mod timed;
pub mod bycell;
pub mod bykind;
pub mod capacity;
mod closed;
mod until;

pub use busiest::Busy;
pub use figures::{Figures, Goal, OnTime};
pub use until::Stop;
pub use needs::Kind;

use crate::engine::{self, Results};
use crate::graph::Graph;
use crate::parameters::Parameters;
use crate::{demand, labweek, protocol, scheduler};
use lab_manifest::Manifest;

/// The work asked about: the parameters, an experiment file's text (or the generated week), the
/// seed, and the lab on hand, if it is a declared one.
#[derive(Clone)]
pub struct Week<'a> {
    pub params: &'a Parameters,
    pub experiments: Option<&'a str>,
    pub lab: Option<&'a Manifest>,
    pub seed: u64,
}

impl Week<'_> {
    /// One run of the week on `lab`.
    fn run_on(&self, lab: &Manifest) -> Result<(Graph, Results), String> {
        self.run(Some(lab))
    }

    /// One run of the week on `lab`, or on the parameters' random layout.
    fn run(&self, lab: Option<&Manifest>) -> Result<(Graph, Results), String> {
        let mut params = self.params.clone();
        let (graph, events) = self.scenario(&mut params, lab)?;
        let rule = scheduler::from_name(&params.scheduler_type);
        let results = engine::run(&graph, &params, &events, self.seed, &*rule);
        Ok((graph, results))
    }

    fn scenario(&self, params: &mut Parameters, lab: Option<&Manifest>) -> Result<(Graph, Vec<demand::DemandEvent>), String> {
        match (self.experiments, lab) {
            (Some(text), _) => protocol::scenario(params, text, lab, self.seed),
            (None, Some(m)) => labweek::scenario(m, params, self.seed),
            (None, None) => {
                params.validate().and_then(|()| labweek::check_layout(params))?;
                scheduler::inputs::check_week(&params.scheduler_type, params)?;
                Ok((Graph::build(params), demand::generate(params, self.seed)))
            }
        }
    }

    /// Which figures to read first: a file of ONE experiment is a question of throughput, and the
    /// more the experiments differ, the more it is one of time to result.
    pub fn goal(&self) -> Goal {
        let entries = self.experiments.and_then(|t| protocol::parse(t).ok()).map(|s| s.experiments.len());
        if entries == Some(1) { Goal::Throughput } else { Goal::TimeToResult }
    }
}

#[cfg(test)]
mod tests;
