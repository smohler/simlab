//! A zone's COPIES (`[[zone]] copies = N`), built. Each bench of such a zone is built N times, in
//! place in file order (`Cell` becomes `Cell 1`, `Cell 2`, ... `Cell N`, before the next bench of
//! the file), and each instrument on copy k is named with the same ` k` suffix (`Reader 2`). Every
//! instrument of copy k carries `NodeOps::copy = Some(k)`, counted from 1, beside its zone's name:
//! the copy is a distinct concrete zone, and an experiment of the zone is placed in one of them
//! (the engine's `cells`). A bench of a zone with one copy, or of no zone, is built once, named as
//! written, with no copy: exactly the graph a lab without `[[zone]]` builds.

use lab_manifest::{Bench, Instrument, Manifest};

/// One bench as built: its name, its copy (none when built once), and what the file says of it.
pub(super) struct Built<'a> {
    pub name: String,
    pub copy: Option<u16>,
    pub bench: &'a Bench,
}

/// Every bench as built, copies in place.
pub(super) fn benches(m: &Manifest) -> Vec<Built<'_>> {
    m.benches.iter().flat_map(|b| copies(b, m.copies_of(b))).collect()
}

fn copies(bench: &Bench, n: usize) -> Vec<Built<'_>> {
    if n <= 1 {
        return vec![Built { name: bench.name.clone(), copy: None, bench }];
    }
    let copy = |k: usize| u16::try_from(k).expect("the instrument ceiling bounds the copies");
    (1..=n).map(|k| Built { name: format!("{} {k}", bench.name), copy: Some(copy(k)), bench }).collect()
}

/// Every instrument as built, with its built bench's index, bench by bench.
pub(super) fn instruments<'a>(built: &'a [Built<'a>]) -> impl Iterator<Item = (usize, &'a Built<'a>, &'a Instrument)> {
    built.iter().enumerate().flat_map(|(b, at)| at.bench.instruments.iter().map(move |i| (b, at, i)))
}

/// `name` on copy `copy`: suffixed with it, or as written.
pub(super) fn named(name: &str, copy: Option<u16>) -> String {
    copy.map_or_else(|| name.to_string(), |k| format!("{name} {k}"))
}
