//! The carrier measures as text (`Results.carriers`, absent on a lab without `[[carrier]]`): where a
//! carrier lab's time goes, for the CLI's summary and its rule comparison. Measured, not graded:
//! no figure has a pass mark. A lab without carriers gets no line at all.

use crate::engine::{Carriers, HotelUse, Results};

/// The run's carrier lines: the totals, the same per finished experiment, and one line per kind.
pub fn summary(r: &Results) -> Vec<String> {
    let Some(c) = &r.carriers else { return Vec::new() };
    let p = c.per_experiment;
    let mut lines = vec![
        format!("Carriers:        {} late deliveries ({:.0} min late), {:.0} min holding at doors, {:.0} min blocked by finished plates", c.late_deliveries, c.late_minutes, c.holding_minutes(), c.blocked_minutes),
        format!("  per experiment: {:.2} late deliveries ({:.1} min late), {:.1} min holding, {:.1} min blocked", p.late_deliveries, p.late_minutes, p.holding_minutes, p.blocked_minutes),
    ];
    lines.extend(c.kinds.iter().map(|k| format!("  {} ({} x{}): {} moves, busy {:.1}% of {:.0} working min, {:.0} min holding, moves waited {:.0} min", k.name, k.kind, k.count, k.moves, k.busy_pct, k.working_minutes, k.holding_minutes, k.waited_minutes)));
    lines.extend(c.hotels.map(hotels));
    lines
}

/// The hotels' line, on a lab whose instruments state any.
fn hotels(h: HotelUse) -> String {
    format!("  hotels ({} instruments, {} slots): full {:.0} min, {} arm moves ({:.1} min), {} swaps", h.instruments, h.slots, h.full_minutes, h.arm_moves, h.arm_minutes, h.swaps)
}

/// A rule comparison's carrier table, one row per rule in the order given; nothing when no rule
/// ran with carriers.
pub fn comparison(rows: &[&(String, Results)]) -> Vec<String> {
    if rows.iter().all(|(_, r)| r.carriers.is_none()) {
        return Vec::new();
    }
    let mut lines = vec![
        String::new(),
        "Carriers, per experiment (busiest: the busiest kind's share of its working minutes)".to_string(),
        "Scheduler | Late | Late min | Holding | Blocked | Busiest".to_string(),
        "----------|------|----------|---------|---------|--------".to_string(),
    ];
    lines.extend(rows.iter().filter_map(|(name, r)| r.carriers.as_ref().map(|c| row(name, c))));
    lines
}

fn row(name: &str, c: &Carriers) -> String {
    let p = c.per_experiment;
    format!("{name:<9} | {:>4.2} | {:>8.1} | {:>7.1} | {:>7.1} | {:>6.1}%", p.late_deliveries, p.late_minutes, p.holding_minutes, p.blocked_minutes, p.busiest_pct)
}
