//! mixed against the rules it is made of (`scheduler/carrier/mixed.rs`): with no hotel anywhere it
//! is car, decision for decision; with a free hotel place at every instrument and every carrier
//! free where it is needed, its routing is ewr's and its dispatch at every hoteled instrument prw's.
//! Each over seeded weeks with failures, compared on the whole timetable.

use rand::RngCore;
use simlab::engine::core::{Entry, ExpId, ExpView, Job, NodeId, Visit};
use simlab::report::schedule::{rows, Row};
use simlab::scheduler::{from_name, AdmitCtx, CarryCtx, Init, PickCtx, RouteCtx, Scheduler, Session};

/// An arm on each of `benches` and one person for the whole lab, before `lab`.
fn carried(benches: &[&str], lab: &str) -> String {
    let arms = benches.iter().map(|b| format!("[[carrier]]\nname = \"Arm {b}\"\nkind = \"robot\"\ncount = 1\nbenches = [\"{b}\"]\n")).collect::<String>();
    format!("{arms}[[carrier]]\nname = \"Tech\"\nkind = \"person\"\ncount = 1\n{lab}")
}

/// `lab` with `room` (e.g. `stack = 0`, `hotel = 9`) on every instrument that works on plates.
fn with_room(lab: &str, room: &str) -> String {
    let line = |l: &str| match (l.contains("capacity = \"single\"") || l.contains("capacity = \"multi\""), l.rfind(" }")) {
        (true, Some(at)) => format!("{}, {room}{}", &l[..at], &l[at..]),
        _ => l.to_string(),
    };
    lab.lines().map(line).collect::<Vec<_>>().join("\n")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// `rule` over a generated week on `lab` at `seed`, failures on: the run and its timetable.
fn week(rule: &dyn Scheduler, lab: &str, seed: u64) -> (simlab::engine::Results, Vec<Row>) {
    let manifest = lab_manifest::parse(lab).unwrap_or_else(|e| panic!("lab: {e}\n{lab}"));
    let mut p = simlab::parameters::Parameters { total_experiments: 150, samples_max: 3, steps_max: 4, fail_rate: 0.05, scheduler_type: rule.name().to_string(), ..crate::harness::round_the_clock() };
    let (g, events) = simlab::labweek::scenario(&manifest, &mut p, seed).expect("a week");
    let r = simlab::engine::run(&g, &p, &events, seed, rule);
    let timetable = rows(&r, &g);
    (r, timetable)
}

/// The example workcells' own experiment file on `lab` at `seed`: the run's timetable.
fn cells(rule: &str, lab: &str, seed: u64) -> Vec<Row> {
    let file = read("labs/workcells.json");
    crate::harness::run_with(rule, lab, &file, seed, |p, _| p.fail_rate = 0.05).rows
}

/// No hotel anywhere: every candidate is priced by car's cost and every queue served as car
/// serves it, so mixed's timetable is car's, start for start. The example small lab carried by
/// arms and a person, with no room at its instruments (`stack = 0`) and with free queues; the
/// example workcells (one robot kind) with `stack = 0`; several seeds each.
#[test]
fn with_no_hotel_anywhere_mixed_is_car() {
    let small = carried(&["Prep", "Incubation", "Readout"], &read("labs/small.toml"));
    let (mixed, car) = (from_name("mixed"), from_name("car"));
    for lab in [with_room(&small, "stack = 0"), small.clone()] {
        assert!(!lab.contains("hotel ="), "no hotel");
        for seed in [3, 5, 11] {
            let (m, c) = (week(mixed.as_ref(), &lab, seed), week(car.as_ref(), &lab, seed));
            assert!(c.0.completed > 100 && c.0.carriers.is_some(), "seed {seed}: a carried week");
            assert_eq!(m.1, c.1, "seed {seed}");
        }
    }
    let robot = "[[carrier]]\nname = \"Arm\"\nkind = \"robot\"\ncount = 2\n";
    let workcells = format!("{robot}{}", with_room(&read("labs/workcells.toml"), "stack = 0"));
    assert!(workcells.matches("stack = 0").count() == 3 && !workcells.contains("hotel ="));
    for seed in [1, 42] {
        assert_eq!(cells("mixed", &workcells, seed), cells("car", &workcells, seed), "workcells, seed {seed}");
    }
}

/// PRW dispatch with EWR routing, made of the shipped rules' own sessions: every step routed by
/// ewr's (whose queues are prw's), every pick at an instrument with a hotel by ewr's (prw's
/// least key); what the issue leaves to car, car's own: storage placement, admission, the
/// carrier order and storage's queue (storage has no hotel). There is no shipped rule of this
/// shape: ewr places storage and serves storage's queue by its own order, so it is built here.
#[derive(Clone)]
struct PrwEwr {
    ewr: Box<dyn Session>,
    car: Box<dyn Session>,
}

impl PrwEwr {
    fn new(init: &Init) -> Self {
        Self { ewr: from_name("ewr").session(init), car: from_name("car").session(init) }
    }
}

impl Session for PrwEwr {
    fn route(&self, ctx: &RouteCtx, rng: &mut dyn RngCore) -> NodeId {
        if ctx.visit == Visit::Retrieve { self.car.route(ctx, rng) } else { self.ewr.route(ctx, rng) }
    }
    fn pick(&self, ctx: &PickCtx, rng: &mut dyn RngCore) -> usize {
        if ctx.lab.graph.nodes[ctx.node].ops.hotel.is_some() { self.ewr.pick(ctx, rng) } else { self.car.pick(ctx, rng) }
    }
    fn admit(&self, ctx: &AdmitCtx, rng: &mut dyn RngCore) -> usize {
        self.car.admit(ctx, rng)
    }
    fn carry(&self, ctx: &CarryCtx) -> usize {
        self.car.carry(ctx)
    }
    fn on_route(&mut self, job: &Job, to: NodeId, now: f64) {
        self.car.on_route(job, to, now);
    }
    fn on_enqueue(&mut self, entry: &Entry, at: NodeId, exp: &ExpView) {
        self.car.on_enqueue(entry, at, exp);
    }
    fn on_leave(&mut self, exp: ExpId, now: f64) {
        self.car.on_leave(exp, now);
    }
}

/// [`PrwEwr`] with its sessions opened on the run's own `Init`.
struct Composed;

impl Scheduler for Composed {
    fn name(&self) -> &'static str {
        "prw+ewr"
    }
    fn session(&self, init: &Init) -> Box<dyn Session> {
        Box::new(PrwEwr::new(init))
    }
}

