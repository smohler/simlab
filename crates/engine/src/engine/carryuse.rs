//! What the carriers did over a run (`[[carrier]]`, `core/carry`), in `Results.carriers`: kept out
//! of `types.rs`, which is at its length limit.

/// The carriers over a run: each kind's work, and the deliveries that came late.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct Carriers {
    /// One row per `[[carrier]]` kind, in the file's order.
    pub kinds: Vec<CarrierUse>,
    /// Deliveries that found their instrument idle with nobody waiting, and the minutes it had
    /// stood so, since it freed or since the move was asked for, the later.
    pub late_deliveries: usize,
    pub late_minutes: f64,
    /// Minutes instruments held a finished plate no carrier had yet taken away, starting nothing
    /// (the cost of a late pickup), summed over instruments.
    pub blocked_minutes: f64,
    /// The same figures per finished experiment (`Carriers::counted`).
    pub per_experiment: PerExperiment,
}

/// One kind of carrier over a run: its units, the trips they made, the minutes they were busy
/// (travelling, or holding a plate at a door) and that as a share of their working minutes (`count`
/// x the minutes on shift in the run), the minutes they held a plate at a door that had no room
/// for it (the cost of arriving early), and the minutes moves waited for one of them.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct CarrierUse {
    pub name: String,
    pub kind: String,
    pub count: usize,
    pub moves: usize,
    pub busy_minutes: f64,
    pub working_minutes: f64,
    pub busy_pct: f64,
    pub holding_minutes: f64,
    pub waited_minutes: f64,
}

/// The carrier figures per finished experiment, read off [`Carriers`] (`Carriers::counted`):
/// late deliveries and their minutes, minutes units held plates at doors, minutes instruments were
/// blocked by finished plates, and the busiest kind's busy share of its working minutes. Shown as
/// measured; no figure is graded.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize)]
pub struct PerExperiment {
    pub late_deliveries: f64,
    pub late_minutes: f64,
    pub holding_minutes: f64,
    pub blocked_minutes: f64,
    pub busiest_pct: f64,
}

impl Carriers {
    /// Minutes units held plates at doors, over every kind.
    pub fn holding_minutes(&self) -> f64 {
        self.kinds.iter().map(|k| k.holding_minutes).sum()
    }

    /// The busiest kind's busy share of its working minutes (0 with no kind).
    pub fn busiest_pct(&self) -> f64 {
        self.kinds.iter().map(|k| k.busy_pct).fold(0.0, f64::max)
    }

    /// The run's carriers with their figures per experiment, over `experiments` finished ones
    /// (the totals when none finished).
    pub fn counted(self, experiments: usize) -> Self {
        let n = experiments.max(1) as f64;
        let (late_deliveries, late_minutes) = (self.late_deliveries as f64 / n, self.late_minutes / n);
        let per_experiment = PerExperiment { late_deliveries, late_minutes, holding_minutes: self.holding_minutes() / n, blocked_minutes: self.blocked_minutes / n, busiest_pct: self.busiest_pct() };
        Self { per_experiment, ..self }
    }
}
