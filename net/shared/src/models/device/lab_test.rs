use crate::models::device::lab::{EquipmentEntry, LabConfig};
use crate::models::workflow::operation::Operation;

/// Build a sealer that can perform `Seal`.
fn sealer(id: &str) -> EquipmentEntry {
    EquipmentEntry::new(
        id.to_string(),
        "plate_sealer".to_string(),
        vec![Operation::Seal],
    )
}

#[test]
fn test_unavailable_equipment_not_returned() {
    let equipment = vec![
        sealer("sealer-1"),
        sealer("sealer-2").with_availability(false),
    ];
    let config = LabConfig::new("test-lab".to_string(), equipment);

    let available = config.get_equipment_by_operation(Operation::Seal);
    assert_eq!(available.len(), 1);
    assert_eq!(available[0].id, "sealer-1");
}
