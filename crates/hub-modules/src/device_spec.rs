//! Shared clean-room geometry. The console imports this exact JSON; no generated mirror.
//! Logical contacts: cmh-sdk 0.1.1, MIT (see THIRD_PARTY_NOTICES.md).
use std::{collections::BTreeMap, sync::LazyLock};

use hub_hal::ModulePlacement;
use serde::Deserialize;

pub const JSON: &str = include_str!("../../../app/device-spec.json");

#[derive(Debug, Deserialize)]
pub struct Specification {
    pub schema_version: u8,
    pub base: Base,
    pub modules: BTreeMap<String, Module>,
    pub contacts: Vec<Contact>,
    pub usb_ports: Vec<UsbPort>,
    pub unconfirmed: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct Base {
    pub dimensions_mm: [f64; 3],
    pub dimensions_confirmed: bool,
    pub cells: [i8; 2],
    pub standing_rotation_degrees: u16,
    pub standing_rotation_confirmed: bool,
    pub usb_host_port_confirmed: bool,
    pub displayport_port_confirmed: bool,
}

#[derive(Debug, Deserialize)]
pub struct Module {
    pub dimensions_mm: [f64; 3],
    pub dimensions_confirmed: bool,
    pub cells: [i8; 2],
    pub contact_side: String,
    pub controls: Vec<Control>,
}

#[derive(Debug, Deserialize)]
pub struct Control {
    pub index: u8,
    pub center_mm: [f64; 2],
    pub size_mm: [f64; 2],
    pub confirmed: bool,
}

#[derive(Debug, Deserialize)]
pub struct Contact {
    pub id: String,
    pub sdk_mount_path: Vec<u8>,
    pub column: i8,
    pub row: i8,
    pub side: String,
    pub center_mm: [f64; 2],
    pub logical_confirmed: bool,
    pub physical_coordinates_confirmed: bool,
}

#[derive(Debug, Deserialize)]
pub struct UsbPort {
    pub id: String,
    pub center_mm: [f64; 2],
    pub exit_direction: [i8; 2],
    pub confirmed: bool,
}

pub fn spec() -> &'static Specification {
    static SPEC: LazyLock<Specification> =
        LazyLock::new(|| serde_json::from_str(JSON).expect("embedded device specification"));
    &SPEC
}

/// Maps the engine's canonical SDK cells to a stable local pad ID.
/// SDK cells always refer to the lying-base frame; `standing` does not rotate them.
/// This never infers hardware placement from the drawing.
pub fn contact_for(model: &str, placement: ModulePlacement) -> Option<&'static Contact> {
    let spec = spec();
    let module = spec.modules.get(model)?;
    let [mut w, mut h] = module.cells;
    let (x, y, turn) = (
        placement.column - 1,
        placement.row - 1,
        placement.rotation_degrees,
    );
    if ![0, 90, 180, 270].contains(&turn) {
        return None;
    }
    let (mut cx, mut cy, mut side) = (w - 1, h - 1, module.contact_side.as_str());
    for _ in 0..turn / 90 {
        (cx, cy, w, h) = (h - 1 - cy, cx, h, w);
        side = match side {
            "bottom" => "left",
            "left" => "top",
            "top" => "right",
            "right" => "bottom",
            _ => return None,
        };
    }
    spec.contacts
        .iter()
        .find(|p| p.column == x + cx + 1 && p.row == y + cy + 1 && p.side == side)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_spec_preserves_uncertainty_and_unique_logical_contacts() {
        let s = spec();
        assert_eq!(s.contacts.len(), 27);
        assert_eq!(s.modules.len(), 5);
        assert_eq!(s.usb_ports.len(), 4);
        assert!(!s.base.standing_rotation_confirmed);
        assert!(!s.base.usb_host_port_confirmed);
        assert!(!s.base.displayport_port_confirmed);
        let mut ids = std::collections::BTreeSet::new();
        let mut paths = std::collections::BTreeSet::new();
        for p in &s.contacts {
            assert!(ids.insert(&p.id));
            assert!(paths.insert(&p.sdk_mount_path));
            assert!(p.logical_confirmed && !p.physical_coordinates_confirmed);
        }
        assert!(s.usb_ports.iter().all(|p| !p.confirmed));
        for m in s.modules.values() {
            assert!(m.controls.iter().all(|c| !c.confirmed));
        }
    }

    #[test]
    fn sdk_placement_retains_contact_when_base_turns() {
        let lying = ModulePlacement {
            column: 1,
            row: 1,
            columns: 2,
            rows: 2,
            rotation_degrees: 0,
            standing: Some(false),
        };
        let standing = ModulePlacement {
            standing: Some(true),
            ..lying
        };
        assert_eq!(contact_for("M003K", lying).unwrap().id, "P01");
        assert_eq!(contact_for("M003K", standing).unwrap().id, "P01");
        assert_eq!(
            contact_for(
                "M003K",
                ModulePlacement {
                    standing: None,
                    ..lying
                }
            )
            .unwrap()
            .id,
            "P01"
        );
    }
}
