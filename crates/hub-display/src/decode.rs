//! PNG and GIF files to device-ready frames.
//!
//! Files come from users and shared profiles, so the size, frame count and total pixel data
//! are checked before anything is allocated for them.

use crate::image::check_size;
use crate::{
    render, AnimatedIcon, AnimationFrame, DisplayError, DisplayTarget, FitMode, LoopMode,
    SourceImage, MAX_ANIMATION_BYTES,
};
use std::io::Cursor;

/// Largest width and height of a PNG, a GIF or a single GIF frame.
pub const MAX_DECODE_SIDE: u32 = 2048;
pub const MAX_DECODE_FRAMES: usize = 120;
/// Limit on the RGBA data of all frames of one file together: 256 MiB. It bounds the work;
/// far less is in memory at once, because each GIF frame is scaled before the next is read.
pub const MAX_DECODED_BYTES: usize = 256 * 1024 * 1024;

/// What the PNG decoder may allocate for itself, next to the picture.
const PNG_WORK_BYTES: usize = 16 * 1024 * 1024;

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const GIF_SIGNATURES: [&[u8]; 2] = [b"GIF87a", b"GIF89a"];

struct GifLimits {
    frames: usize,
    decoded_bytes: usize,
    rendered_bytes: usize,
}

const GIF_LIMITS: GifLimits = GifLimits {
    frames: MAX_DECODE_FRAMES,
    decoded_bytes: MAX_DECODED_BYTES,
    rendered_bytes: MAX_ANIMATION_BYTES,
};

/// Turns the bytes of a PNG or GIF file into frames for `target`. A PNG gives one frame.
///
/// Each frame's [`key`](crate::RenderedFrame::key) works with [`crate::FrameCache`].
/// `fit` and `background` mean the same as in [`render`].
pub fn render_icon(
    file: &[u8],
    target: &DisplayTarget,
    fit: FitMode,
    background: [u8; 3],
) -> Result<AnimatedIcon, DisplayError> {
    if file.starts_with(PNG_SIGNATURE) {
        let still = AnimationFrame {
            frame: render(&decode_png(file)?, target, fit, background),
            delay_ms: 0,
        };
        AnimatedIcon::new(vec![still], LoopMode::Forever)
    } else if GIF_SIGNATURES.iter().any(|s| file.starts_with(s)) {
        render_gif(file, target, fit, background, &GIF_LIMITS)
    } else {
        Err(DisplayError::UnknownImageFormat)
    }
}

/// Decodes any PNG colour type to RGBA. For an animated PNG this is its still picture.
pub fn decode_png(file: &[u8]) -> Result<SourceImage, DisplayError> {
    let invalid = |error: png::DecodingError| DisplayError::InvalidImage {
        format: "PNG",
        reason: error.to_string(),
    };
    let limits = png::Limits {
        bytes: PNG_WORK_BYTES,
    };
    let mut decoder = png::Decoder::new_with_limits(Cursor::new(file), limits);
    // Compressed text and colour profiles are not needed and could expand a lot.
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    decoder.set_transformations(
        png::Transformations::EXPAND | png::Transformations::ALPHA | png::Transformations::STRIP_16,
    );
    let header = decoder.read_header_info().map_err(invalid)?;
    let (width, height) = (header.width, header.height);
    check_size("PNG", width, height, MAX_DECODE_SIDE)?;

    let mut reader = decoder.read_info().map_err(invalid)?;
    let (color, _) = reader.output_color_type();
    let mut pixels = vec![0; width as usize * height as usize * color.samples()];
    reader.next_frame(&mut pixels).map_err(invalid)?;
    // With `ALPHA` set only these two layouts are left.
    if color == png::ColorType::GrayscaleAlpha {
        pixels = (pixels.as_chunks::<2>().0.iter())
            .flat_map(|&[grey, alpha]| [grey, grey, grey, alpha])
            .collect();
    }
    SourceImage::from_rgba8(width, height, pixels)
}

