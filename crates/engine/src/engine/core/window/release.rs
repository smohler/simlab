//! RELEASE (issue #24): a step that declares `release_at` is not released before
//! `submit + release_at`, even when its dependencies are done.
//!
//! When such a step is ready early (`progress::Next::Wait`), each of its plates that is not
//! already in its own storage node goes back there: it travels home and the storage robot
//! serves it as a park (its return minutes), so the incubator, not the instrument it last
//! visited, is where it waits, and its next trip starts from there. At the release (a
//! `Kind::Release` event) the step goes on as any released step, routed from storage. If a
//! plate is still on its way home at the release, the step goes on when the last one arrives.
//!
//! The wait before the release is the protocol's, not the lab's: it is recorded as the plate's
//! `planned_wait`, excused from execution time, and never as a sync wait.

use super::super::entry::{ExpId, Job, NodeId, Visit};
use super::super::events::Kind;
use super::super::state::Core;
use super::Windows;

impl Windows {
    fn stow(&mut self, exp: ExpId, plate: u16) {
        self.stowing.insert((exp, plate), ());
        *self.outstanding.entry(exp).or_default() += 1;
    }

    /// Plate `plate` of `exp` reached storage: true when it was stowing for a release.
    fn stowed(&mut self, exp: ExpId, plate: u16) -> bool {
        if self.stowing.remove(&(exp, plate)).is_none() {
            return false;
        }
        let left = self.outstanding.get_mut(&exp).expect("a count for every stow");
        *left -= 1;
        true
    }

    fn settled(&self, exp: ExpId) -> bool {
        self.outstanding.get(&exp).is_none_or(|&n| n == 0)
    }
}

impl Core<'_> {
    /// Step `step` of `exp` waits for its release at `until`: its plates go home meanwhile.
    pub(in super::super) fn wait_for_release(&mut self, exp: ExpId, step: u16, until: f64) {
        let plates = self.exps.plan(exp).steps[step as usize].plates.clone();
        for plate in plates {
            let (at, home) = (self.tracks[&exp].location(plate), self.home(exp, plate));
            if at != home {
                self.stow(exp, step, plate, (at, home));
            }
        }
        self.events.push(until, Kind::Release(exp));
    }

    /// Plate `plate` travels from `at` to `home` and passes through its storage robot.
    fn stow(&mut self, exp: ExpId, step: u16, plate: u16, (at, home): (NodeId, NodeId)) {
        self.windows.stow(exp, plate);
        let job = Job { exp, step, visit: Visit::Park, plate: Some(plate), plates: 1, time_sensitive: false, attempts: 0, from: at };
        let minutes = self.minutes_for(job, home);
        self.send(self.now + self.layout.transit(at, home), job, home, minutes);
    }

    /// A park finished at `home` at `t`. True when it was a stow for a release: the plate now
    /// waits at home, and the step goes on if its release has come and no sibling is still away.
    pub(in super::super) fn stow_done(&mut self, park: Job, home: NodeId, t: f64) -> bool {
        let plate = park.plate.expect("a park carries one plate");
        if !self.windows.stowed(park.exp, plate) {
            return false;
        }
        self.tracks.get_mut(&park.exp).expect("admitted").stowed(plate, home, t);
        self.release_due(park.exp);
        true
    }

    /// A [`Kind::Release`] (or the last stow): whatever of `exp` is now due goes on.
    pub(in super::super) fn release_due(&mut self, exp: ExpId) {
        if !self.tracks.contains_key(&exp) || !self.windows.settled(exp) {
            return;
        }
        let next = self.tracks.get_mut(&exp).expect("checked").tick(self.now);
        self.follow(exp, next);
    }
}
