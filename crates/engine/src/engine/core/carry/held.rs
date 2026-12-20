//! BLOCKING and STOWING. A finished plate stays INSIDE the instrument that served it until a
//! carrier takes it away, and the instrument starts nothing else meanwhile (`Server::held`): the
//! cost of a late pickup, `Carriers::blocked_minutes`. It leaves when its carrier reaches it
//! (`Kind::Pickup`), when it goes into the chute, or when it is served in place again (Q3).
//!
//! A plate whose next step is not released yet, because it waits for another plate of its
//! experiment, does not wait inside the instrument, where a sibling that needs the same instrument
//! would never get in: it is STOWED, carried home to its storage, where it blocks nothing, and the
//! step it waits for leaves from there once every such plate is home. Storage holds nothing
//! inside: its robot puts a plate on its shelf.

use super::super::entry::{Entry, ExpId, Job, NodeId, Visit};
use super::super::progress::Ready;
use super::super::state::Core;
use crate::graph::STORAGE_TRAITS;

impl Core<'_> {
    /// The run at `node` ended for `batch`: their plates are inside it until carried off.
    pub(in super::super) fn hold_finished(&mut self, node: NodeId, batch: &[Entry]) {
        self.carry.leaving.clear();
        if !self.carry.on || self.graph.nodes[node].traits == STORAGE_TRAITS {
            return self.carry_freed(node);
        }
        if self.servers.list[node].held == 0 {
            self.carry.held_since.insert(node, self.now);
        }
        for e in batch {
            let plates: Vec<(ExpId, u16)> = self.plates_of(e).into_iter().map(|p| (e.exp, p)).collect();
            self.carry.inside.entry(node).or_default().extend(plates);
        }
        self.servers.list[node].held = self.carry.inside[&node].len() as u16;
    }

    /// Plate `plate` of `exp` left `node`, if it was inside (or in its hotel, `hotel.rs`): once
    /// none is inside, the instrument is free.
    pub(in super::super) fn unhold(&mut self, node: NodeId, exp: ExpId, plate: u16) {
        if self.off_shelf(node, exp, plate) {
            return;
        }
        let Some(inside) = self.carry.inside.get_mut(&node) else { return };
        let Some(at) = inside.iter().position(|&x| x == (exp, plate)) else { return };
        inside.swap_remove(at);
        self.servers.list[node].held = inside.len() as u16;
        if inside.is_empty() {
            self.carry.inside.remove(&node);
            self.carry.blocked_minutes += self.now - self.carry.held_since.remove(&node).unwrap_or(self.now);
            self.carry_freed(node);
            self.servers.touch(node);
        }
    }

    /// `plates` of `exp` leave `node` without a carrier (into the chute, or served in place).
    pub(in super::super) fn left_in_place(&mut self, node: NodeId, exp: ExpId, plates: &[u16]) {
        if self.carry.on {
            plates.iter().for_each(|&p| self.carry.leaving.push((node, exp, p)));
            plates.iter().for_each(|&p| self.unhold(node, exp, p));
        }
    }

    /// After the plan moved for `batch`: each of its plates that is not leaving `node` waits for a
    /// sibling, and goes home to wait.
    pub(in super::super) fn stow_waiting(&mut self, node: NodeId, batch: &[Entry]) {
        if !self.carry.on || self.graph.nodes[node].traits == STORAGE_TRAITS {
            return;
        }
        let stepped = batch.iter().filter(|e| matches!(e.visit, Visit::Process | Visit::Measure) && self.tracks.contains_key(&e.exp));
        let plates = stepped.flat_map(|e| self.plates_of(e).into_iter().map(|p| (e.exp, e.step, p)));
        let staying: Vec<(ExpId, u16, u16)> = plates.filter(|&(exp, _, p)| !self.carry.leaving.contains(&(node, exp, p))).collect();
        staying.into_iter().for_each(|(exp, step, p)| self.stow_home(exp, step, p, node));
    }

    fn stow_home(&mut self, exp: ExpId, step: u16, plate: u16, at: NodeId) {
        let home = self.home(exp, plate);
        self.carry.stowing.insert((exp, plate), ());
        let job = Job { exp, step, visit: Visit::Park, plate: Some(plate), plates: 1, time_sensitive: false, attempts: 0, from: at };
        let minutes = self.minutes_for(job, home);
        self.send(self.now + self.layout.transit(at, home), job, home, minutes);
    }

    /// A park finished at `home`: true when it was a plate stowed to wait for a sibling. The
    /// plate is at home now, and a step that waited for it leaves once all its plates are home.
    pub(in super::super) fn carry_stowed(&mut self, exp: ExpId, plate: u16, home: NodeId) -> bool {
        if self.carry.stowing.remove(&(exp, plate)).is_none() {
            return false;
        }
        self.tracks.get_mut(&exp).expect("admitted").moved(plate, home);
        let (now, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.carry.deferred).into_iter().partition(|(x, r)| *x == exp && !self.stowing_any(*x, r));
        self.carry.deferred = later;
        for (exp, mut ready) in now {
            ready.plates.iter_mut().for_each(|a| a.origin = self.tracks[&exp].location(a.plate));
            self.release(exp, ready);
        }
        true
    }

    /// A released step one of whose plates is still on its way home waits for it.
    pub(in super::super) fn defer_if_stowing(&mut self, exp: ExpId, ready: &Ready) -> bool {
        let wait = self.carry.on && self.stowing_any(exp, ready);
        if wait {
            self.carry.deferred.push((exp, ready.clone()));
        }
        wait
    }

    fn stowing_any(&self, exp: ExpId, ready: &Ready) -> bool {
        ready.plates.iter().any(|a| self.carry.stowing.contains_key(&(exp, a.plate)))
    }
}
