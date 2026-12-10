use crate::models::operation::Operation;
use serde::{Deserialize, Serialize};

/// Lab configuration defining available equipment
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabConfig {
    pub name: String,
    pub equipment: Vec<EquipmentEntry>,
}

impl LabConfig {
    pub fn new(name: String, equipment: Vec<EquipmentEntry>) -> Self {
        Self { name, equipment }
    }

    /// Get equipment that can perform a specific operation
    pub fn get_equipment_by_operation(&self, operation: Operation) -> Vec<&EquipmentEntry> {
        self.equipment
            .iter()
            .filter(|e| e.available && e.operations.contains(&operation))
            .collect()
    }

    /// Get all available equipment IDs
    pub fn get_available_equipment_ids(&self) -> Vec<String> {
        self.equipment
            .iter()
            .filter(|e| e.available)
            .map(|e| e.id.clone())
            .collect()
    }
}

/// Individual piece of lab equipment
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EquipmentEntry {
    pub id: String,
    pub device_type: String,
    pub operations: Vec<Operation>,
    #[serde(default = "default_available")]
    pub available: bool,
}

fn default_available() -> bool {
    true
}

impl EquipmentEntry {
    pub fn new(id: String, device_type: String, operations: Vec<Operation>) -> Self {
        Self {
            id,
            device_type,
            operations,
            available: true,
        }
    }

    pub fn with_availability(mut self, available: bool) -> Self {
        self.available = available;
        self
    }

    pub fn can_perform(&self, operation: Operation) -> bool {
        self.available && self.operations.contains(&operation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lab_config_new() {
        let config = LabConfig::new("test-lab".to_string(), vec![]);
        assert_eq!(config.name, "test-lab");
        assert_eq!(config.equipment.len(), 0);
    }

    #[test]
    fn test_equipment_entry_new() {
        let equipment = EquipmentEntry::new(
            "sealer-1".to_string(),
            "plate_sealer".to_string(),
            vec![Operation::Seal],
        );
        assert_eq!(equipment.id, "sealer-1");
        assert_eq!(equipment.device_type, "plate_sealer");
        assert!(equipment.available);
    }

    #[test]
    fn test_equipment_entry_with_availability() {
        let equipment = EquipmentEntry::new(
            "sealer-1".to_string(),
            "plate_sealer".to_string(),
            vec![Operation::Seal],
        )
        .with_availability(false);

        assert!(!equipment.available);
    }

    #[test]
    fn test_equipment_can_perform() {
        let equipment = EquipmentEntry::new(
            "handler-1".to_string(),
            "liquid_handler".to_string(),
            vec![Operation::Transfer, Operation::Dispense],
        );

        assert!(equipment.can_perform(Operation::Transfer));
        assert!(equipment.can_perform(Operation::Dispense));
        assert!(!equipment.can_perform(Operation::Seal));
    }

    /// Lab with one sealer (Seal) and one liquid handler (Transfer).
    fn sealer_and_handler_lab() -> LabConfig {
        LabConfig::new(
            "test-lab".to_string(),
            vec![
                EquipmentEntry::new(
                    "sealer-1".to_string(),
                    "plate_sealer".to_string(),
                    vec![Operation::Seal],
                ),
                EquipmentEntry::new(
                    "handler-1".to_string(),
                    "liquid_handler".to_string(),
                    vec![Operation::Transfer],
                ),
            ],
        )
    }

    #[test]
    fn test_get_equipment_by_operation() {
        let config = sealer_and_handler_lab();

        let sealers = config.get_equipment_by_operation(Operation::Seal);
        assert_eq!(sealers.len(), 1);
        assert_eq!(sealers[0].id, "sealer-1");

        let handlers = config.get_equipment_by_operation(Operation::Transfer);
        assert_eq!(handlers.len(), 1);
        assert_eq!(handlers[0].id, "handler-1");

        let readers = config.get_equipment_by_operation(Operation::Read);
        assert_eq!(readers.len(), 0);
    }

    #[test]
    fn test_serde_serialization() {
        let config = LabConfig::new(
            "test-lab".to_string(),
            vec![EquipmentEntry::new(
                "sealer-1".to_string(),
                "plate_sealer".to_string(),
                vec![Operation::Seal],
            )],
        );

        let json = serde_json::to_string(&config).unwrap();
        let deserialized: LabConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(config, deserialized);
    }
}

#[cfg(test)]
#[path = "lab_test.rs"]
mod lab_test;

/// A hand-written lab document reads as the fleet reads one: JSON, with `available`
/// optional. (It was YAML, guarding an example in the old `net/CLAUDE.md`, deleted at
/// `63150e8`; nothing in the fleet parses YAML, so the test moved to JSON and the
/// deprecated `serde_yaml` dev-dependency went with it.)
#[cfg(test)]
mod docsjson {
    use super::*;

    const DOC_LAB_JSON: &str = r#"{
  "name": "lab_name",
  "equipment": [
    { "id": "liquid-handler-1", "device_type": "liquid_handler",
      "operations": ["transfer", "dispense"], "available": true },
    { "id": "sealer-1", "device_type": "sealer", "operations": ["seal"] }
  ]
}"#;

    #[test]
    fn documented_lab_json_deserializes() {
        let lab: LabConfig = serde_json::from_str(DOC_LAB_JSON).unwrap();
        assert_eq!(lab.name, "lab_name");
        assert_eq!(lab.equipment.len(), 2);
        assert_eq!(lab.equipment[0].id, "liquid-handler-1");
        assert_eq!(
            lab.equipment[0].operations,
            vec![Operation::Transfer, Operation::Dispense]
        );
        assert_eq!(lab.equipment[1].operations, vec![Operation::Seal]);
        // `available` omitted for sealer-1 => serde default of true
        assert!(lab.equipment[1].available);
    }
}
