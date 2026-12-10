//! Time, as something the engine asks for rather than something it owns.
//!
//! The event loop held `let mut clock = 0.0_f64` and assigned to it directly
//! (`engine/runner.rs:67`). That is correct for a discrete-event sim and wrong
//! for a distributed one: under `cloud` a step that costs 3 simulated minutes
//! costs real wall time in a container, and nothing in the loop could express
//! the difference. Naming the read (`now`) and the write (`advance_to`) is the
//! whole of this module.
//!
//! `Virtual` is exactly today's behavior — S-18 adds `Real`, S-19 selects
//! between them.

/// The engine's access to time. Object-safe, for the same reason `Devices` is:
/// S-19 threads this as `&mut dyn Clock` so the choice is one construction site.
pub trait Clock {
    /// Current simulated time, in simulated minutes. Every implementation
    /// reports in these units — `Real` converts its wall-clock reading BACK, so
    /// the two levels stay comparable at all.
    fn now(&self) -> f64;

    /// Move to `t` simulated minutes.
    ///
    /// **Assigns, it does not advance to the maximum.** The loop's dispatch
    /// branch takes the chosen experiment's `entry_time`, which a reordering
    /// scheduler can place BEFORE the current instant; clamping here would
    /// change which experiments `enqueue_arrived` admits on the next pass and
    /// move every recorded baseline. The name is aspirational, the contract is
    /// assignment.
    fn advance_to(&mut self, t: f64);

    /// Has the run spent the REAL seconds it was given (S-114)? The engine stops
    /// admitting arrivals once this is true and drains what is already walking.
    ///
    /// The budget lives on the clock because a clock is the only thing that knows real
    /// elapsed time. Default `false`: a budget bounds the wall, and `Virtual` has no wall.
    fn exhausted(&self) -> bool {
        false
    }
}

/// Simulated minutes, never sleeps. The null transport for time.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Virtual {
    now: f64,
}

impl Clock for Virtual {
    fn now(&self) -> f64 {
        self.now
    }

    fn advance_to(&mut self, t: f64) {
        self.now = t;
    }
}

/// Wall-clock time, scaled. `time_factor` is the ONE conversion in the system:
/// real milliseconds per simulated minute.
///
/// The wall paces the run; it does not tell the run where it is. `now()` reports
/// the schedule (`target`), exactly as `Virtual` does, and `advance_to` is the
/// only place the wall is read. S-99: `now()` used to return
/// `start.elapsed() / time_factor`, which is the wall AND everything the process
/// spent that the schedule never accounted for — graph building, and under
/// `cloud` an HTTP round trip per operation. `runner.rs` feeds `now()` to
/// `enqueue_arrived`, which admits every event at or before it, so at
/// `--time-factor 1` (1 real ms per simulated minute) a 2 ms round trip advanced
/// admission by 2 simulated minutes and a 15 s fleet bring-up by a week: the
/// entire demand curve was admitted in the first tick. Arrivals admit on their
/// own timestamps.
///
/// Readings are in simulated minutes, so a metric off a `Real` run and a metric
/// off a `Virtual` run are the same quantity in the same unit — otherwise the two
/// levels could not be compared at all, which is the whole point of running one
/// against the other. With admission on the schedule they are now the SAME
/// number, and the only difference between the clocks is what the run costs in
/// real time.
///
/// Not available on wasm32: `Instant::now()` panics on
/// `wasm32-unknown-unknown`, which is why `engine/runner.rs` already cfg-gates
/// its progress timer. A browser has no business sleeping the event loop anyway.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug)]
pub struct Real {
    time_factor: f64,
    target: f64,
    start: std::time::Instant,
    /// Real seconds this run may spend, `None` for unbounded (S-114).
    budget: Option<std::time::Duration>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Real {
    /// `time_factor` <= 0 means **degenerate to `Virtual`**: no sleeping at all.
    /// That is not a special case bolted on — it is what "real time, scaled by
    /// zero" has to mean. Since S-99 the READING is `Virtual`'s at every factor,
    /// so this flag governs only the sleep.
    pub fn new(time_factor: f64) -> Self {
        Self { time_factor, target: 0.0, start: std::time::Instant::now(), budget: None }
    }

    /// Give the run a wall-clock budget in real seconds (S-114). Measured from the same
    /// `start` the sleeps are, so the budget covers everything the run spends — the
    /// pacing AND the wire, which is the half `--time-factor` cannot predict.
    ///
    /// `0` is UNBOUNDED, not "no time": every internal `fidelity::spec` caller that does not
    /// care about the wall passes 0, and 0-means-off is the same idiom the streams use
    /// (`*_max <= *_min` assigns nothing). A run allowed no seconds at all is not a request
    /// anybody makes, so overloading zero costs nothing and mistaking it strangles the run.
    pub fn within(self, budget_secs: u64) -> Self {
        let budget = (budget_secs > 0).then(|| std::time::Duration::from_secs(budget_secs));
        Self { budget, ..self }
    }

    /// NaN counts as degenerate: it would otherwise reach `from_secs_f64`, which
    /// panics on a non-finite argument.
    fn degenerate(&self) -> bool {
        self.time_factor.is_nan() || self.time_factor <= 0.0
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Clock for Real {
    fn now(&self) -> f64 {
        self.target
    }

    fn exhausted(&self) -> bool {
        self.budget.is_some_and(|b| self.start.elapsed() >= b)
    }

    /// Sleeps against an **absolute** deadline (`t * time_factor` since start),
    /// not an incremental one. `thread::sleep` only guarantees a lower bound, so
    /// summing per-step sleeps drifts long over a 10 080-minute week; measuring
    /// from `start` lets a late step be absorbed by the next.
    fn advance_to(&mut self, t: f64) {
        self.target = t;
        if self.degenerate() {
            return;
        }
        let due = std::time::Duration::from_secs_f64((t * self.time_factor / 1000.0).max(0.0));
        if let Some(rest) = due.checked_sub(self.start.elapsed()) {
            std::thread::sleep(rest);
        }
    }
}
