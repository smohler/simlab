//! A DECLARED lab: a `lab-manifest` file turned into a facility graph (`--lab`).
//!
//! The statistical facility derives its nodes from `bpa_num` × `ipb_num`, `dist_balance`
//! and `node_type_ratios`, and times them by trait bin. A declared lab takes all of that
//! from the manifest instead: one node per listed instrument, numbered bench by bench in
//! file order, each carrying its own name and its own processing time. Nothing else in
//! the walk changes — a node's identity is still its traits, so routing, rerouting and
//! every scheduler see exactly the structure they always have (an instrument's `type` narrows which
//! steps of its class it serves, `Node::serves`).
//!
//! The manifest states each instrument's class as `capacity` × `duration`, which IS
//! `NodeTraits` — nothing is inferred from what an instrument is called. Storage, where an
//! experiment starts and ends, is stated as `capacity = "storage"`, and trash, disposal, as
//! `capacity = "trash"`; the four classes of the 2×2 are processing. Measuring is a role, not a
//! class: a generated experiment is measured at the types the lab names (`[lab] measure`, of any
//! class), else at any Single/Long instrument, the same pool as incubation.

use std::path::Path;

use lab_manifest::{Capacity, Distribution, Duration, Instrument, Manifest, Timing};
/// A `[[zone]]` table, as the lab states it (`copies.rs`).
pub use lab_manifest::Zone;

use super::copies;
use super::{Graph, Node, NodeCapacity, NodeDuration, NodeTraits, STORAGE_TRAITS, TRASH_TRAITS};
use crate::distributions::{DistributionParams, DistributionType, TimingDistribution};
use crate::parameters::Parameters;

/// What the manifest named that the nodes do not carry.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct LabInfo {
    pub name: Option<String>,
    /// Bench names, indexed by `Node::bench`.
    pub benches: Vec<String>,
    /// Ids of the nodes whose manifest entry gave no `processing_time` and whose time
    /// therefore comes from the PARAMETERS (their bin's distribution) — a summary should say
    /// so, since another `-p` file would time them differently. Trash is not listed: its
    /// minute is fixed, whatever the parameters say.
    pub defaulted: Vec<usize>,
    /// The operators on shift, when the manifest states them (`[operators]`, issue #28).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub operators: Option<super::Crew>,
    /// The lab's `[[zone]]` tables: each zone's copies and batch limit (`copies.rs`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub zones: Vec<Zone>,
    /// The lab's `[[carrier]]` kinds (`carriers.rs`). Empty: as many carriers as needed,
    /// whenever needed, and a move takes only its transit.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub carriers: Vec<super::CarrierPool>,
    /// The types that perform a generated experiment's measurement (`[lab] measure`, #122); empty:
    /// any Single/Long instrument measures.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub measure: Vec<String>,
}

/// Read and validate a manifest, with the file named in any refusal — once: an unreadable
/// file's own message already starts with its path.
pub fn load(path: &Path) -> Result<Manifest, String> {
    lab_manifest::load(path).map_err(|e| match e {
        lab_manifest::Error::Io { .. } => e.to_string(),
        _ => refusal(path, e),
    })
}

fn refusal(path: &Path, why: impl std::fmt::Display) -> String {
    format!("lab manifest {}: {why}", path.display())
}

/// What a lab decides about the RUN, written onto its parameters: transit (when the
/// manifest states it), and the facility's scale.
///
/// Transit has to land here and not only on the edges: everything that reads `b2b_time` or
/// `i2i_time` from the parameters (the analyses, the report) rather than from an edge would
/// otherwise see a transit the lab does not have. `bpa_num` / `ipb_num` are the bench count
/// (every copy of a zone's benches counted) and the LARGEST bench, so nothing that still reads
/// them sees the 10x10 default; the instrument count itself is the graph's
/// (`engine::runner::metrics`).
pub fn apply(params: &mut Parameters, m: &Manifest) {
    if let Some(t) = m.transit.within_bench {
        params.i2i_time = t;
    }
    if let Some(t) = m.transit.between_benches {
        params.b2b_time = t;
    }
    params.bpa_num = m.benches.iter().map(|b| m.copies_of(b)).sum();
    params.ipb_num = m.benches.iter().map(|b| b.instruments.len()).max().unwrap_or(0);
}

impl Graph {
    /// [`load`] then [`Graph::from_lab`], with the file named whichever one refuses.
    pub fn from_lab_file(path: &Path, params: &Parameters) -> Result<Self, String> {
        Self::from_lab(&load(path)?, params).map_err(|why| refusal(path, why))
    }

    /// The declared facility. `Err` when the lab cannot be walked at all.
    /// A zone with `copies` is built that many times over (`copies.rs`).
    pub fn from_lab(m: &Manifest, params: &Parameters) -> Result<Self, String> {
        let built = copies::benches(m);
        let nodes: Vec<Node> = copies::instruments(&built).enumerate().map(|(id, (bench, at, inst))| zoned(node(id, bench, inst, params), at)).collect();
        walkable(&nodes)?;
        let mut graph = Self::from_nodes(nodes, params);
        graph.lab = Some(info(m, &built));
        Ok(graph)
    }
}

fn info(m: &Manifest, built: &[copies::Built]) -> LabInfo {
    let from_params = |i: &Instrument| i.processing_time.is_none() && i.capacity != Capacity::Trash;
    let defaulted = copies::instruments(built).enumerate().filter(|(_, (_, _, i))| from_params(i)).map(|(id, _)| id);
    LabInfo {
        name: m.lab.name.clone(),
        benches: built.iter().map(|b| b.name.clone()).collect(),
        defaulted: defaulted.collect(),
        operators: m.operators.as_ref().map(super::Crew::of),
        zones: m.zones.clone(),
        carriers: m.carriers.iter().map(|c| super::CarrierPool::of(c, built)).collect(),
        measure: m.lab.measure.clone().unwrap_or_default(),
    }
}

