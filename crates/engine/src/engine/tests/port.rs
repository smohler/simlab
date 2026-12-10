//! The transport injection (S-41b): the engine walks over the `Devices` it was
//! handed, not over one it built for itself.
//!
//! A counter wrapped around `Local` rather than a fresh fake, so the same run can
//! claim two things at once — that every visit really went through the injected
//! port, and that going through it changed no number.

use crate::demand;
use crate::engine::runner::{run, run_with_devices};
use crate::graph::Graph;
use crate::parameters::Parameters;
use crate::paths::Busy;
use crate::scheduler::Random;
use crate::transport::{Clock, Completion, Devices, Local, Operation, Settled, Ticket, Virtual};
use rand::RngCore;

/// `Local`, counting. Everything is delegated: a transport that answered
/// differently would prove nothing about the injection.
struct Counting<'a> {
    inner: Local<'a>,
    dispatched: usize,
    peeked: usize,
}

impl Devices for Counting<'_> {
    fn submit(&mut self, op: Operation) -> Ticket {
        self.dispatched += 1;
        self.inner.submit(op)
    }

    fn next_completion(&mut self) -> Option<(Ticket, Settled)> {
        self.inner.next_completion()
    }

    /// Unused (slice 0 adds it for the event core); `Local`'s, untouched.
    fn next_completion_by(&mut self, horizon: f64) -> Option<(Ticket, Settled)> {
        self.inner.next_completion_by(horizon)
    }

    fn peek(&mut self, op: Operation) -> Completion {
        self.peeked += 1;
        self.inner.peek(op)
    }

    fn fails(&mut self, node: usize, rate: f64, rng: &mut dyn RngCore) -> bool {
        self.inner.fails(node, rate, rng)
    }

    fn mark_down(&mut self, node: usize, from: f64, until: f64) {
        self.inner.mark_down(node, from, until);
    }

    fn calendar(&self) -> &Busy {
        self.inner.calendar()
    }
}

#[test]
fn the_engine_walks_over_the_transport_it_was_given() {
    let p = Parameters::default();
    let g = Graph::build(&p);
    let events = demand::generate(&p, 42);
    let mut busy = Busy::new(g.nodes.len());
    let mut devices = Counting { inner: Local::new(&mut busy), dispatched: 0, peeked: 0 };
    let mut clock: Box<dyn Clock> = Box::new(Virtual::default());

    let ported =
        run_with_devices(&g, &p, &events, 42, &Random, clock.as_mut(), &mut devices);

    assert!(devices.dispatched > 0, "no visit reached the injected port");
    assert!(devices.peeked > 0, "no passive visit reached the injected port");
    // Same run, transport chosen internally: the injection must be a seam, not a
    // second implementation of the walk.
    let native = run(&g, &p, &events, 42, &Random);
    assert_eq!(ported.total, native.total);
    assert_eq!(ported.avg_time, native.avg_time, "injection moved a reported minute");
    assert_eq!(ported.facility_utilization, native.facility_utilization);
    assert_eq!(ported.experiments.len(), native.experiments.len());
}
