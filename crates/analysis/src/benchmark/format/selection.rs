//! Picking the best/worst result out of a comparison. Split out of `format.rs`
//! (task 7): that file reached 258 LOC against the 250 limit once the tie-break
//! landed. Behaviour-preserving move — `count_tied_efficiency`, `find_best_by`,
//! `find_worst_by`, `find_best_scheduler` and `find_worst_scheduler` are
//! unchanged, only relocated. `tied_suffix` and `beats` are new here.

use super::super::types::SchedulerResult;

pub(crate) fn count_tied_efficiency(results: &[SchedulerResult], best_value: f64) -> usize {
    results.iter().filter(|r| (r.execution_efficiency - best_value).abs() < 0.1).count()
}

/// `" [+N tied]"` for a scenario winner, or empty when it really did win alone.
/// Same tolerance as the `Best Efficiency` suffix in `format.rs`.
pub(crate) fn tied_suffix(results: &[SchedulerResult]) -> String {
    let best = find_best_scheduler(results);
    match count_tied_efficiency(results, best.execution_efficiency).saturating_sub(1) {
        0 => String::new(),
        n => format!(" [+{} tied]", n),
    }
}

pub(crate) fn find_best_by<F>(results: &[SchedulerResult], score_fn: F) -> &SchedulerResult
where
    F: Fn(&SchedulerResult) -> f64,
{
    results
        .iter()
        .max_by(|a, b| {
            score_fn(a)
                .partial_cmp(&score_fn(b))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .expect("no results")
}

pub(crate) fn find_worst_by<F>(results: &[SchedulerResult], score_fn: F) -> &SchedulerResult
where
    F: Fn(&SchedulerResult) -> f64,
{
    results
        .iter()
        .min_by(|a, b| {
            score_fn(a)
                .partial_cmp(&score_fn(b))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .expect("no results")
}

/// Ties break on the lowest name, not on `ALL_SCHEDULERS` position: a bare
/// `max_by` returns the LAST maximum, so a 24-way tie reported whichever name
/// happened to sit last in the table. Mirrors `dd76b1f`, which broke dispatch
/// ties on lowest id for the same reason.
pub(crate) fn find_best_scheduler(results: &[SchedulerResult]) -> &SchedulerResult {
    results
        .iter()
        .reduce(|best, r| if beats(r, best) { r } else { best })
        .expect("no results")
}

fn beats(candidate: &SchedulerResult, best: &SchedulerResult) -> bool {
    match candidate
        .execution_efficiency
        .partial_cmp(&best.execution_efficiency)
    {
        Some(std::cmp::Ordering::Greater) => true,
        Some(std::cmp::Ordering::Equal) => candidate.name < best.name,
        _ => false,
    }
}

pub(crate) fn find_worst_scheduler(results: &[SchedulerResult]) -> &SchedulerResult {
    results.iter().min_by(|a, b| a.execution_efficiency.partial_cmp(&b.execution_efficiency).unwrap()).unwrap()
}

#[cfg(test)]
mod tests;