/// A hotel at every instrument, larger than the week's plates, so every hotel always has a free
/// place; no transit and a hundred robots serving every bench, so a unit is free wherever a plate
/// stands (`g_i = t`) and the arrival `g_i + τ_oi` is ewr's `t + τ_i`. Then mixed prices every
/// candidate by ewr's cost and serves every hoteled queue in prw's order: its timetable is the
/// composition's. Preconditions asserted: no move waited for a unit, no unit held a plate, no
/// hotel was ever full. On the same week the composition is not car's, so mixed's own costs
/// are what decided.
#[test]
fn with_a_free_hotel_everywhere_and_free_carriers_mixed_is_prw_dispatch_with_ewr_routing() {
    let small = read("labs/small.toml").replace("within_bench = 0.5", "within_bench = 0.0").replace("between_benches = 2.5", "between_benches = 0.0");
    let lab = format!("[[carrier]]\nname = \"Fleet\"\nkind = \"robot\"\ncount = 100\n{}", with_room(&small, "hotel = 5000"));
    assert_eq!(lab.matches("hotel = 5000").count(), 10, "every instrument that works on plates");
    for seed in [3, 5, 11] {
        let ((mixed, m), (_, c), (composed, e)) = (week(&*from_name("mixed"), &lab, seed), week(&*from_name("car"), &lab, seed), week(&Composed, &lab, seed));
        let carriers = composed.carriers.as_ref().expect("carriers");
        let hotels = carriers.hotels.expect("hotels");
        assert!(carriers.kinds.iter().all(|k| k.waited_minutes == 0.0 && k.holding_minutes == 0.0), "seed {seed}: {carriers:?}");
        assert!(hotels.full_minutes == 0.0 && 5000 > 3 * composed.experiments.len(), "seed {seed}: {hotels:?}");
        assert_eq!(mixed.completed, composed.completed);
        assert_eq!(m, e, "seed {seed}");
        assert_ne!(c, e, "seed {seed}: car decides otherwise on this week");
    }
}
