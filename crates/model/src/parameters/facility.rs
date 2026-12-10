//! Standard benchmark facility sizes. Split out of `types.rs` (C7): that file
//! was 270 LOC against the 250 limit. Pure move, no behaviour change.

/// Standard facility sizes for benchmark harmonization
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FacilitySize {
    /// Small: 3 benches × 6 inst/bench = 18 instruments, capacity 30
    Small,
    /// Medium: 10 benches × 10 inst/bench = 100 instruments, capacity 50 (baseline)
    Medium,
    /// Large: 12 benches × 18 inst/bench = 216 instruments, capacity 100
    Large,
}

impl FacilitySize {
    pub fn bpa_num(&self) -> usize {
        match self {
            FacilitySize::Small => 3,
            FacilitySize::Medium => 10,
            FacilitySize::Large => 12,
        }
    }

    pub fn ipb_num(&self) -> usize {
        match self {
            FacilitySize::Small => 6,
            FacilitySize::Medium => 10,
            FacilitySize::Large => 18,
        }
    }

    pub fn storage_capacity(&self) -> usize {
        match self {
            FacilitySize::Small => 30,
            FacilitySize::Medium => 50,
            FacilitySize::Large => 100,
        }
    }

    pub fn total_instruments(&self) -> usize {
        self.bpa_num() * self.ipb_num()
    }

    pub fn name(&self) -> &'static str {
        match self {
            FacilitySize::Small => "small",
            FacilitySize::Medium => "medium",
            FacilitySize::Large => "large",
        }
    }
}

impl std::str::FromStr for FacilitySize {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let lower = s.to_lowercase();
        [
            ("small", FacilitySize::Small),
            ("medium", FacilitySize::Medium),
            ("large", FacilitySize::Large),
        ]
        .iter()
        .find(|(name, _)| *name == lower)
        .map(|(_, size)| *size)
        .ok_or_else(|| "Invalid facility size. Use small, medium, or large".to_string())
    }
}

#[cfg(test)]
mod tests;
