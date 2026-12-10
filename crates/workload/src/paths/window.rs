//! A step's place in time (issues #24, #23, #31): its name, the earliest it may be released, how
//! long after that it may still start before it is given up as EXPIRED, and the time it is due
//! to finish by. Every field is optional and declared by a file; a generated step has none.
//!
//! `release_at` is minutes after the experiment's submission: a step whose dependencies are done
//! earlier waits for it, its plates back in storage (`engine/core/release.rs`). `expires` and
//! `due` count from the step's scheduled release when it declares one ("finished within 24 h of
//! its 06:00 due time"), else from the instant it became ready ([`Window::anchor`]).

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct Window {
    /// What people call the step; results are grouped under it (`Results.by_step`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Minutes after the experiment's submission before which the step is not released.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release_at: Option<f64>,
    /// Minutes after the anchor by which the step must START, or it is skipped (expired).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires: Option<f64>,
    /// Minutes after the anchor by which the step should FINISH; a later finish counts late.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due: Option<f64>,
}

impl Window {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The absolute instant before which the step is not released, if it declares one.
    pub fn release(&self, submit: f64) -> Option<f64> {
        self.release_at.map(|r| submit + r)
    }

    /// Where `expires` and `due` count from: the scheduled release, else when it became ready.
    pub fn anchor(&self, submit: f64, ready: f64) -> f64 {
        self.release(submit).unwrap_or(ready)
    }

    /// The instant the step expires, when it declares `expires`.
    pub fn expiry(&self, submit: f64, ready: f64) -> Option<f64> {
        self.expires.map(|e| self.anchor(submit, ready) + e)
    }
}
