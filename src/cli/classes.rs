//! The class check at the CLI's door (slice 2-refusal): a lab that cannot do the work the
//! parameters ask for is refused by name, never run. A single run errors out with exit 1 like
//! its neighbours; a sweep SKIPS the impossible point and says so in one line.

use simlab::labweek;
use simlab::parameters::Parameters;

/// A single run's refusal: the reason on stderr, exit 1.
pub fn require(p: &Parameters) {
    if let Err(e) = labweek::check_layout(p) {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

/// A sweep point's refusal: one line naming the point, true when it must be skipped.
pub fn skipped(point: &str, p: &Parameters) -> bool {
    let Err(e) = labweek::check_layout(p) else { return false };
    eprintln!("Skipping {point}: {e}");
    true
}
