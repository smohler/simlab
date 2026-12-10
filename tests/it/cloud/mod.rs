//! The cloud edge: the feature's link guard, the local/cloud transport equivalence and the
//! signal teardown. What the fleet hands each container is pinned by the bridge's
//! `cluster/manifesttests.rs`.

mod canceltear;
mod equivalence;
mod featureguard;
