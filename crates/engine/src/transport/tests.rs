use super::*;

/// The only claim these types make: they lose nothing the tuple carried. S-08..S-13
/// convert call sites by wrapping and unwrapping, so a field swapped in either
/// direction would silently reorder every visit stamp.
#[test]
fn a_completion_round_trips_through_the_tuple_form_in_arrival_departure_idle_order() {
    let t = (12.5, 40.0, 3.25);
    assert_eq!(Completion::from_tuple(t).as_tuple(), t);
    let c = Completion::from_tuple((1.0, 2.0, 3.0));
    assert_eq!((c.arrival, c.departure, c.idle), (1.0, 2.0, 3.0));
}

/// Not a behaviour test — the compile is the test. S-07 threads the port as
/// `&mut dyn Devices`, which only works while the trait stays object-safe, and
/// object safety is the kind of thing a later `impl` block breaks by accident
/// (a generic method, a `Self` return, a `where Self: Sized`).
struct Stub(f64, crate::paths::Busy, Option<(Ticket, Settled)>);

impl Devices for Stub {
    fn calendar(&self) -> &crate::paths::Busy {
        &self.1
    }

    fn submit(&mut self, op: Operation) -> Ticket {
        self.0 += op.duration;
        let done = Completion { arrival: op.earliest_start, departure: self.0, idle: 0.0 };
        let ticket = Ticket(self.0 as u64);
        self.2 = Some((ticket, Settled::Done(done)));
        ticket
    }

    fn next_completion(&mut self) -> Option<(Ticket, Settled)> {
        self.2.take()
    }

    fn next_completion_by(&mut self, horizon: f64) -> Option<(Ticket, Settled)> {
        let due = matches!(&self.2, Some((_, Settled::Done(c))) if c.departure <= horizon);
        if due { self.2.take() } else { None }
    }

    fn peek(&mut self, op: Operation) -> Completion {
        Completion { arrival: op.earliest_start, departure: self.0, idle: 0.0 }
    }

    /// A stub that never fails, which is the point: the reroute POLICY lives in
    /// `paths/`, so a transport is free to answer this any way it likes.
    fn fails(&mut self, _node: usize, _rate: f64, _rng: &mut dyn rand::RngCore) -> bool {
        false
    }

    fn mark_down(&mut self, node: usize, from: f64, until: f64) {
        self.1.book(node, from, until);
    }
}

#[test]
fn the_port_is_object_safe_and_usable_behind_a_mut_reference() {
    let mut stub = Stub(0.0, crate::paths::Busy::new(1), None);
    let devices: &mut dyn Devices = &mut stub;
    let op = Operation {
        node: 0, from: 0, transit: 0.0, duration: 5.0, earliest_start: 1.0, experiment: 0,
        measuring: false,
    };
    assert_eq!(settle(devices, op).departure, 5.0);
    assert_eq!(devices.peek(op).departure, 5.0, "peek must not reserve");
    assert_eq!(devices.peek(op).departure, 5.0);
}

/// A device that refuses everything: `submit` takes the ticket, `next_completion` answers
/// with the refusal net's containers report (S-62) instead of stamps.
struct Refuser(crate::paths::Busy);

impl Devices for Refuser {
    fn calendar(&self) -> &crate::paths::Busy {
        &self.0
    }

    fn submit(&mut self, _op: Operation) -> Ticket {
        Ticket(1)
    }

    fn next_completion(&mut self) -> Option<(Ticket, Settled)> {
        Some((Ticket(1), Settled::Refused("the device refused".to_string())))
    }

    /// A refusal is answered at once, whatever the horizon.
    fn next_completion_by(&mut self, _horizon: f64) -> Option<(Ticket, Settled)> {
        self.next_completion()
    }

    fn peek(&mut self, op: Operation) -> Completion {
        Completion { arrival: op.earliest_start, departure: op.earliest_start, idle: 0.0 }
    }

    fn fails(&mut self, _node: usize, _rate: f64, _rng: &mut dyn rand::RngCore) -> bool {
        false
    }

    fn mark_down(&mut self, _node: usize, _from: f64, _until: f64) {}
}

/// S-121: a refusal is a non-visit, not a non-TRIP. The dot still travelled to the
/// instrument that turned it away, so `arrival` carries the hop — otherwise the walk
/// answers the failure at the instant it was reported and the reroute latency reads
/// 0.0 min. No processing either way: `departure == arrival`.
#[test]
fn a_refused_dispatch_charges_the_hop_and_no_processing() {
    let mut refuser = Refuser(crate::paths::Busy::new(1));
    let devices: &mut dyn Devices = &mut refuser;
    let op = Operation {
        node: 0, from: 1, transit: 2.0, duration: 15.0, earliest_start: 72.65, experiment: 0,
        measuring: false,
    };
    let c = settle(devices, op);
    assert_eq!(c.arrival, 74.65, "the trip to the refusing device was dropped");
    assert_eq!(c.departure, c.arrival, "a refusal must not look like processing");
    assert_eq!(c.idle, 0.0);
}