/// Every lab node carries a `processing`, its own or its bin's: a lab graph is then
/// uniformly declared, which is what lets `Graph::transfer_duration` scale between any
/// two of its instruments.
fn node(id: usize, bench: usize, inst: &Instrument, params: &Parameters) -> Node {
    let traits = traits_of(inst);
    let processing = inst.processing_time.as_ref().map(distribution).unwrap_or_else(|| bin(traits, params));
    let ops = super::NodeOps::of(inst);
    Node { id, bench, traits, name: Some(inst.name.clone()), processing: Some(processing), instrument_type: inst.instrument_type.clone(), ops }
}

/// `node` on the built bench `at`: its zone, and its copy's name and number.
fn zoned(mut node: Node, at: &copies::Built) -> Node {
    node.ops.zone = at.bench.zone.clone();
    node.ops.copy = at.copy;
    node.name = node.name.map(|n| copies::named(&n, at.copy));
    node
}

/// The stated class, one to one. `lab_manifest` refuses a `single`/`multi` instrument with
/// no `duration` and a `trash` one with any, so the `Short` fallback below is never taken
/// for a sample capacity — it is only the duration storage and trash always have
/// (`STORAGE_TRAITS`, `TRASH_TRAITS`).
pub fn traits_of(inst: &Instrument) -> NodeTraits {
    let capacity = match inst.capacity {
        Capacity::Single => NodeCapacity::SingleSample,
        Capacity::Multi => NodeCapacity::MultiSample,
        Capacity::Trash => NodeCapacity::Trash,
        Capacity::Storage => NodeCapacity::Storage,
    };
    let duration = match inst.duration {
        Some(Duration::Long) => NodeDuration::LongDuration,
        Some(Duration::Short) | None => NodeDuration::ShortDuration,
    };
    NodeTraits::new(capacity, duration)
}

/// Why a lab with no storage instrument is refused. A Single/Short instrument is a processing
/// instrument (a plate reader, say), so a lab that used one as its store is told so.
pub const NO_STORAGE: &str = "the lab has no storage instrument; every experiment starts and ends at one. State it as capacity = \"storage\" (e.g. { name = \"Hotel\", capacity = \"storage\" }): a single/short instrument is a processing instrument, not storage";

/// Storage, which every walk visits, and trash, without which no lab is run (user ruling,
/// 2026-11-30). The statistical builder repairs a facility missing one by converting a node
/// (`ensure_essentials`); a declared lab is the user's own statement, so it is refused instead
/// of quietly rewritten. A measurement station (a type `[lab] measure` names, else a Single/Long)
/// is NOT required here: only measured work needs one, and the work is not known yet. A generated
/// week measures every
/// experiment (`labweek::check_classes` refuses the lab then); an experiment file measures
/// every entry that does not say `"measure": []` (`protocol::scenario` refuses the first by
/// its index).
fn walkable(nodes: &[Node]) -> Result<(), String> {
    let has = |t: NodeTraits| nodes.iter().any(|n| n.traits == t);
    if !has(STORAGE_TRAITS) {
        return Err(NO_STORAGE.into());
    }
    if !has(TRASH_TRAITS) {
        return Err(super::NO_TRASH.into());
    }
    Ok(())
}

/// The parameters' distribution for a bin — what `NodeTraits::sample_processing_time`
/// draws from, as a value. Trash is the fixed 1.0 minute it is there.
fn bin(traits: NodeTraits, params: &Parameters) -> TimingDistribution {
    use NodeCapacity::{MultiSample, SingleSample, Storage, Trash};
    use NodeDuration::{LongDuration, ShortDuration};
    match (traits.capacity, traits.duration) {
        (Storage, _) => params.storage_time.clone(),
        (SingleSample, ShortDuration) => params.single_short_time.clone(),
        (SingleSample, LongDuration) => params.single_long_time.clone(),
        (MultiSample, ShortDuration) => params.multi_short_time.clone(),
        (MultiSample, LongDuration) => params.multi_long_time.clone(),
        (Trash, _) => TimingDistribution::constant(1.0),
    }
}

/// The manifest's timing in the simulator's own types. Same parameterizations throughout
/// (`sim::sampling`), except that the manifest's exponential states a mean and this one a
/// rate. Public because an experiment file's step states its `duration` in the same forms
/// (`protocol::format::Step`), and its plan draws it with the same sampler.
pub fn distribution(t: &Timing) -> TimingDistribution {
    let d = match t {
        Timing::Fixed(v) => return TimingDistribution::constant(*v),
        Timing::Distribution(d) => d,
    };
    let (dist_type, params) = match *d {
        Distribution::Normal { mean, std_dev } => (DistributionType::Normal, DistributionParams::Normal { mean, std_dev }),
        Distribution::Uniform { min, max } => (DistributionType::Uniform, DistributionParams::Uniform { min, max }),
        Distribution::LogNormal { mu, sigma } => (DistributionType::LogNormal, DistributionParams::LogNormal { mu, sigma }),
        Distribution::Exponential { mean } => (DistributionType::Exponential, DistributionParams::Exponential { lambda: 1.0 / mean }),
        Distribution::Gamma { shape, scale } => (DistributionType::Gamma, DistributionParams::Gamma { shape, scale }),
        Distribution::Beta { alpha, beta, min, max } => (DistributionType::Beta, DistributionParams::Beta { alpha, beta, min, max }),
    };
    TimingDistribution::Full { dist_type, params }
}

#[cfg(test)]
#[path = "labtests.rs"]
mod tests;