fn render_gif(
    file: &[u8],
    target: &DisplayTarget,
    fit: FitMode,
    background: [u8; 3],
    limits: &GifLimits,
) -> Result<AnimatedIcon, DisplayError> {
    let invalid = |error: gif::DecodingError| DisplayError::InvalidImage {
        format: "GIF",
        reason: error.to_string(),
    };
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let mut decoder = options.read_info(file).map_err(invalid)?;
    let (width, height) = (u32::from(decoder.width()), u32::from(decoder.height()));
    check_size("GIF", width, height, MAX_DECODE_SIDE)?;

    let canvas_bytes = width as usize * height as usize * 4;
    let mut canvas = SourceImage::from_rgba8(width, height, vec![0; canvas_bytes])?;
    let mut patch = Vec::new();
    let mut decoded_bytes = 0;
    let mut frames: Vec<AnimationFrame> = Vec::new();

    loop {
        let info = match decoder.next_frame_info() {
            Ok(Some(info)) => info,
            Ok(None) => break,
            // Many real files lack the end marker; the frames before it are complete.
            Err(gif::DecodingError::UnexpectedEof) if !frames.is_empty() => break,
            Err(error) => return Err(invalid(error)),
        };
        let area = Area {
            left: info.left.into(),
            top: info.top.into(),
            width: info.width.into(),
            height: info.height.into(),
        };
        let dispose = info.dispose;
        let delay_ms = u32::from(info.delay) * 10;

        if frames.len() == limits.frames {
            return Err(DisplayError::TooManyFrames { max: limits.frames });
        }
        check_size(
            "GIF frame",
            info.width.into(),
            info.height.into(),
            MAX_DECODE_SIDE,
        )?;
        let patch_bytes = area.width * area.height * 4;
        decoded_bytes += canvas_bytes.max(patch_bytes);
        if decoded_bytes > limits.decoded_bytes {
            return Err(DisplayError::DecodedImageTooLarge {
                max: limits.decoded_bytes,
            });
        }
        if (frames.len() + 1) * target.frame_bytes() > limits.rendered_bytes {
            return Err(DisplayError::AnimationTooLarge);
        }

        patch.clear();
        patch.resize(patch_bytes, 0);
        decoder.read_into_buffer(&mut patch).map_err(invalid)?;
        let before = (dispose == gif::DisposalMethod::Previous).then(|| canvas.clone());
        area.draw(&mut canvas, &patch);
        frames.push(AnimationFrame {
            frame: render(&canvas, target, fit, background),
            delay_ms,
        });
        match (dispose, before) {
            (_, Some(before)) => canvas = before,
            // As in web browsers, this clears to transparent, not to the background colour.
            (gif::DisposalMethod::Background, None) => area.clear(&mut canvas),
            _ => {}
        }
    }

    let loop_mode = match decoder.repeat() {
        gif::Repeat::Infinite => LoopMode::Forever,
        // The file stores how often to repeat after the first play.
        gif::Repeat::Finite(repeats) => LoopMode::Times(u32::from(repeats) + 1),
    };
    AnimatedIcon::new(frames, loop_mode)
}

/// The part of the GIF canvas that one frame covers. It may stick out over the edge.
struct Area {
    left: usize,
    top: usize,
    width: usize,
    height: usize,
}

impl Area {
    fn draw(&self, canvas: &mut SourceImage, patch: &[u8]) {
        for (row, source) in patch.chunks_exact(self.width * 4).enumerate() {
            let pixels = source.as_chunks::<4>().0;
            for (old, new) in self.row(canvas, row).iter_mut().zip(pixels) {
                if new[3] != 0 {
                    *old = *new;
                }
            }
        }
    }

    fn clear(&self, canvas: &mut SourceImage) {
        for row in 0..self.height {
            self.row(canvas, row).fill([0; 4]);
        }
    }

