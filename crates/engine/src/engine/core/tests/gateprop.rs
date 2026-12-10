//! Storage is never over capacity, whatever the rule picks: a seeded random week of arrivals
//! (some larger than the whole facility), random admission picks and random per-plate releases,
//! with the pool and an independent count of held plates checked after every operation. Every
//! experiment is admitted and finishes, so the gate never deadlocks.

use crate::engine::core::{Admission, Asks, ExpId, Gate, NodeId, Slots};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

/// The gate and pool, and what the test counts on its own: each experiment's held slots and
/// how many of its plates are still to return.
struct World {
    gate: Gate,
    slots: Slots,
    plates: Vec<usize>,
    held: Vec<Vec<NodeId>>,
    left: Vec<usize>,
    rng: StdRng,
}

impl World {
    fn arrive(&mut self) {
        let n = self.rng.gen_range(1..=9);
        self.gate.arrive(self.plates.len());
        self.plates.push(n);
        self.held.push(Vec::new());
        self.left.push(n);
    }

    fn admit_all(&mut self) {
        while let Some(a) = self.next() {
            self.take(a);
        }
    }

    fn next(&mut self) -> Option<Admission> {
        let (plates, rng) = (&self.plates, &mut self.rng);
        let mut pick = |backlog: &[ExpId], _: usize| rng.gen_range(0..backlog.len());
        self.gate.next(&self.slots, &mut Asks { plates: &|e| plates[e], pick: &mut pick, may: &|_| true, room: &|_| usize::MAX })
    }

    fn take(&mut self, a: Admission) {
        for _ in 0..a.slotted {
            let free = self.slots.free_nodes();
            let node = free[self.rng.gen_range(0..free.len())];
            self.slots.take(node);
            self.held[a.exp].push(node);
        }
    }

    /// One held plate, chosen at random, returns; its experiment leaves when none is left.
    fn release(&mut self) {
        let holders: Vec<ExpId> = (0..self.held.len()).filter(|&e| !self.held[e].is_empty()).collect();
        let Some(&e) = holders.get(self.rng.gen_range(0..holders.len().max(1))) else { return };
        let node = self.held[e].swap_remove(0);
        self.left[e] -= 1;
        if let Some(owed) = self.gate.release(&mut self.slots, node) {
            self.held[owed].push(node);
        }
        if self.left[e] == 0 {
            self.gate.leave();
        }
    }

    fn check(&self) {
        let held: usize = self.held.iter().map(Vec::len).sum();
        assert!(self.slots.in_use() <= self.slots.total(), "over capacity: {} of {}", self.slots.in_use(), self.slots.total());
        assert_eq!(self.slots.in_use(), held, "the pool and the plates holding slots disagree");
    }
}

#[test]
fn storage_is_never_over_capacity_and_everyone_gets_in() {
    for seed in 0..20 {
        let rng = StdRng::seed_from_u64(seed);
        let mut w = World { gate: Gate::default(), slots: Slots::new(vec![0, 1], 3), plates: Vec::new(), held: Vec::new(), left: Vec::new(), rng };
        for _ in 0..400 {
            if w.plates.len() < 120 && w.rng.gen_bool(0.4) { w.arrive() } else { w.release() }
            w.admit_all();
            w.check();
        }
        while w.left.iter().any(|&l| l > 0) || !w.gate.backlog().is_empty() {
            w.release();
            w.admit_all();
            w.check();
        }
        assert_eq!((w.slots.in_use(), w.gate.in_system()), (0, 0), "seed {seed}: everything returned");
    }
}
