//! The JPEG flavour the screens take: baseline, three components, no chroma subsampling.

use crate::{ColorFormat, DisplayError, RenderedFrame};
use image::codecs::jpeg::JpegEncoder;
use image::ExtendedColorType;

/// Tried in this order until the picture is small enough.
const QUALITIES: [u8; 6] = [90, 80, 70, 60, 45, 30];

/// Encodes an `Rgba8` frame over black, in at most `max_bytes`.
pub fn encode_jpeg(frame: &RenderedFrame, max_bytes: usize) -> Result<Vec<u8>, DisplayError> {
    let failed = DisplayError::JpegEncoding { max: max_bytes };
    if frame.target().format() != ColorFormat::Rgba8 {
        return Err(failed);
    }
    let rgb: Vec<u8> = frame
        .bytes()
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[r, g, b, a]| {
            [r, g, b].map(|c| ((u16::from(c) * u16::from(a) + 127) / 255) as u8)
        })
        .collect();
    let (width, height) = (frame.target().width(), frame.target().height());
    for quality in QUALITIES {
        let mut jpeg = Vec::new();
        JpegEncoder::new_with_quality(&mut jpeg, quality)
            .encode(&rgb, width, height, ExtendedColorType::Rgb8)
            .map_err(|_| failed.clone())?;
        if jpeg.len() <= max_bytes {
            return Ok(jpeg);
        }
    }
    Err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{render, ByteOrder, DisplayTarget, FitMode, SourceImage};

    fn frame(side: u32, format: ColorFormat, rgba: Vec<u8>) -> RenderedFrame {
        let target = DisplayTarget::new(side, side, format, ByteOrder::LittleEndian).unwrap();
        let source = SourceImage::from_rgba8(side, side, rgba).unwrap();
        render(&source, &target, FitMode::Contain, [0; 3])
    }

    /// Width, height and the three sampling bytes from the baseline frame header.
    fn header(jpeg: &[u8]) -> (u16, u16, [u8; 3]) {
        let at = jpeg.windows(2).position(|w| w == [0xff, 0xc0]).unwrap();
        let number = |i: usize| u16::from_be_bytes([jpeg[at + i], jpeg[at + i + 1]]);
        assert_eq!(jpeg[at + 9], 3);
        let sampling = [jpeg[at + 11], jpeg[at + 14], jpeg[at + 17]];
        (number(7), number(5), sampling)
    }

    #[test]
    fn frames_become_complete_baseline_pictures_that_fit() {
        for side in [72, 240] {
            // Noise is the worst case for the size.
            let mut seed = 1u32;
            let noise = (0..side * side * 4)
                .map(|_| {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (seed >> 24) as u8
                })
                .collect();
            let plain = [255, 0, 0, 255].repeat((side * side) as usize);
            let limit = 18 * 1024;
            let jpeg = encode_jpeg(&frame(side, ColorFormat::Rgba8, plain), limit).unwrap();
            assert!(jpeg.starts_with(&[0xff, 0xd8]) && jpeg.ends_with(&[0xff, 0xd9]));
            assert_eq!(header(&jpeg), (side as u16, side as u16, [0x11; 3]));
            match encode_jpeg(&frame(side, ColorFormat::Rgba8, noise), limit) {
                Ok(jpeg) => assert!(jpeg.len() <= limit),
                Err(error) => assert_eq!(error, DisplayError::JpegEncoding { max: limit }),
            }
        }
        let wrong = frame(1, ColorFormat::Rgb565, vec![0; 4]);
        assert!(encode_jpeg(&wrong, 1000).is_err());
        let right = frame(1, ColorFormat::Rgba8, vec![0; 4]);
        assert!(encode_jpeg(&right, 10).is_err());
    }
}
