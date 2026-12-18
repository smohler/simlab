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
