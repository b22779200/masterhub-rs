//! Multi-frame icons (for example a decoded GIF) and their timing.

use crate::{DisplayError, RenderedFrame};
use serde::{Deserialize, Serialize};

pub const MAX_ANIMATION_FRAMES: usize = 512;
/// Limit on the pixel data of one animation: 64 MiB.
pub const MAX_ANIMATION_BYTES: usize = 64 * 1024 * 1024;
/// Shorter delays are replaced by [`FAST_FRAME_REPLACEMENT_MS`], as web browsers do for GIFs
/// that ask for 0 or 10 ms. This also keeps one icon from flooding the USB link.
pub const MIN_FRAME_DELAY_MS: u32 = 20;
pub const FAST_FRAME_REPLACEMENT_MS: u32 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoopMode {
    Forever,
    /// Total number of plays, at least 1. The last frame then stays on screen.
    Times(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnimationFrame {
    pub frame: RenderedFrame,
    pub delay_ms: u32,
}

/// Frames that share one display target, with the time each stays on screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnimatedIcon {
    frames: Vec<AnimationFrame>,
    loop_mode: LoopMode,
    cycle_ms: u64,
}

/// Which frame to show, and when to look again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameTick {
    pub index: usize,
    /// Time until the next frame; `None` when nothing will change any more.
    pub next_in_ms: Option<u64>,
}

impl AnimatedIcon {
    pub fn new(mut frames: Vec<AnimationFrame>, loop_mode: LoopMode) -> Result<Self, DisplayError> {
        let Some(first) = frames.first() else {
            return Err(DisplayError::EmptyAnimation);
        };
        if loop_mode == LoopMode::Times(0) {
            return Err(DisplayError::ZeroLoopCount);
        }
        let target = *first.frame.target();
        if frames.iter().any(|f| *f.frame.target() != target) {
            return Err(DisplayError::MixedTargets);
        }
        let total_bytes: usize = frames.iter().map(|f| f.frame.bytes().len()).sum();
        if frames.len() > MAX_ANIMATION_FRAMES || total_bytes > MAX_ANIMATION_BYTES {
            return Err(DisplayError::AnimationTooLarge);
        }
        for frame in &mut frames {
            if frame.delay_ms < MIN_FRAME_DELAY_MS {
                frame.delay_ms = FAST_FRAME_REPLACEMENT_MS;
            }
        }
        let cycle_ms = frames.iter().map(|f| u64::from(f.delay_ms)).sum();
        Ok(Self {
            frames,
            loop_mode,
            cycle_ms,
        })
    }

    pub fn frames(&self) -> &[AnimationFrame] {
        &self.frames
    }

    /// The frame to show `elapsed_ms` after the animation started.
    ///
    /// Depends only on the elapsed time, so a late caller skips frames instead of drifting.
    pub fn frame_at(&self, elapsed_ms: u64) -> FrameTick {
        let last = self.frames.len() - 1;
        let held = FrameTick {
            index: last,
            next_in_ms: None,
        };
        if last == 0 {
            return held;
        }
        let cycle = elapsed_ms / self.cycle_ms;
        let is_last_cycle = match self.loop_mode {
            LoopMode::Forever => false,
            LoopMode::Times(times) if cycle >= u64::from(times) => return held,
            LoopMode::Times(times) => cycle + 1 == u64::from(times),
        };
        let mut remaining = elapsed_ms % self.cycle_ms;
        for (index, frame) in self.frames.iter().enumerate() {
            let delay = u64::from(frame.delay_ms);
            if remaining < delay {
                if index == last && is_last_cycle {
                    return held;
                }
                return FrameTick {
                    index,
                    next_in_ms: Some(delay - remaining),
                };
            }
            remaining -= delay;
        }
        held
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{render, ByteOrder, ColorFormat, DisplayTarget, FitMode, SourceImage};

    fn frame(size: u32, delay_ms: u32) -> AnimationFrame {
        let source = SourceImage::from_rgb888(1, 1, &[1, 2, 3]).unwrap();
        let target =
            DisplayTarget::new(size, size, ColorFormat::Rgb565, ByteOrder::BigEndian).unwrap();
        AnimationFrame {
            frame: render(&source, &target, FitMode::Contain, [0; 3]),
            delay_ms,
        }
    }

    fn icon(delays: &[u32], loop_mode: LoopMode) -> AnimatedIcon {
        AnimatedIcon::new(delays.iter().map(|d| frame(2, *d)).collect(), loop_mode).unwrap()
    }

    fn tick(index: usize, next_in_ms: u64) -> FrameTick {
        FrameTick {
            index,
            next_in_ms: Some(next_in_ms),
        }
    }

    const HELD_ON_1: FrameTick = FrameTick {
        index: 1,
        next_in_ms: None,
    };

    #[test]
    fn uneven_delays_switch_exactly_on_time_and_loop_forever() {
        let icon = icon(&[50, 200], LoopMode::Forever);
        assert_eq!(icon.frame_at(0), tick(0, 50));
        assert_eq!(icon.frame_at(49), tick(0, 1));
        assert_eq!(icon.frame_at(50), tick(1, 200));
        assert_eq!(icon.frame_at(249), tick(1, 1));
        assert_eq!(icon.frame_at(250), tick(0, 50));
        assert_eq!(icon.frame_at(250 * 1_000_000 + 60), tick(1, 190));
    }

    #[test]
    fn counted_loops_stop_on_the_last_frame() {
        let twice = icon(&[50, 200], LoopMode::Times(2));
        assert_eq!(twice.frame_at(60), tick(1, 190));
        assert_eq!(twice.frame_at(250), tick(0, 50));
        assert_eq!(twice.frame_at(300), HELD_ON_1);
        assert_eq!(twice.frame_at(500), HELD_ON_1);
        assert_eq!(twice.frame_at(u64::MAX), HELD_ON_1);
    }

    #[test]
    fn a_single_frame_never_asks_for_another_look() {
        let still = icon(&[50], LoopMode::Forever);
        assert_eq!(still.frame_at(1_000).next_in_ms, None);
    }

    #[test]
    fn too_fast_frames_are_slowed_down() {
        let icon = icon(&[0, 19, 20], LoopMode::Forever);
        let delays: Vec<u32> = icon.frames().iter().map(|f| f.delay_ms).collect();
        assert_eq!(delays, [100, 100, 20]);
    }

    #[test]
    fn invalid_animations_are_rejected() {
        assert_eq!(
            AnimatedIcon::new(vec![], LoopMode::Forever),
            Err(DisplayError::EmptyAnimation)
        );
        assert_eq!(
            AnimatedIcon::new(vec![frame(2, 50)], LoopMode::Times(0)),
            Err(DisplayError::ZeroLoopCount)
        );
        assert_eq!(
            AnimatedIcon::new(vec![frame(2, 50), frame(3, 50)], LoopMode::Forever),
            Err(DisplayError::MixedTargets)
        );
        assert_eq!(
            AnimatedIcon::new(
                vec![frame(1, 50); MAX_ANIMATION_FRAMES + 1],
                LoopMode::Forever
            ),
            Err(DisplayError::AnimationTooLarge)
        );
    }
}
