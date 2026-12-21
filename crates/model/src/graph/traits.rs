/// Node capacity classification: single or multi-sample processing, or one of the two roles
/// outside the 2×2 that work on no plate: storage, where every experiment starts and ends, and
/// trash. Storage is its own capacity, never a stand-in class: a Single/Short instrument (a plate
/// reader that reads one plate in minutes) is a processing instrument like any other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeCapacity {
    SingleSample,
    MultiSample,
    Trash,
    Storage,
}

/// Node duration classification: short or long processing time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeDuration {
    ShortDuration,
    LongDuration,
}

/// Trait-based node classification combining capacity and duration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct NodeTraits {
    pub capacity: NodeCapacity,
    pub duration: NodeDuration,
}

/// What an instrument is for, read off its capacity alone: storage, trash, or processing. Whether
/// a Single/Long visit is a measurement or an incubation is a property of the route, never of the
/// node (see [`MEASUREMENT_TRAITS`]), so there is no measurement role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeRole {
    Storage,
    Processing,
    Trash,
}

impl NodeTraits {
    pub const fn new(capacity: NodeCapacity, duration: NodeDuration) -> Self {
        Self { capacity, duration }
    }

    const fn capacity_name(&self) -> &'static str {
        match self.capacity {
            NodeCapacity::SingleSample => "Single",
            NodeCapacity::MultiSample => "Multi",
            NodeCapacity::Trash => "Trash",
            NodeCapacity::Storage => "Storage",
        }
    }

    const fn duration_name(&self) -> &'static str {
        match self.duration {
            NodeDuration::ShortDuration => "Short",
            NodeDuration::LongDuration => "Long",
        }
    }

    /// Display name for this trait combination: capacity x duration for the four processing
    /// classes, and storage and trash, which work on no plate, by their role alone.
    pub fn display_name(&self) -> String {
        match self.capacity {
            NodeCapacity::Storage | NodeCapacity::Trash => self.capacity_name().to_string(),
            _ => format!("{}/{}", self.capacity_name(), self.duration_name()),
        }
    }

    /// Whether this is storage, where every experiment starts and ends: stated by the lab
    /// (`capacity = "storage"`), never read off a Single/Short class.
    pub const fn is_storage(&self) -> bool {
        matches!(self.capacity, NodeCapacity::Storage)
    }

    /// Get processing duration for this node type.
    pub fn processing_time(&self, params: &crate::parameters::Parameters) -> f64 {
        use NodeCapacity::*;
        match self.capacity {
            SingleSample => self.processing_time_single(params),
            Storage => params.storage_time.mean(),
            MultiSample => self.processing_time_multi(params),
            Trash => 1.0,
        }
    }

    fn processing_time_single(&self, params: &crate::parameters::Parameters) -> f64 {
        use NodeDuration::*;
        match self.duration {
            ShortDuration => params.single_short_time.mean(),
            LongDuration => params.single_long_time.mean(),
        }
    }

    fn processing_time_multi(&self, params: &crate::parameters::Parameters) -> f64 {
        use NodeDuration::*;
        match self.duration {
            ShortDuration => params.multi_short_time.mean(),
            LongDuration => params.multi_long_time.mean(),
        }
    }

    /// Sample processing duration from distribution for this node type.
    pub fn sample_processing_time(
        &self,
        params: &crate::parameters::Parameters,
        rng: &mut impl rand::Rng,
    ) -> f64 {
        use NodeCapacity::*;
        match self.capacity {
            SingleSample => self.sample_time_single(params, rng),
            Storage => params.storage_time.sample(rng),
            MultiSample => self.sample_time_multi(params, rng),
            Trash => 1.0,
        }
    }

    fn sample_time_single(
        &self,
        params: &crate::parameters::Parameters,
        rng: &mut impl rand::Rng,
    ) -> f64 {
        use NodeDuration::*;
        match self.duration {
            ShortDuration => params.single_short_time.sample(rng),
            LongDuration => params.single_long_time.sample(rng),
        }
    }

    fn sample_time_multi(
        &self,
        params: &crate::parameters::Parameters,
        rng: &mut impl rand::Rng,
    ) -> f64 {
        use NodeDuration::*;
        match self.duration {
            ShortDuration => params.multi_short_time.sample(rng),
            LongDuration => params.multi_long_time.sample(rng),
        }
    }

    /// What this instrument is for: storage, trash, or processing (all four classes of the 2x2).
    pub fn role(&self) -> NodeRole {
        match self.capacity {
            NodeCapacity::Storage => NodeRole::Storage,
            NodeCapacity::Trash => NodeRole::Trash,
            NodeCapacity::SingleSample | NodeCapacity::MultiSample => NodeRole::Processing,
        }
    }
}

