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

/// Semantic role for special node types in the facility.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeRole {
    Storage,
    Measurement,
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

    /// Display name for this trait combination; storage is named by its role alone.
    pub fn display_name(&self) -> String {
        match self.capacity {
            NodeCapacity::Storage => self.capacity_name().to_string(),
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
            SingleSample | Storage => self.processing_time_single(params),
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
            SingleSample | Storage => self.sample_time_single(params, rng),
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

    /// Identify the semantic role of this trait combination.
    pub fn role(&self) -> NodeRole {
        use NodeCapacity::*;
        use NodeDuration::*;
        match (self.capacity, self.duration) {
            (Storage, _) => NodeRole::Storage,
            (SingleSample, LongDuration) => NodeRole::Measurement,
            (Trash, _) => NodeRole::Trash,
            _ => NodeRole::Processing,
        }
    }
}

/// Standard storage node traits (experiments start and end here). Its duration is only the
/// bin its minutes default to: `single_short_time`, the storage bin before Single/Short became a
/// processing class, so every parameters file times storage as it always did.
pub const STORAGE_TRAITS: NodeTraits = NodeTraits {
    capacity: NodeCapacity::Storage,
    duration: NodeDuration::ShortDuration,
};

/// Single/Short: a processing class (a plate reader that reads one plate in minutes), not
/// storage. Its default minutes share the `single_short_time` bin with storage's.
pub const SINGLE_SHORT_TRAITS: NodeTraits = NodeTraits {
    capacity: NodeCapacity::SingleSample,
    duration: NodeDuration::ShortDuration,
};

/// Standard measurement node traits (one sample measured per experiment).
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
/// Separating them means a sixth bin, and `node_type_ratios` is `[f64; 5]` in
/// `parameters/types.rs`, `protocol.rs`, `params.rs` and `cli/tunable/ratios.rs` — a
/// parameter-file and cloud-protocol change that moves every recorded baseline. S-137 ruled
/// against it: the walk already carries what the type would say.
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

/// Full default node type set: storage + measurement/incubators + liquid handlers + trash: the
/// random layout's, which holds no Single/Short processing instrument.
/// Note: Position must match node_type_ratios array [Single/Short (storage), Single/Long, Multi/Short, Multi/Long, Trash].
pub fn default_node_types() -> Vec<NodeTraits> {
    vec![
        STORAGE_TRAITS,          // Storage - index 0 (the ratio's Single/Short slot)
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

/// Number of distinct node types.
pub const NODE_TYPE_COUNT: usize = 5;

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
