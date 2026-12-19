//! Test-only problems: two small days solvable by hand, and seeded random days.

use simlab_planning::{After, Key, Op, Problem, Status, Timetable, Visit};

pub fn key(exp: usize, step: u16, visit: Visit, plate: Option<u16>) -> Key {
    Key { exp, step, visit, plate }
}

/// An open operation on `on`, after `after` (`(op, travel)`).
pub fn op(key: Key, on: &[(usize, f64)], after: &[(usize, bool)], home: Option<usize>) -> Op {
    let after = after.iter().map(|&(op, travel)| After { op, travel }).collect();
    Op { key, on: on.to_vec(), release: 0.0, after, home, status: Status::Open }
}

/// One plate of experiment `exp`: out of storage (node 0, 1 min), 10 min on node 1 (bench 0, near
/// storage) or node 2 (bench 1, far), back to storage. Ops `3 * exp ..`.
fn plate(exp: usize) -> Vec<Op> {
    let b = 3 * exp;
    vec![
        op(key(exp, 0, Visit::Retrieve, Some(0)), &[(0, 1.0)], &[], None),
        op(key(exp, 0, Visit::Process, Some(0)), &[(1, 10.0), (2, 10.0)], &[(b, true)], None),
        op(key(exp, 0, Visit::Return, Some(0)), &[(0, 1.0)], &[(b + 1, true)], Some(b)),
    ]
}

/// Two such plates; transit 1 min within a bench, 5 between. By hand: one plate goes far and is
/// retrieved first (ends 1 + 5 + 10 + 5 + 1 = 22), the other near (retrieved at 1, ends 15):
/// makespan 22, total 37. Both near: 14 and 24. Nothing beats 22, since the far plate takes 22
/// from its retrieval; and the total cannot go under 37 (near 14 + far 23, or 15 + 22).
pub fn near_far() -> Problem {
    Problem { now: 0.0, benches: vec![0, 0, 1], within: 1.0, between: 5.0, ops: [plate(0), plate(1)].concat(), down: Default::default() }
}

/// `near_far` at minute 3: both retrievals done (0-1 and 1-2), plate 0 on its way to node 2, node
/// 1 down until 25. By hand: plate 0 on node 2 from 6 to 16, then plate 1 there 16-26 (on node 1
/// it could start only at 25), returns 21-22 and 31-32: makespan 32.
pub fn replan() -> Problem {
    let mut p = near_far();
    p.now = 3.0;
    p.fix(0, 0, 0.0, 1.0);
    p.fix(3, 0, 1.0, 2.0);
    p.bind(1, 2);
    p.down.insert(1, 25.0);
    p
}

/// `near_far` at minute 3, both retrievals done, after a failure moved plate 0's step off node 1
/// (down until 25): it stands AT node 1, so on node 2 it starts no earlier than 3 + 5 = 8, later
/// than its retrieval and the transit from storage allow (6).
pub fn moved() -> Problem {
    let mut p = near_far();
    p.now = 3.0;
    p.fix(0, 0, 0.0, 1.0);
    p.fix(3, 0, 1.0, 2.0);
    p.ops[1].status = Status::At(1);
    p.down.insert(1, 25.0);
    p
}

/// A small deterministic generator (no rand dependency for a test fixture).
struct Lcg(u64);

impl Lcg {
    fn next(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }
}

/// `exps` experiments of 1-2 plates and 1-3 steps each (a step on two plates is sometimes one
/// group operation), on storage nodes 0-1 and instruments 2-8 over three benches.
pub fn random_day(seed: u64, exps: usize) -> Problem {
    let mut rng = Lcg(seed);
    let mut ops = Vec::new();
    for e in 0..exps {
        experiment(&mut rng, &mut ops, e);
    }
    Problem { now: 0.0, benches: vec![0, 1, 0, 0, 1, 1, 2, 2, 2], within: 0.5, between: 2.3, ops, down: Default::default() }
}

const STORAGE: &[(usize, f64)] = &[(0, 1.0), (1, 1.0)];

fn experiment(rng: &mut Lcg, ops: &mut Vec<Op>, e: usize) {
    let plates = 1 + rng.next(2) as u16;
    let homes: Vec<usize> = (0..plates).map(|p| push(ops, op(key(e, 0, Visit::Retrieve, Some(p)), STORAGE, &[], None))).collect();
    let mut last = homes.clone();
    for step in 1..=1 + rng.next(3) as u16 {
        let on = instruments(rng);
        let k = key(e, step, Visit::Process, None);
        last = if plates == 2 && rng.next(3) == 0 { vec![group(ops, k, &on, &last); 2] } else { each(ops, k, &on, &last) };
    }
    for (p, (&l, &h)) in last.iter().zip(&homes).enumerate() {
        ops.push(op(key(e, 99, Visit::Return, Some(p as u16)), STORAGE, &[(l, true)], Some(h)));
    }
}

fn push(ops: &mut Vec<Op>, o: Op) -> usize {
    ops.push(o);
    ops.len() - 1
}

/// 1-3 instruments of 2-8 (distinct, ascending), each 1.0-15.9 minutes.
fn instruments(rng: &mut Lcg) -> Vec<(usize, f64)> {
    let mut on: Vec<(usize, f64)> = (0..1 + rng.next(3)).map(|_| (2 + rng.next(7) as usize, 1.0 + rng.next(150) as f64 / 10.0)).collect();
    on.sort_by_key(|x| x.0);
    on.dedup_by_key(|x| x.0);
    on
}

/// One operation for the step's whole group: both plates travel to it.
fn group(ops: &mut Vec<Op>, k: Key, on: &[(usize, f64)], last: &[usize]) -> usize {
    push(ops, op(k, on, &last.iter().map(|&a| (a, true)).collect::<Vec<_>>(), None))
}

/// One operation per plate, each after every plate's previous one (the step's sync), only its
/// own plate travelling.
fn each(ops: &mut Vec<Op>, k: Key, on: &[(usize, f64)], last: &[usize]) -> Vec<usize> {
    let plate = |p: usize| Key { plate: Some(p as u16), ..k };
    let after = |p: usize| last.iter().enumerate().map(|(q, &a)| (a, q == p)).collect::<Vec<_>>();
    (0..last.len()).map(|p| push(ops, op(plate(p), on, &after(p), None))).collect()
}

/// Each open operation's end in `t`: its start plus its minutes where it is placed.
fn ends(p: &Problem, t: &Timetable) -> Vec<(usize, f64)> {
    let index = p.index();
    let placed = t.sequences.iter().flat_map(|(&n, seq)| seq.iter().map(move |e| (n, e)));
    placed.map(|(n, e)| (p.ops[index[&e.key]].key.exp, e.start.expect("timed") + p.ops[index[&e.key]].minutes(n).expect("eligible"))).collect()
}

/// When the last operation of `t` ends.
pub fn makespan(p: &Problem, t: &Timetable) -> f64 {
    ends(p, t).into_iter().map(|e| e.1).fold(0.0, f64::max)
}

/// The sum of each experiment's last end in `t` (with the fixed work's ends).
pub fn total(p: &Problem, t: &Timetable) -> f64 {
    let mut last = std::collections::BTreeMap::new();
    let fixed = p.ops.iter().filter_map(|o| if let Status::Fixed { end, .. } = o.status { Some((o.key.exp, end)) } else { None });
    for (e, end) in ends(p, t).into_iter().chain(fixed) {
        let l = last.entry(e).or_insert(0.0_f64);
        *l = l.max(end);
    }
    last.values().sum()
}
