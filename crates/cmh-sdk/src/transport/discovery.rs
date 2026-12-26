//! Conversion from OS interface metadata. There is deliberately no device I/O in this boundary.
use super::HidInterface;
use crate::devices::{ModuleKind, VENDOR_ID};
use crate::error::Result;
use std::ffi::CString;

pub(super) trait MetadataSource {
    fn interfaces(&mut self) -> Result<Vec<HidInterface>>;
}

pub(super) fn scan(source: &mut impl MetadataSource) -> Result<Vec<HidInterface>> {
    let mut found = source.interfaces()?;
    found.retain(|i| {
        ids(&i.path.to_string_lossy()) == Some((VENDOR_ID, i.product_id))
            && ModuleKind::from_product_id(i.product_id) == Some(i.kind)
    });
    found.sort_by(|a, b| (a.product_id, &a.path).cmp(&(b.product_id, &b.path)));
    found.dedup_by(|a, b| a.path == b.path);
    Ok(found)
}

pub(super) fn ids(path: &str) -> Option<(u16, u16)> {
    let path = path.to_ascii_lowercase();
    let number = |key: &str| {
        let start = path.find(key)? + key.len();
        u16::from_str_radix(path.get(start..start + 4)?, 16).ok()
    };
    Some((number("vid_")?, number("pid_")?))
}

pub(super) fn interface(path: &str) -> Option<HidInterface> {
    let path = path.to_ascii_lowercase();
    let (vid, product_id) = ids(&path)?;
    if vid != VENDOR_ID {
        return None;
    }
    let kind = ModuleKind::from_product_id(product_id)?;
    let interface_number = path
        .find("&mi_")
        .and_then(|start| i32::from_str_radix(path.get(start + 4..start + 6)?, 16).ok())
        .unwrap_or(-1);
    Some(HidInterface {
        kind,
        path: CString::new(path).ok()?,
        product_id,
        serial: None,
        manufacturer: None,
        product: None,
        release_number: 0,
        usage_page: 0,
        usage: 0,
        interface_number,
        port_chain: None,
        usb_bus: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    struct Bus {
        old_strings: bool,
        keys: VecDeque<u8>,
        strings: usize,
    }
    impl MetadataSource for Bus {
        fn interfaces(&mut self) -> Result<Vec<HidInterface>> {
            // A press and release occur during the scan. The old USB string
            // request overwrites the panel's pending report storage.
            self.keys.extend([1, 0]);
            if self.old_strings {
                self.strings += 3;
                self.keys.clear();
            }
            Ok(vec![
                interface("hid#vid_2516&pid_01fe&mi_00#example-a").unwrap(),
            ])
        }
    }
    #[test]
    fn enumeration_keeps_keys_and_legacy_string_queries_reproduce_loss() {
        for legacy in [true, false] {
            let mut bus = Bus {
                old_strings: legacy,
                keys: VecDeque::new(),
                strings: 0,
            };
            for _ in 0..20 {
                assert_eq!(scan(&mut bus).unwrap().len(), 1);
            }
            assert_eq!(bus.keys.len(), if legacy { 0 } else { 40 });
            assert_eq!(bus.strings, if legacy { 60 } else { 0 });
        }
    }
    #[test]
    fn two_units_case_replug_and_another_usb_port() {
        let a = interface("HID#VID_2516&PID_01FE&MI_00#example-a").unwrap();
        let b = interface("hid#vid_2516&pid_01fe&mi_00#example-b").unwrap();
        assert_ne!(a.path, b.path);
        assert_eq!(
            a,
            interface("hid#vid_2516&pid_01fe&mi_00#example-a").unwrap()
        );
        assert!(a.serial.is_none() && a.product.is_none() && a.manufacturer.is_none());
        assert_eq!(a.interface_number, 0);
        for path in [
            "hid#vid_2516&pid_ffff",
            "hid#vid_1234&pid_01fe",
            "vid_",
            "vid_2516&pid_é1fe",
        ] {
            assert!(interface(path).is_none());
        }
    }
}