    /// The canvas pixels under row `row`, without those outside the canvas.
    fn row<'a>(&self, canvas: &'a mut SourceImage, row: usize) -> &'a mut [[u8; 4]] {
        let canvas_width = canvas.width as usize;
        let left = self.left.min(canvas_width);
        let right = (self.left + self.width).min(canvas_width);
        let start = (self.top + row) * canvas_width;
        canvas
            .rgba
            .as_chunks_mut::<4>()
            .0
            .get_mut(start + left..start + right)
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ByteOrder, ColorFormat, FrameCache};
    use gif::DisposalMethod;

    const RED: [u8; 4] = [255, 0, 0, 255];
    const GREEN: [u8; 4] = [0, 255, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    const CLEAR: [u8; 4] = [0; 4];
    /// Colours 0 to 2; index 3 is the transparent one.
    const PALETTE: [u8; 12] = [255, 0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0];

    fn target(width: u32, height: u32, format: ColorFormat) -> DisplayTarget {
        DisplayTarget::new(width, height, format, ByteOrder::BigEndian).unwrap()
    }

    fn icon(file: &[u8], width: u32, height: u32) -> Result<AnimatedIcon, DisplayError> {
        let target = target(width, height, ColorFormat::Rgba8);
        render_icon(file, &target, FitMode::Contain, [0; 3])
    }

    fn png_file(
        size: (u32, u32),
        color: png::ColorType,
        depth: png::BitDepth,
        data: &[u8],
    ) -> Vec<u8> {
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, size.0, size.1);
        encoder.set_color(color);
        encoder.set_depth(depth);
        if color == png::ColorType::Indexed {
            encoder.set_palette(&PALETTE[..]);
            encoder.set_trns(&[255, 255, 255, 0][..]);
        }
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(data).unwrap();
        writer.finish().unwrap();
        file
    }

    fn rgba_png(pixels: &[[u8; 4]]) -> Vec<u8> {
        png_file(
            (pixels.len() as u32, 1),
            png::ColorType::Rgba,
            png::BitDepth::Eight,
            &pixels.concat(),
        )
    }

    fn gif_frame(
        (left, top, width, height): (u16, u16, u16, u16),
        indices: &[u8],
        dispose: DisposalMethod,
    ) -> gif::Frame<'static> {
        gif::Frame {
            left,
            top,
            dispose,
            delay: 5,
            ..gif::Frame::from_indexed_pixels(width, height, indices.to_vec(), Some(3))
        }
    }

    fn gif_file(
        width: u16,
        height: u16,
        repeat: gif::Repeat,
        frames: &[gif::Frame<'_>],
    ) -> Vec<u8> {
        let mut file = Vec::new();
        let mut encoder = gif::Encoder::new(&mut file, width, height, &PALETTE).unwrap();
        encoder.set_repeat(repeat).unwrap();
        for frame in frames {
            encoder.write_frame(frame).unwrap();
        }
        drop(encoder);
        file
    }

    fn dots(count: usize) -> Vec<u8> {
        let dot = gif_frame((0, 0, 1, 1), &[0], DisposalMethod::Keep);
        gif_file(1, 1, gif::Repeat::Infinite, &vec![dot; count])
    }

    fn assert_invalid<T: std::fmt::Debug>(result: Result<T, DisplayError>, expected: &str) {
        match result {
            Err(DisplayError::InvalidImage { format, .. }) => assert_eq!(format, expected),
            other => panic!("expected an invalid {expected}, got {other:?}"),
        }
    }

    #[test]
    fn png_colour_types_all_become_rgba() {
        use png::{BitDepth, ColorType};
        type Case = (ColorType, BitDepth, &'static [u8], [[u8; 4]; 2]);
        let cases: [Case; 6] = [
            (
                ColorType::Rgba,
                BitDepth::Eight,
                &[255, 0, 0, 255, 1, 2, 3, 4],
                [RED, [1, 2, 3, 4]],
            ),
            (
                ColorType::Rgb,
                BitDepth::Eight,
                &[255, 0, 0, 0, 255, 0],
                [RED, GREEN],
            ),
            (
                ColorType::Grayscale,
                BitDepth::One,
                &[0b0100_0000],
                [[0, 0, 0, 255], [255; 4]],
            ),
            (
                ColorType::GrayscaleAlpha,
                BitDepth::Eight,
                &[9, 255, 7, 0],
                [[9, 9, 9, 255], [7, 7, 7, 0]],
            ),
            (
                ColorType::Indexed,
                BitDepth::Two,
                &[0b1011_0000],
                [BLUE, CLEAR],
            ),
            (
                ColorType::Rgb,
                BitDepth::Sixteen,
                &[255, 9, 0, 9, 0, 9, 0, 9, 255, 9, 0, 9],
                [RED, GREEN],
            ),
        ];
        for (color, depth, data, expected) in cases {
            let image = decode_png(&png_file((2, 1), color, depth, data)).unwrap();
            assert_eq!(image.rgba, expected.concat(), "{color:?} {depth:?}");
        }
    }

    #[test]
    fn png_file_to_rgb565_with_a_cache_key() {
        let file = rgba_png(&[RED, GREEN]);
        let target = target(2, 1, ColorFormat::Rgb565);
        let icon = render_icon(&file, &target, FitMode::Contain, [0; 3]).unwrap();
        let [still] = icon.frames() else {
            panic!("a PNG has one frame");
        };
        assert_eq!(still.frame.bytes(), [0xF8, 0x00, 0x07, 0xE0]);
        assert_eq!(icon.frame_at(1_000).next_in_ms, None);

        let mut cache = FrameCache::new();
        cache.mark_sent(0, still.frame.key());
        let again = render_icon(&file, &target, FitMode::Contain, [0; 3]).unwrap();
        assert!(!cache.needs_send(0, again.frames()[0].frame.key()));
    }

    #[test]
    fn gif_frames_build_on_each_other_as_the_file_says() {
        let all = (0, 0, 3, 1);
        let middle = (1, 0, 1, 1);
        let file = gif_file(
            3,
            1,
            gif::Repeat::Infinite,
            &[
                gif_frame(all, &[0, 0, 0], DisposalMethod::Keep),
                // Undone afterwards.
                gif_frame(middle, &[1], DisposalMethod::Previous),
                // Transparent pixels keep what is below. The middle is cleared afterwards.
                gif_frame((1, 0, 2, 1), &[3, 2], DisposalMethod::Keep),
                gif_frame(middle, &[1], DisposalMethod::Background),
                gif_frame((0, 0, 1, 1), &[3], DisposalMethod::Any),
            ],
        );
        let icon = icon(&file, 3, 1).unwrap();
        let frames: Vec<_> = icon.frames().iter().map(|f| f.frame.bytes()).collect();
        assert_eq!(
            frames,
            [
                [RED, RED, RED].concat(),
                [RED, GREEN, RED].concat(),
                [RED, RED, BLUE].concat(),
                [RED, GREEN, BLUE].concat(),
                [RED, CLEAR, BLUE].concat(),
            ]
        );
        assert!(icon.frames().iter().all(|f| f.delay_ms == 50));
        assert_eq!(icon.frame_at(50).index, 1);
        assert_eq!(icon.frame_at(250).index, 0);
    }

    #[test]
    fn gif_repeat_counts_come_after_the_first_play() {
        let dot = |i| gif_frame((0, 0, 1, 1), &[i], DisposalMethod::Keep);
        let held_after = |repeat, ms| {
            let icon = icon(&gif_file(1, 1, repeat, &[dot(0), dot(1)]), 1, 1).unwrap();
            icon.frame_at(ms - 60).next_in_ms.is_some() && icon.frame_at(ms).next_in_ms.is_none()
        };
        assert!(held_after(gif::Repeat::Finite(0), 100));
        assert!(held_after(gif::Repeat::Finite(2), 300));
        assert!(!held_after(gif::Repeat::Infinite, 100_000));
    }

    #[test]
    fn gif_frames_may_stick_out_of_the_canvas() {
        let file = gif_file(
            2,
            2,
            gif::Repeat::Infinite,
            &[
                gif_frame((1, 1, 3, 3), &[0; 9], DisposalMethod::Background),
                gif_frame((9, 9, 1, 1), &[1], DisposalMethod::Background),
            ],
        );
        let icon = icon(&file, 2, 2).unwrap();
        assert_eq!(
            icon.frames()[0].frame.bytes(),
            [CLEAR, CLEAR, CLEAR, RED].concat()
        );
        assert_eq!(icon.frames()[1].frame.bytes(), [CLEAR; 4].concat());
    }

    #[test]
    fn huge_sizes_are_refused_from_the_header_alone() {
        let too_big = |what, width, height| DisplayError::InvalidSize {
            what,
            width,
            height,
            max: MAX_DECODE_SIDE,
        };
        let mut png = Vec::new();
        drop(png::Encoder::new(&mut png, 60_000, 60_000).write_header());
        assert_eq!(decode_png(&png), Err(too_big("PNG", 60_000, 60_000)));

        let gif = gif_file(65_535, 1, gif::Repeat::Infinite, &[]);
        assert_eq!(icon(&gif, 1, 1), Err(too_big("GIF", 65_535, 1)));

        let wide = gif_frame((0, 0, 2_049, 1), &[0; 2_049], DisposalMethod::Keep);
        let gif = gif_file(1, 1, gif::Repeat::Infinite, &[wide]);
        assert_eq!(icon(&gif, 1, 1), Err(too_big("GIF frame", 2_049, 1)));
    }

    #[test]
    fn frame_count_and_total_data_are_limited() {
        let full = icon(&dots(MAX_DECODE_FRAMES), 1, 1).unwrap();
        assert_eq!(full.frames().len(), MAX_DECODE_FRAMES);
        assert_eq!(
            icon(&dots(MAX_DECODE_FRAMES + 1), 1, 1),
            Err(DisplayError::TooManyFrames {
                max: MAX_DECODE_FRAMES
            })
        );

        // Three frames of one RGBA pixel each: 12 bytes read and 12 bytes rendered.
        let rgba = target(1, 1, ColorFormat::Rgba8);
        let with_limits = |decoded_bytes, rendered_bytes| {
            let limits = GifLimits {
                frames: 10,
                decoded_bytes,
                rendered_bytes,
            };
            render_gif(&dots(3), &rgba, FitMode::Contain, [0; 3], &limits)
        };
        assert!(with_limits(12, 12).is_ok());
        assert_eq!(
            with_limits(11, 12),
            Err(DisplayError::DecodedImageTooLarge { max: 11 })
        );
        assert_eq!(with_limits(12, 11), Err(DisplayError::AnimationTooLarge));
    }

    #[test]
    fn wrong_and_empty_files_are_refused() {
        for file in [&b""[..], b"GIF", b"\x89PNG", b"BM123456", b"GIF90a......."] {
            assert_eq!(icon(file, 1, 1), Err(DisplayError::UnknownImageFormat));
        }
        assert_invalid(icon(PNG_SIGNATURE, 1, 1), "PNG");
        assert_invalid(icon(b"GIF89a", 1, 1), "GIF");
        let no_frames = gif_file(1, 1, gif::Repeat::Infinite, &[]);
        assert_eq!(icon(&no_frames, 1, 1), Err(DisplayError::EmptyAnimation));
    }

    /// Whatever a damaged file does, it must not panic.
    #[test]
    fn damaged_files_never_panic() {
        let frames = [
            gif_frame((0, 0, 4, 4), &[0, 1, 2, 3].repeat(4), DisposalMethod::Keep),
            gif_frame((1, 1, 2, 2), &[1; 4], DisposalMethod::Previous),
        ];
        let gif = gif_file(4, 4, gif::Repeat::Finite(1), &frames);
        let png = rgba_png(&[RED, GREEN, BLUE, CLEAR]);
        for file in [gif, png] {
            for cut in 0..file.len() - 1 {
                let _ = icon(&file[..cut], 2, 2);
            }
            for position in 0..file.len() {
                for flip in [0x01, 0x80, 0xFF] {
                    let mut damaged = file.clone();
                    damaged[position] ^= flip;
                    let _ = icon(&damaged, 2, 2);
                }
            }
            assert_eq!(icon(&file[..file.len() - 1], 2, 2).err(), None);
            let half = &file[..file.len() / 2];
            assert!(icon(half, 2, 2).is_err());
        }
    }
}
