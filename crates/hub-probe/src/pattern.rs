//! Test pictures that show at a glance whether order, direction and colours are right.
use hub_display::{
    encode_jpeg, render, ByteOrder, ColorFormat, DisplayTarget, FitMode, SourceImage,
};
use hub_hal::MAX_IMAGE_BYTES;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pattern {
    /// The number of the screen, counted from 1, with a red mark in the upper left corner.
    Numbers,
    /// Red, green, blue, white, yellow in turn. A single screen shows the first four at once.
    Colors,
    Black,
}

const RED: [u8; 3] = [255, 0, 0];
const COLORS: [[u8; 3]; 5] = [
    RED,
    [0, 255, 0],
    [0, 0, 255],
    [255, 255, 255],
    [255, 255, 0],
];

/// Rows of 3 dots, highest bit on the left.
const DIGITS: [[u8; 5]; 10] = [
    [7, 5, 5, 5, 7],
    [2, 6, 2, 2, 7],
    [7, 1, 7, 4, 7],
    [7, 1, 7, 1, 7],
    [5, 5, 7, 1, 1],
    [7, 4, 7, 1, 7],
    [7, 4, 7, 5, 7],
    [7, 1, 2, 2, 2],
    [7, 5, 7, 5, 7],
    [7, 5, 7, 1, 7],
];

/// The picture as JPEG, `side` pixels wide and high.
pub fn picture(pattern: Pattern, slot: u8, slots: u8, side: u32) -> Option<Vec<u8>> {
    let pixel = |x: u32, y: u32| match pattern {
        Pattern::Black => [0; 3],
        Pattern::Colors if slots > 1 => COLORS[usize::from(slot) % COLORS.len()],
        Pattern::Colors => COLORS[usize::from(x >= side / 2) + 2 * usize::from(y >= side / 2)],
        Pattern::Numbers if x < side / 5 && y < side / 5 => RED,
        Pattern::Numbers => {
            let on = number_dot(slot + 1, x, y, side);
            [
                if on { 255 } else { 0 },
                if on { 255 } else { 0 },
                40 + 215 * u8::from(on),
            ]
        }
    };
    let rgba = (0..side)
        .flat_map(|y| (0..side).map(move |x| (x, y)))
        .flat_map(|(x, y)| {
            let [r, g, b] = pixel(x, y);
            [r, g, b, 255]
        })
        .collect();
    let target =
        DisplayTarget::new(side, side, ColorFormat::Rgba8, ByteOrder::LittleEndian).ok()?;
    let source = SourceImage::from_rgba8(side, side, rgba).ok()?;
    let frame = render(&source, &target, FitMode::Contain, [0; 3]);
    encode_jpeg(&frame, MAX_IMAGE_BYTES).ok()
}

/// Two digits are 7 dots wide and 5 high, on a grid of 9 by 9.
fn number_dot(number: u8, x: u32, y: u32, side: u32) -> bool {
    let dot = side / 9;
    let digits: &[u8] = if number < 10 {
        &[number]
    } else {
        &[number / 10, number % 10]
    };
    let width = (digits.len() as u32 * 4 - 1) * dot;
    let (left, top) = ((side - width) / 2, (side - 5 * dot) / 2 + dot / 2);
    if x < left || y < top || x >= left + width || y >= top + 5 * dot {
        return false;
    }
    let (column, row) = ((x - left) / dot, (y - top) / dot);
    let digit = digits[(column / 4) as usize];
    column % 4 < 3 && DIGITS[usize::from(digit)][row as usize] >> (2 - column % 4) & 1 == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_can_be_sent_and_every_number_is_its_own() {
        for (slots, side) in [(15, 72), (1, 240)] {
            let mut seen = std::collections::HashSet::new();
            for slot in 0..slots {
                for pattern in [Pattern::Numbers, Pattern::Colors, Pattern::Black] {
                    let jpeg = picture(pattern, slot, slots, side).unwrap();
                    assert!(jpeg.len() <= MAX_IMAGE_BYTES);
                    if pattern == Pattern::Numbers {
                        assert!(seen.insert(jpeg));
                    }
                }
            }
        }
        let row = |y| {
            (0..72)
                .step_by(8)
                .map(|x| number_dot(1, x + 4, y, 72))
                .collect::<Vec<_>>()
        };
        assert!(row(20).iter().any(|&on| on) && !row(2).iter().any(|&on| on));
    }
}
