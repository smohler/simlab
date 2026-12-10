/// Profiling utilities for detailed timing analysis during simulation
use std::collections::HashMap;

#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

pub struct SectionTimer {
    sections: HashMap<&'static str, Vec<f64>>,
    #[cfg(not(target_arch = "wasm32"))]
    current: Option<(&'static str, Instant)>,
    #[cfg(target_arch = "wasm32")]
    current: Option<(&'static str, ())>,
}

impl SectionTimer {
    pub fn new() -> Self {
        Self {
            sections: HashMap::new(),
            current: None,
        }
    }

    pub fn start(&mut self, section: &'static str) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some((prev_section, prev_start)) = self.current.take() {
                let elapsed = prev_start.elapsed().as_secs_f64();
                self.sections.entry(prev_section).or_default().push(elapsed);
            }
            self.current = Some((section, Instant::now()));
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.current = Some((section, ()));
        }
    }

    pub fn stop(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some((section, start)) = self.current.take() {
                let elapsed = start.elapsed().as_secs_f64();
                self.sections.entry(section).or_default().push(elapsed);
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.current = None;
        }
    }

    pub fn report(&self) -> String {
        let mut lines = vec!["=== Profiling Report ===".to_string()];
        let mut sections: Vec<_> = self.sections.iter().collect();
        sections.sort_by_key(|(name, _)| *name);

        for (name, times) in sections {
            let total: f64 = times.iter().sum();
            let count = times.len();
            let avg = total / count as f64;
            let pct = self.share_of_total(total);
            lines.push(format!(
                "{:30} {:8.3}s ({:5.1}%) [{} calls, {:.4}s avg]",
                name, total, pct, count, avg
            ));
        }

        lines.push(format!("Total: {:.3}s", self.total_time()));
        lines.join("\n")
    }

    fn total_time(&self) -> f64 {
        self.sections.values().flat_map(|v| v.iter()).sum()
    }

    /// Percentage `total` is of the whole run. Guards the empty-timer case:
    /// `total_time()` is 0.0 before any section is recorded, and `0.0 / 0.0`
    /// rendered every line as `NaN%`.
    fn share_of_total(&self, total: f64) -> f64 {
        let all = self.total_time();
        if all > 0.0 { total / all * 100.0 } else { 0.0 }
    }
}

impl Default for SectionTimer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_timer_reports_no_nan() {
        let report = SectionTimer::new().report();
        assert!(!report.contains("NaN"), "empty timer reported NaN: {}", report);
    }

    #[test]
    fn share_of_total_is_zero_when_nothing_recorded() {
        assert_eq!(SectionTimer::new().share_of_total(0.0), 0.0);
    }

    #[test]
    fn recorded_sections_appear_in_the_report() {
        let mut t = SectionTimer::new();
        t.start("demand");
        t.start("graph");
        t.stop();
        let report = t.report();
        assert!(report.contains("demand"), "missing demand: {}", report);
        assert!(report.contains("graph"), "missing graph: {}", report);
        assert!(!report.contains("NaN"), "reported NaN: {}", report);
    }

    #[test]
    fn shares_of_recorded_sections_sum_to_100() {
        let mut t = SectionTimer::new();
        t.start("a");
        // Something the clock can actually see. Two back-to-back `Instant::now()` calls
        // can read equal under a loaded machine, and this test wants a nonzero total
        // (0/0 is the case `share_of_total` guards, tested separately) — it went red
        // exactly once, in a full parallel run, and passed alone.
        std::thread::sleep(std::time::Duration::from_millis(1));
        t.start("b");
        t.stop();
        let total = t.total_time();
        assert!(total > 0.0, "no time recorded");
        assert!((t.share_of_total(total) - 100.0).abs() < 1e-9);
    }

    #[test]
    fn stop_without_start_is_a_noop() {
        let mut t = SectionTimer::new();
        t.stop();
        assert_eq!(t.total_time(), 0.0);
    }
}
