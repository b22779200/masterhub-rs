//! Bounded, memory-only image previews. No filesystem names enter this boundary.
use hub_display::{render_icon, AnimatedIcon, ByteOrder, ColorFormat, DisplayTarget, FitMode};
use serde_json::{json, Value};

pub(crate) const MAX_PREVIEW_BODY: usize = 90_000;
const MAX_FILE: usize = 65_536;

/// A checked request with a picture in it.
pub(crate) struct Upload {
    pub body: Value,
    pub file: Vec<u8>,
    width: u32,
    height: u32,
}

/// Shared by the preview and the screens.
pub(crate) fn parse_upload(raw: &[u8]) -> Result<Upload, (u16, &'static str)> {
    if raw.len() > MAX_PREVIEW_BODY {
        return Err((413, "preview body too large"));
    }
    let body: Value = serde_json::from_slice(raw).map_err(|_| (400, "invalid JSON"))?;
    let encoded = body["data_base64"]
        .as_str()
        .ok_or((400, "data_base64 required"))?;
    if encoded.len() > MAX_FILE.div_ceil(3) * 4 {
        return Err((413, "image too large"));
    }
    let file = decode_base64(encoded).ok_or((400, "invalid base64"))?;
    if file.len() > MAX_FILE {
        return Err((413, "image too large"));
    }
    // Reject large source canvases before the decoder allocates pixel buffers.
    let source_size = if file.starts_with(b"\x89PNG\r\n\x1a\n") && file.len() >= 24 {
        Some((
            u32::from_be_bytes(file[16..20].try_into().unwrap()),
            u32::from_be_bytes(file[20..24].try_into().unwrap()),
        ))
    } else if (file.starts_with(b"GIF89a") || file.starts_with(b"GIF87a")) && file.len() >= 10 {
        Some((
            u32::from(u16::from_le_bytes([file[6], file[7]])),
            u32::from(u16::from_le_bytes([file[8], file[9]])),
        ))
    } else {
        None
    };
    if !source_size.is_some_and(|(w, h)| (1..=256).contains(&w) && (1..=256).contains(&h)) {
        return Err((400, "use a PNG or GIF up to 256 by 256"));
    }
    let side = |name: &str| -> Result<u32, (u16, &'static str)> {
        if body.get(name).is_none() {
            return Ok(72);
        }
        body[name]
            .as_u64()
            .filter(|n| (1..=144).contains(n))
            .map(|n| n as u32)
            .ok_or((400, "preview dimensions must be 1..144"))
    };
    let (width, height) = (side("width")?, side("height")?);
    Ok(Upload {
        body,
        file,
        width,
        height,
    })
}

pub(crate) fn render_upload(
    file: &[u8],
    width: u32,
    height: u32,
) -> Result<AnimatedIcon, (u16, &'static str)> {
    let target = DisplayTarget::new(width, height, ColorFormat::Rgba8, ByteOrder::LittleEndian)
        .map_err(|_| (400, "invalid target"))?;
    render_icon(file, &target, FitMode::Contain, [0; 3])
        .map_err(|_| (400, "invalid or unsupported image"))
}

pub(crate) fn preview(raw: &[u8]) -> Result<Value, (u16, &'static str)> {
    let upload = parse_upload(raw)?;
    let icon = render_upload(&upload.file, upload.width, upload.height)?;
    let first = &icon.frames()[0].frame;
    let (width, height) = (first.target().width(), first.target().height());
    // Only the first frame crosses HTTP; animation metadata remains available without
    // multiplying response size or retaining an animation in the daemon.
    Ok(
        json!({"frame_count":icon.frames().len(), "width":width, "height":height,
        "cache_key_hex":format!("{:032x}",first.key().as_u128()), "rgba_base64":encode_base64(first.bytes())}),
    )
}

pub(crate) fn encode_base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let value = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for i in 0..4 {
            output.push(if i <= chunk.len() {
                char::from(ALPHABET[((value >> (18 - 6 * i)) & 63) as usize])
            } else {
                '='
            });
        }
    }
    output
}

pub(crate) fn decode_base64(input: &str) -> Option<Vec<u8>> {
    if input.is_empty() || !input.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(input.len() / 4 * 3);
    let digit = |b| match b {
        b'A'..=b'Z' => Some(b - b'A'),
        b'a'..=b'z' => Some(b - b'a' + 26),
        b'0'..=b'9' => Some(b - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    };
    for (i, c) in input.as_bytes().as_chunks::<4>().0.iter().enumerate() {
        let (a, b) = (digit(c[0])?, digit(c[1])?);
        let padding = if c[2] == b'=' {
            2
        } else if c[3] == b'=' {
            1
        } else {
            0
        };
        if padding > 0 && (i + 1 != input.len() / 4 || c[3] != b'=') {
            return None;
        }
        let d2 = if padding == 2 { 0 } else { digit(c[2])? };
        let d3 = if padding > 0 { 0 } else { digit(c[3])? };
        if (padding == 2 && b & 15 != 0) || (padding == 1 && d2 & 3 != 0) {
            return None;
        }
        out.push((a << 2) | (b >> 4));
        if padding < 2 {
            out.push((b << 4) | (d2 >> 2));
        }
        if padding == 0 {
            out.push((d2 << 6) | d3);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn canonical_base64_only() {
        for bytes in [b"f".as_slice(), b"fo", b"foo", &[251, 255]] {
            assert_eq!(decode_base64(&encode_base64(bytes)).unwrap(), bytes);
        }
        for invalid in ["", "A", "Zg=Z", "Zh==", "Zm9=", "Zg==Zg==", "!!!!", "=g=="] {
            assert!(decode_base64(invalid).is_none());
        }
    }
}
