//! In-memory frame preparation for the display modules (`M4315` LCD keys, `M131E` dial).
//!
//! Pixels or whole PNG and GIF files go in, device-ready bytes come out, and
//! [`encode_jpeg`] turns a frame into what the screens take. [`render_icon`]
//! does it in one call. The pipeline is: [`SourceImage`] -> [`render`] (scale, crop, convert) -> [`RenderedFrame`] ->
//! [`FrameCache`] (skip pictures already on the device). [`AnimatedIcon`] picks the frame to
//! show at a given time.
//!
//! No system fonts, C libraries, OS calls or external binaries.

mod animation;
mod cache;
mod decode;
mod image;
mod jpeg;

pub use animation::{
    AnimatedIcon, AnimationFrame, FrameTick, LoopMode, FAST_FRAME_REPLACEMENT_MS,
    MAX_ANIMATION_BYTES, MAX_ANIMATION_FRAMES, MIN_FRAME_DELAY_MS,
};
pub use cache::{FrameCache, FrameKey};
pub use decode::{decode_png, render_icon, MAX_DECODED_BYTES, MAX_DECODE_FRAMES, MAX_DECODE_SIDE};
pub use image::{
    render, ByteOrder, ColorFormat, DisplayTarget, FitMode, RenderedFrame, SourceImage,
    MAX_SOURCE_SIDE, MAX_TARGET_SIDE,
};

pub use jpeg::encode_jpeg;

use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DisplayError {
    #[error("{what} size {width}x{height} must be 1..={max} on each side")]
    InvalidSize {
        what: &'static str,
        width: u32,
        height: u32,
        max: u32,
    },
    #[error("pixel buffer holds {actual} bytes, expected {expected}")]
    WrongBufferLength { actual: usize, expected: usize },
    #[error("animation has no frames")]
    EmptyAnimation,
    #[error("animation exceeds {MAX_ANIMATION_FRAMES} frames or {MAX_ANIMATION_BYTES} bytes")]
    AnimationTooLarge,
    #[error("animation loop count must be at least 1")]
    ZeroLoopCount,
    #[error("animation frames have different display targets")]
    MixedTargets,
    #[error("not a PNG or GIF file")]
    UnknownImageFormat,
    #[error("{format} file is damaged or not supported: {reason}")]
    InvalidImage {
        format: &'static str,
        reason: String,
    },
    #[error("picture cannot be turned into a JPEG of at most {max} bytes")]
    JpegEncoding { max: usize },
    #[error("GIF has more than {max} frames")]
    TooManyFrames { max: usize },
    #[error("GIF holds more than {max} bytes of pixel data")]
    DecodedImageTooLarge { max: usize },
}
