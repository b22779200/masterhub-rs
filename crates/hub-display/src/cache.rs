//! Content hashing, so an unchanged picture is not sent over USB HID again.

use crate::{ByteOrder, ColorFormat, DisplayTarget, RenderedFrame};
use std::collections::HashMap;

/// 128-bit FNV-1a of the target settings and the pixel bytes. The value is the same across
/// runs and Rust versions. It is not meant to resist deliberate collisions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FrameKey(u128);

impl FrameKey {
    pub(crate) fn of(target: &DisplayTarget, bytes: &[u8]) -> Self {
        let format = match target.format() {
            ColorFormat::Rgb565 => 0u8,
            ColorFormat::Rgba8 => 1,
        };
        let order = match target.byte_order() {
            ByteOrder::LittleEndian => 0u8,
            ByteOrder::BigEndian => 1,
        };
        let header = target
            .width()
            .to_le_bytes()
            .into_iter()
            .chain(target.height().to_le_bytes())
            .chain([format, order]);
        Self(fnv1a_128(header.chain(bytes.iter().copied())))
    }

    pub fn as_u128(self) -> u128 {
        self.0
    }
}

fn fnv1a_128(bytes: impl Iterator<Item = u8>) -> u128 {
    const OFFSET: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    const PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;
    bytes.fold(OFFSET, |hash, byte| {
        (hash ^ u128::from(byte)).wrapping_mul(PRIME)
    })
}

/// Remembers which picture each display slot (key index) shows. Use one per device.
#[derive(Debug, Clone, Default)]
pub struct FrameCache {
    shown: HashMap<u8, FrameKey>,
}

impl FrameCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// True when `key` differs from what the slot is known to show.
    pub fn needs_send(&self, slot: u8, key: FrameKey) -> bool {
        self.shown.get(&slot) != Some(&key)
    }

    /// Call only after the whole frame was written without error.
    pub fn mark_sent(&mut self, slot: u8, key: FrameKey) {
        self.shown.insert(slot, key);
    }

    /// Call when a write fails part-way: the slot's content is then unknown.
    pub fn invalidate(&mut self, slot: u8) {
        self.shown.remove(&slot);
    }

    /// Call on disconnect or device reset.
    pub fn clear(&mut self) {
        self.shown.clear();
    }

    /// Sends `frame` through `write` unless the slot already shows it, and keeps the cache
    /// right when `write` fails. Returns whether anything was sent.
    pub fn send_if_changed<E>(
        &mut self,
        slot: u8,
        frame: &RenderedFrame,
        write: impl FnOnce(&[u8]) -> Result<(), E>,
    ) -> Result<bool, E> {
        let key = frame.key();
        if !self.needs_send(slot, key) {
            return Ok(false);
        }
        self.invalidate(slot);
        write(frame.bytes())?;
        self.mark_sent(slot, key);
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{render, FitMode, SourceImage};

    fn frame(rgb: [u8; 3], format: ColorFormat, order: ByteOrder) -> RenderedFrame {
        let source = SourceImage::from_rgb888(1, 1, &rgb).unwrap();
        let target = DisplayTarget::new(2, 2, format, order).unwrap();
        render(&source, &target, FitMode::Contain, [0; 3])
    }

    fn grey(level: u8) -> RenderedFrame {
        frame([level; 3], ColorFormat::Rgb565, ByteOrder::BigEndian)
    }

    #[test]
    fn hash_matches_the_published_fnv1a_vectors() {
        assert_eq!(
            fnv1a_128(std::iter::empty()),
            0x6c62_272e_07bb_0142_62b8_2175_6295_c58d
        );
        assert_eq!(
            fnv1a_128(b"a".iter().copied()),
            0xd228_cb69_6f1a_8caf_7891_2b70_4e4a_8964
        );
    }

    #[test]
    fn key_depends_on_pixels_and_target() {
        assert_eq!(grey(0).key(), grey(0).key());
        assert_ne!(grey(0).key(), grey(255).key());
        // Black has identical bytes in both orders; the target still tells them apart.
        let little = frame([0; 3], ColorFormat::Rgb565, ByteOrder::LittleEndian);
        assert_eq!(little.bytes(), grey(0).bytes());
        assert_ne!(little.key(), grey(0).key());
    }

    #[test]
    fn unchanged_frames_are_sent_once_per_slot() {
        let mut cache = FrameCache::new();
        let mut writes = 0;
        let mut send = |cache: &mut FrameCache, slot, frame: &RenderedFrame| {
            cache
                .send_if_changed(slot, frame, |_| {
                    writes += 1;
                    Ok::<_, ()>(())
                })
                .unwrap()
        };
        assert!(send(&mut cache, 0, &grey(0)));
        assert!(!send(&mut cache, 0, &grey(0)));
        assert!(send(&mut cache, 1, &grey(0)));
        assert!(send(&mut cache, 0, &grey(255)));
        cache.clear();
        assert!(send(&mut cache, 1, &grey(0)));
        assert_eq!(writes, 4);
    }

    #[test]
    fn a_failed_write_is_retried_even_for_the_previous_picture() {
        let mut cache = FrameCache::new();
        cache.mark_sent(0, grey(0).key());
        let failed = cache.send_if_changed(0, &grey(255), |_| Err("unplugged"));
        assert_eq!(failed, Err("unplugged"));
        assert!(cache.needs_send(0, grey(255).key()));
        assert!(cache.needs_send(0, grey(0).key()));
    }
}