/// Standard storage node traits (experiments start and end here). Its minutes default to
/// `storage_time`; its duration is only a placeholder, read by nothing.
pub const STORAGE_TRAITS: NodeTraits = NodeTraits {
    capacity: NodeCapacity::Storage,
    duration: NodeDuration::ShortDuration,
};

/// Single/Short: a processing class (a plate reader that reads one plate in minutes), not
/// storage. Its minutes default to `single_short_time`; storage has its own, `storage_time`.
pub const SINGLE_SHORT_TRAITS: NodeTraits = NodeTraits {
    capacity: NodeCapacity::SingleSample,
    duration: NodeDuration::ShortDuration,
};

/// The DEFAULT measurement class: where a generated experiment is measured when the lab names no
/// measuring types. Measuring is a role, not a class; a lab that states `[lab] measure` measures
/// on those types, of any class (`paths::plan::measured`).
///
/// Byte-identical to `DEFAULT_PROCESSING_TYPES[3]`, the incubator bin, and deliberately: an
/// instrument's identity in this facility IS its traits, so ONE Single/Long pool serves both
/// a measurement and an incubation hold. `pick_reroute` (`paths/visit.rs`) filters on
/// `traits ==`, so a failed incubator can be replaced by a measurement station and the
/// reverse — a single-sample long-duration hold either way. Which of the two a visit is, is a
/// property of the ROUTE, and three places read it there rather than off the node:
/// `Operation::measuring` names the wire operation (S-126, set at `paths/endpoints.rs`
/// alone), and `plan::processing_slice` + `builder::declared::processing_steps` slice a
/// declared DAG by INDEX because a kind test cannot tell a processing stage from a fixed one.
///
/// Separating them would mean another class in `node_type_ratios` and in the cloud protocol,
/// which moves every recorded baseline. S-137 ruled against it: the walk already carries what
/// the type would say.
pub const MEASUREMENT_TRAITS: NodeTraits = NodeTraits {
    capacity: NodeCapacity::SingleSample,
    duration: NodeDuration::LongDuration,
};

/// Standard trash node traits (disposal is instantaneous).
pub const TRASH_TRAITS: NodeTraits = NodeTraits {
    capacity: NodeCapacity::Trash,
    duration: NodeDuration::ShortDuration,
};

/// Default processing node types (can be any combination).
/// Includes liquid handlers (MultiSample) and incubators (SingleSample/LongDuration).
pub const DEFAULT_PROCESSING_TYPES: [NodeTraits; 4] = [
    NodeTraits {
        capacity: NodeCapacity::MultiSample,
        duration: NodeDuration::ShortDuration,
    },
    NodeTraits {
        capacity: NodeCapacity::MultiSample,
        duration: NodeDuration::LongDuration,
    },
    NodeTraits {
        capacity: NodeCapacity::SingleSample,
        duration: NodeDuration::ShortDuration,
    },
    NodeTraits {
        capacity: NodeCapacity::SingleSample,
        duration: NodeDuration::LongDuration,
    },
];

/// The five classes the random layout always lays out, in `node_type_ratios` order: storage,
/// Single/Long, Multi/Short, Multi/Long, trash. Single/Short, the sixth share, joins them only
/// when it has one (`Parameters::node_types`).
pub fn default_node_types() -> Vec<NodeTraits> {
    vec![
        STORAGE_TRAITS,          // Storage - index 0
        MEASUREMENT_TRAITS,       // Single/Long - index 1 (also used as incubators in processing)
        NodeTraits {              // Multi/Short - index 2
            capacity: NodeCapacity::MultiSample,
            duration: NodeDuration::ShortDuration,
        },
        NodeTraits {              // Multi/Long - index 3
            capacity: NodeCapacity::MultiSample,
            duration: NodeDuration::LongDuration,
        },
        TRASH_TRAITS,             // Trash - index 4
    ]
}

/// Number of classes `node_type_ratios` shares out: the five of [`default_node_types`] and
/// Single/Short.
pub const NODE_TYPE_COUNT: usize = 6;

/// The processing classes `Parameters::class_mix` weights, in its order: Single/Long, Multi/Short,
/// Multi/Long, Single/Short (`parameters::CLASS_MIX_NAMES` names them).
pub const MIX_CLASSES: [NodeTraits; 4] = [MEASUREMENT_TRAITS, DEFAULT_PROCESSING_TYPES[0], DEFAULT_PROCESSING_TYPES[1], SINGLE_SHORT_TRAITS];

/// Every class an instrument may have, in the order figures list them: [`default_node_types`]
/// with Single/Short processing after storage. A row for a class the lab holds none of is
/// left out, so a lab without Single/Short processing reports exactly what it did before.
pub fn every_class() -> [NodeTraits; 6] {
    let d = default_node_types();
    [d[0], SINGLE_SHORT_TRAITS, d[1], d[2], d[3], d[4]]
}
