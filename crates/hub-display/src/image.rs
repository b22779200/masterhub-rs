//! Scaling, cropping and pixel format conversion.

use crate::{DisplayError, FrameKey};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

pub const MAX_SOURCE_SIDE: u32 = 8192;
pub const MAX_TARGET_SIDE: u32 = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorFormat {
    /// 2 bytes per pixel, sent in the target's [`ByteOrder`].
    Rgb565,
    /// 4 bytes per pixel in R, G, B, A order; byte order does not apply.
    Rgba8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ByteOrder {
    LittleEndian,
    BigEndian,
}

/// What the device expects for one picture.
///
/// The screens take JPEG, see [`encode_jpeg`](crate::encode_jpeg), which needs `Rgba8`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "TargetData")]
pub struct DisplayTarget {
    width: u32,
    height: u32,
    format: ColorFormat,
    byte_order: ByteOrder,
}

#[derive(Deserialize)]
struct TargetData {
    width: u32,
    height: u32,
    format: ColorFormat,
    byte_order: ByteOrder,
}

impl TryFrom<TargetData> for DisplayTarget {
    type Error = DisplayError;

    fn try_from(data: TargetData) -> Result<Self, DisplayError> {
        Self::new(data.width, data.height, data.format, data.byte_order)
    }
}

impl DisplayTarget {
    pub fn new(
        width: u32,
        height: u32,
        format: ColorFormat,
        byte_order: ByteOrder,
    ) -> Result<Self, DisplayError> {
        check_size("target", width, height, MAX_TARGET_SIDE)?;
        Ok(Self {
            width,
            height,
            format,
            byte_order,
        })
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn format(&self) -> ColorFormat {
        self.format
    }

    pub fn byte_order(&self) -> ByteOrder {
        self.byte_order
    }

    /// Exact byte length of one frame.
    pub fn frame_bytes(&self) -> usize {
        let bytes_per_pixel = match self.format {
            ColorFormat::Rgb565 => 2,
            ColorFormat::Rgba8 => 4,
        };
        self.width as usize * self.height as usize * bytes_per_pixel
    }
}

/// Decoded picture, held as RGBA.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceImage {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) rgba: Vec<u8>,
}

impl SourceImage {
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Four bytes for each pixel, line by line.
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }

    /// The square at this column and row of a picture that is made of equal squares.
    pub fn tile(&self, side: u32, column: u32, row: u32) -> Option<Self> {
        let (left, top) = (column.checked_mul(side)?, row.checked_mul(side)?);
        if side == 0 || self.width < left + side || self.height < top + side {
            return None;
        }
        let rgba = (top..top + side)
            .flat_map(|y| {
                let start = (y as usize * self.width as usize + left as usize) * 4;
                &self.rgba[start..start + side as usize * 4]
            })
            .copied()
            .collect();
        Some(Self {
            width: side,
            height: side,
            rgba,
        })
    }

    pub fn from_rgba8(width: u32, height: u32, rgba: Vec<u8>) -> Result<Self, DisplayError> {
        check_buffer(width, height, 4, rgba.len())?;
        Ok(Self {
            width,
            height,
            rgba,
        })
    }

    pub fn from_rgb888(width: u32, height: u32, rgb: &[u8]) -> Result<Self, DisplayError> {
        check_buffer(width, height, 3, rgb.len())?;
        let rgba = rgb
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect();
        Ok(Self {
            width,
            height,
            rgba,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FitMode {
    /// Fill the target and cut off what sticks out, equally on both sides.
    CenterCrop,
    /// Show the whole picture, centred, with background around it.
    Contain,
}

/// Device-ready bytes for one picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedFrame {
    target: DisplayTarget,
    bytes: Vec<u8>,
}

impl RenderedFrame {
    pub fn target(&self) -> &DisplayTarget {
        &self.target
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The picture turned clockwise by quarter turns; without any it is only lent.
    pub fn turned(&self, quarter_turns: u8) -> Cow<'_, Self> {
        let turns = quarter_turns % 4;
        if turns == 0 {
            return Cow::Borrowed(self);
        }
        let (w, h) = (self.target.width as usize, self.target.height as usize);
        let pixel = self.bytes.len() / (w * h);
        let (new_w, new_h) = if turns == 2 { (w, h) } else { (h, w) };
        let mut bytes = Vec::with_capacity(self.bytes.len());
        for y in 0..new_h {
            for x in 0..new_w {
                let (from_x, from_y) = match turns {
                    1 => (y, h - 1 - x),
                    2 => (w - 1 - x, h - 1 - y),
                    _ => (w - 1 - y, x),
                };
                let at = (from_y * w + from_x) * pixel;
                bytes.extend_from_slice(&self.bytes[at..at + pixel]);
            }
        }
        Cow::Owned(Self {
            target: DisplayTarget {
                width: new_w as u32,
                height: new_h as u32,
                ..self.target
            },
            bytes,
        })
    }

    /// Content key: equal for equal pixels in an equal target.
    pub fn key(&self) -> FrameKey {
        FrameKey::of(&self.target, &self.bytes)
    }
}

/// Scales `source` into `target` and converts it to the target's pixel format.
///
/// `background` (RGB) fills the `Contain` border. For `Rgb565`, which has no transparency,
/// it also shows through transparent pixels; `Rgba8` keeps the picture's own alpha.
///
/// Scaling averages the exact source area under each target pixel in integer arithmetic, so
/// the same input gives the same bytes on every machine.
pub fn render(
    source: &SourceImage,
    target: &DisplayTarget,
    fit: FitMode,
    background: [u8; 3],
) -> RenderedFrame {
    let (sw, sh) = (source.width, source.height);
    let (tw, th) = (target.width, target.height);
    // Compares the aspect ratios sw/sh and tw/th without rounding.
    let source_is_wider = u64::from(sw) * u64::from(th) > u64::from(tw) * u64::from(sh);

    let full_source = Rect::new(sw, sh, sw, sh);
    let full_target = Rect::new(tw, th, tw, th);
    let (from, to) = match (fit, source_is_wider) {
        (FitMode::CenterCrop, true) => (Rect::new(scaled(sh, tw, th, sw), sh, sw, sh), full_target),
        (FitMode::CenterCrop, false) => {
            (Rect::new(sw, scaled(sw, th, tw, sh), sw, sh), full_target)
        }
        (FitMode::Contain, true) => (full_source, Rect::new(tw, scaled(tw, sh, sw, th), tw, th)),
        (FitMode::Contain, false) => (full_source, Rect::new(scaled(th, sw, sh, tw), th, tw, th)),
    };

    let columns: Vec<Vec<(u32, u64)>> = (0..to.width)
        .map(|x| coverage(x, from.x, from.width, to.width))
        .collect();
    let [r, g, b] = background;
    let mut bytes = Vec::with_capacity(target.frame_bytes());
    for y in 0..th {
        let rows = (y >= to.y && y < to.y + to.height)
            .then(|| coverage(y - to.y, from.y, from.height, to.height));
        for x in 0..tw {
            let pixel = match &rows {
                Some(rows) if x >= to.x && x < to.x + to.width => {
                    average(source, &columns[(x - to.x) as usize], rows)
                }
                _ => [r, g, b, 255],
            };
            push_pixel(&mut bytes, pixel, target, background);
        }
    }
    RenderedFrame {
        target: *target,
        bytes,
    }
}

/// A `width` x `height` area centred in an outer area.
struct Rect {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

impl Rect {
    fn new(width: u32, height: u32, outer_width: u32, outer_height: u32) -> Self {
        Self {
            x: (outer_width - width) / 2,
            y: (outer_height - height) / 2,
            width,
            height,
        }
    }
}

/// `value * numerator / denominator`, rounded to nearest and kept within `1..=max`.
fn scaled(value: u32, numerator: u32, denominator: u32, max: u32) -> u32 {
    let (value, numerator, denominator) = (
        u64::from(value),
        u64::from(numerator),
        u64::from(denominator),
    );
    let rounded = (value * numerator + denominator / 2) / denominator;
    rounded.clamp(1, u64::from(max)) as u32
}

/// Source positions under target position `index`, each with its share of the overlap.
/// Lengths are in units of 1/`to_len` source pixels, so the shares are exact integers.
fn coverage(index: u32, from_start: u32, from_len: u32, to_len: u32) -> Vec<(u32, u64)> {
    let (from_len, to_len) = (u64::from(from_len), u64::from(to_len));
    let start = u64::from(index) * from_len;
    let end = start + from_len;
    (start / to_len..end.div_ceil(to_len))
        .map(|i| {
            let overlap = end.min((i + 1) * to_len) - start.max(i * to_len);
            (from_start + i as u32, overlap)
        })
        .collect()
}

/// Alpha-weighted mean, so the hidden colour of transparent pixels does not bleed in.
fn average(source: &SourceImage, columns: &[(u32, u64)], rows: &[(u32, u64)]) -> [u8; 4] {
    let mut color = [0u64; 3];
    let (mut alpha, mut area) = (0u64, 0u64);
    for &(y, row_weight) in rows {
        for &(x, column_weight) in columns {
            let offset = (y as usize * source.width as usize + x as usize) * 4;
            let pixel = &source.rgba[offset..offset + 4];
            let weight = row_weight * column_weight;
            let weighted_alpha = weight * u64::from(pixel[3]);
            for (sum, &channel) in color.iter_mut().zip(pixel) {
                *sum += weighted_alpha * u64::from(channel);
            }
            alpha += weighted_alpha;
            area += weight;
        }
    }
    if alpha == 0 {
        return [0; 4];
    }
    let mean = |sum: u64, weight: u64| ((sum + weight / 2) / weight) as u8;
    [
        mean(color[0], alpha),
        mean(color[1], alpha),
        mean(color[2], alpha),
        mean(alpha, area),
    ]
}

fn push_pixel(bytes: &mut Vec<u8>, pixel: [u8; 4], target: &DisplayTarget, background: [u8; 3]) {
    match target.format {
        ColorFormat::Rgba8 => bytes.extend(pixel),
        ColorFormat::Rgb565 => {
            let alpha = u16::from(pixel[3]);
            let blend = |i: usize| {
                let sum = u16::from(pixel[i]) * alpha + u16::from(background[i]) * (255 - alpha);
                ((sum + 127) / 255) as u8
            };
            let packed = pack_rgb565(blend(0), blend(1), blend(2));
            bytes.extend(match target.byte_order {
                ByteOrder::LittleEndian => packed.to_le_bytes(),
                ByteOrder::BigEndian => packed.to_be_bytes(),
            });
        }
    }
}

fn pack_rgb565(r: u8, g: u8, b: u8) -> u16 {
    (u16::from(r >> 3) << 11) | (u16::from(g >> 2) << 5) | u16::from(b >> 3)
}

pub(crate) fn check_size(
    what: &'static str,
    width: u32,
    height: u32,
    max: u32,
) -> Result<(), DisplayError> {
    if (1..=max).contains(&width) && (1..=max).contains(&height) {
        Ok(())
    } else {
        Err(DisplayError::InvalidSize {
            what,
            width,
            height,
            max,
        })
    }
}

fn check_buffer(width: u32, height: u32, channels: usize, len: usize) -> Result<(), DisplayError> {
    check_size("source", width, height, MAX_SOURCE_SIDE)?;
    let expected = width as usize * height as usize * channels;
    if len == expected {
        Ok(())
    } else {
        Err(DisplayError::WrongBufferLength {
            actual: len,
            expected,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: [u8; 3] = [255, 0, 0];
    const GREEN: [u8; 3] = [0, 255, 0];
    const BLUE: [u8; 3] = [0, 0, 255];
    const BLACK: [u8; 3] = [0, 0, 0];

    fn rgba_target(width: u32, height: u32) -> DisplayTarget {
        DisplayTarget::new(width, height, ColorFormat::Rgba8, ByteOrder::LittleEndian).unwrap()
    }

    fn image(width: u32, height: u32, pixels: &[[u8; 3]]) -> SourceImage {
        SourceImage::from_rgb888(width, height, &pixels.concat()).unwrap()
    }

    #[test]
    fn frames_turn_clockwise_and_tiles_are_cut_out() {
        let source = image(3, 1, &[RED, GREEN, BLUE]);
        let frame = render(&source, &rgba_target(3, 1), FitMode::Contain, BLACK);
        let colors = |frame: &RenderedFrame| -> Vec<[u8; 3]> {
            let pixels = frame.bytes().as_chunks::<4>().0;
            pixels.iter().map(|p| [p[0], p[1], p[2]]).collect()
        };
        let quarter = frame.turned(1);
        assert_eq!(
            (quarter.target().width(), quarter.target().height()),
            (1, 3)
        );
        assert_eq!(colors(&quarter), [RED, GREEN, BLUE]);
        assert_eq!(colors(&frame.turned(2)), [BLUE, GREEN, RED]);
        assert_eq!(colors(&frame.turned(3)), [BLUE, GREEN, RED]);
        assert_eq!(quarter.turned(3).key(), frame.key());
        assert!(matches!(frame.turned(4), Cow::Borrowed(_)));
        assert_ne!(frame.turned(2).key(), frame.key());

        assert_eq!(source.tile(1, 1, 0).unwrap(), image(1, 1, &[GREEN]));
        assert!(source.tile(1, 3, 0).is_none() && source.tile(2, 0, 0).is_none());
    }

    /// Renders to RGBA and returns the RGB part of every pixel.
    fn pixels(source: &SourceImage, width: u32, height: u32, fit: FitMode) -> Vec<[u8; 3]> {
        render(source, &rgba_target(width, height), fit, BLACK)
            .bytes()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| [p[0], p[1], p[2]])
            .collect()
    }

    #[test]
    fn rgb565_packs_known_colours_in_both_byte_orders() {
        let source = image(4, 1, &[RED, GREEN, BLUE, [255, 255, 255]]);
        let bytes = |order| {
            let target = DisplayTarget::new(4, 1, ColorFormat::Rgb565, order).unwrap();
            let frame = render(&source, &target, FitMode::Contain, BLACK);
            assert_eq!(frame.bytes().len(), target.frame_bytes());
            frame.bytes().to_vec()
        };
        assert_eq!(
            bytes(ByteOrder::BigEndian),
            [0xF8, 0x00, 0x07, 0xE0, 0x00, 0x1F, 0xFF, 0xFF]
        );
        assert_eq!(
            bytes(ByteOrder::LittleEndian),
            [0x00, 0xF8, 0xE0, 0x07, 0x1F, 0x00, 0xFF, 0xFF]
        );
    }

    #[test]
    fn same_size_is_unchanged_in_both_modes() {
        let colours = [RED, GREEN, BLUE, [1, 2, 3], [9, 8, 7], [250, 251, 252]];
        let source = image(3, 2, &colours);
        for fit in [FitMode::CenterCrop, FitMode::Contain] {
            assert_eq!(pixels(&source, 3, 2, fit), colours);
        }
    }

    #[test]
    fn center_crop_cuts_the_long_side_equally() {
        let wide = image(4, 2, &[RED, GREEN, BLUE, RED, RED, GREEN, BLUE, RED]);
        assert_eq!(
            pixels(&wide, 2, 2, FitMode::CenterCrop),
            [GREEN, BLUE, GREEN, BLUE]
        );
        let tall = image(1, 3, &[RED, GREEN, BLUE]);
        assert_eq!(pixels(&tall, 1, 1, FitMode::CenterCrop), [GREEN]);
    }

    #[test]
    fn contain_keeps_everything_and_pads_with_background() {
        let wide = image(4, 2, &[GREEN; 8]);
        let mut expected = vec![BLACK; 4];
        expected.extend([GREEN; 8]);
        expected.extend([BLACK; 4]);
        assert_eq!(pixels(&wide, 4, 4, FitMode::Contain), expected);

        let tall = image(1, 2, &[GREEN; 2]);
        assert_eq!(
            pixels(&tall, 4, 2, FitMode::Contain),
            [BLACK, GREEN, BLACK, BLACK, BLACK, GREEN, BLACK, BLACK]
        );
    }

    #[test]
    fn scaling_averages_down_and_repeats_up() {
        let source = image(2, 1, &[[0; 3], [255; 3]]);
        assert_eq!(pixels(&source, 1, 1, FitMode::Contain), [[128; 3]]);
        let square = image(2, 2, &[[0; 3], [255; 3], [255; 3], [0; 3]]);
        assert_eq!(pixels(&square, 1, 1, FitMode::Contain), [[128; 3]]);
        assert_eq!(
            pixels(&source, 4, 2, FitMode::Contain)[..4],
            [[0; 3], [0; 3], [255; 3], [255; 3]]
        );
        // 3 -> 2: the middle pixel is shared equally by both halves.
        let three = image(3, 3, &[[0; 3], [90; 3], [30; 3]].repeat(3));
        assert_eq!(
            pixels(&three, 2, 2, FitMode::Contain)[..2],
            [[30; 3], [50; 3]]
        );
    }

    #[test]
    fn transparency_blends_for_rgb565_and_survives_for_rgba8() {
        let source = SourceImage::from_rgba8(1, 1, vec![255, 0, 0, 0]).unwrap();
        let rgb565 = DisplayTarget::new(1, 1, ColorFormat::Rgb565, ByteOrder::BigEndian).unwrap();
        let frame = render(&source, &rgb565, FitMode::Contain, BLUE);
        assert_eq!(frame.bytes(), [0x00, 0x1F]);
        let frame = render(&source, &rgba_target(1, 1), FitMode::Contain, BLUE);
        assert_eq!(frame.bytes()[3], 0);

        // The red hidden behind alpha 0 must not tint the green next to it.
        let edge =
            SourceImage::from_rgba8(2, 2, [[255, 0, 0, 0], [0, 255, 0, 255]].repeat(2).concat())
                .unwrap();
        let frame = render(&edge, &rgba_target(1, 1), FitMode::Contain, BLACK);
        assert_eq!(frame.bytes(), [0, 255, 0, 128]);
    }

    #[test]
    fn extreme_shapes_always_give_a_full_frame() {
        for (sw, sh) in [(1, 1), (1, MAX_SOURCE_SIDE), (MAX_SOURCE_SIDE, 1), (7, 13)] {
            let source = image(sw, sh, &vec![GREEN; (sw * sh) as usize]);
            for (tw, th) in [(1, 1), (72, 72), (31, 5), (1, 64)] {
                for fit in [FitMode::CenterCrop, FitMode::Contain] {
                    let out = pixels(&source, tw, th, fit);
                    assert_eq!(out.len(), (tw * th) as usize);
                    assert!(out.contains(&GREEN));
                    if fit == FitMode::CenterCrop {
                        assert!(out.iter().all(|p| *p == GREEN));
                    }
                }
            }
        }
    }

    #[test]
    fn invalid_sizes_and_buffers_are_rejected() {
        let target = |w, h| DisplayTarget::new(w, h, ColorFormat::Rgba8, ByteOrder::BigEndian);
        assert!(target(0, 1).is_err());
        assert!(target(1, MAX_TARGET_SIDE + 1).is_err());
        assert!(SourceImage::from_rgb888(0, 0, &[]).is_err());
        assert!(SourceImage::from_rgba8(MAX_SOURCE_SIDE + 1, 1, vec![]).is_err());
        assert_eq!(
            SourceImage::from_rgb888(2, 2, &[0; 11]),
            Err(DisplayError::WrongBufferLength {
                actual: 11,
                expected: 12,
            })
        );
    }
}
