use serde::{Deserialize, Serialize};
use std::fmt;

/// Standard lab operations that devices can perform
/// These operations are device-agnostic - many devices can perform multiple operations
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Operation {
    /// Centrifuge operation
    Spin,
    /// Remove plate seal/lid
    Peel,
    /// Apply plate seal/lid
    Seal,
    /// Read plate (absorbance, fluorescence, etc.)
    Read,
    /// Transfer liquid between labware
    Transfer,
    /// Dispense liquid into labware
    Dispense,
    /// Rearray samples between plates
    Rearray,
    /// PCR thermal cycling
    ThermalCycle,
    /// Temperature-controlled incubation
    Incubate,
    /// Passive wait/delay
    Wait,
    /// Shake/mix plate
    Shake,
}

impl Operation {
    /// Get all available operations
    pub fn all() -> Vec<Operation> {
        vec![
            Operation::Spin,
            Operation::Peel,
            Operation::Seal,
            Operation::Read,
            Operation::Transfer,
            Operation::Dispense,
            Operation::Rearray,
            Operation::ThermalCycle,
            Operation::Incubate,
            Operation::Wait,
            Operation::Shake,
        ]
    }

    /// Convert operation to string (lowercase)
    pub fn as_str(&self) -> &'static str {
        match self {
            Operation::Spin => "spin",
            Operation::Peel => "peel",
            Operation::Seal => "seal",
            Operation::Read => "read",
            Operation::Transfer => "transfer",
            Operation::Dispense => "dispense",
            Operation::Rearray => "rearray",
            Operation::ThermalCycle => "thermalcycle",
            Operation::Incubate => "incubate",
            Operation::Wait => "wait",
            Operation::Shake => "shake",
        }
    }

    /// Parse operation from string
    pub fn parse(s: &str) -> Result<Operation, String> {
        match s.to_lowercase().as_str() {
            "spin" => Ok(Operation::Spin),
            "peel" => Ok(Operation::Peel),
            "seal" => Ok(Operation::Seal),
            "read" => Ok(Operation::Read),
            "transfer" => Ok(Operation::Transfer),
            "dispense" => Ok(Operation::Dispense),
            "rearray" => Ok(Operation::Rearray),
            "thermalcycle" => Ok(Operation::ThermalCycle),
            "incubate" => Ok(Operation::Incubate),
            "wait" => Ok(Operation::Wait),
            "shake" => Ok(Operation::Shake),
            _ => Err(format!("Unknown operation: {}", s)),
        }
    }
}

impl fmt::Display for Operation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_operation_all() {
        let ops = Operation::all();
        assert_eq!(ops.len(), 11);
        assert!(ops.contains(&Operation::Spin));
        assert!(ops.contains(&Operation::Transfer));
    }

    #[test]
    fn test_operation_as_str() {
        assert_eq!(Operation::Spin.as_str(), "spin");
        assert_eq!(Operation::Transfer.as_str(), "transfer");
        assert_eq!(Operation::ThermalCycle.as_str(), "thermalcycle");
    }

    #[test]
    fn test_operation_parse() {
        assert_eq!(Operation::parse("spin").unwrap(), Operation::Spin);
        assert_eq!(Operation::parse("TRANSFER").unwrap(), Operation::Transfer);
        assert_eq!(
            Operation::parse("ThermalCycle").unwrap(),
            Operation::ThermalCycle
        );
        assert!(Operation::parse("invalid").is_err());
    }

    #[test]
    fn test_operation_display() {
        assert_eq!(format!("{}", Operation::Spin), "spin");
        assert_eq!(format!("{}", Operation::ThermalCycle), "thermalcycle");
    }

    #[test]
    fn test_operation_serialization() {
        let op = Operation::Transfer;
        let json = serde_json::to_string(&op).unwrap();
        assert_eq!(json, "\"transfer\"");

        let deserialized: Operation = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, Operation::Transfer);
    }

    #[test]
    fn test_operation_equality() {
        assert_eq!(Operation::Spin, Operation::Spin);
        assert_ne!(Operation::Spin, Operation::Transfer);
    }
}
