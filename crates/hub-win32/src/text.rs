//! Native Windows GDI UTF-16 text rasterizer for hardware key & dial screens.
//!
//! Renders crisp anti-aliased Traditional Chinese, Japanese, Korean, and Latin text
//! directly onto RGBA8 image buffers in the font of the language in use — zero extra crates.

/// The font of Windows with the letters of the language in use. For what it does not have, Windows
/// takes another one by itself.
#[cfg(windows)]
pub fn font_name() -> &'static str {
    match hub_lang::current() {
        "zh-Hant" => "Microsoft JhengHei UI",
        "zh-Hans" => "Microsoft YaHei UI",
        "ja" => "Yu Gothic UI",
        _ => "Segoe UI",
    }
}

/// Measures the pixel width of a single-line UTF-16 string in [`font_name`].
#[cfg(windows)]
pub fn measure_text_width(text: &str, font_px: i32, bold: bool) -> i32 {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::SIZE;
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateFontW, DeleteDC, DeleteObject, GetTextExtentPoint32W,
        SelectObject, ANTIALIASED_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH,
        FF_SWISS, FW_BOLD, FW_NORMAL, OUT_TT_PRECIS,
    };

    if text.is_empty() {
        return 0;
    }
    let wide: Vec<u16> = text.encode_utf16().collect();
    let face: Vec<u16> = font_name().encode_utf16().chain([0]).collect();
    unsafe {
        let hdc = CreateCompatibleDC(None);
        if hdc.is_invalid() {
            return 0;
        }
        let font = CreateFontW(
            -font_px.abs(),
            0,
            0,
            0,
            if bold {
                FW_BOLD.0 as i32
            } else {
                FW_NORMAL.0 as i32
            },
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_TT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            (DEFAULT_PITCH.0 | FF_SWISS.0) as u32,
            PCWSTR(face.as_ptr()),
        );
        let old_font = if !font.is_invalid() {
            Some(SelectObject(hdc, font.into()))
        } else {
            None
        };
        let mut sz = SIZE::default();
        let _ = GetTextExtentPoint32W(hdc, &wide, &mut sz);
        if let Some(old) = old_font {
            let _ = SelectObject(hdc, old);
            let _ = DeleteObject(font.into());
        }
        let _ = DeleteDC(hdc);
        sz.cx
    }
}

#[cfg(not(windows))]
pub fn measure_text_width(_text: &str, _font_px: i32, _bold: bool) -> i32 {
    0
}

/// Draws single-line anti-aliased text onto an RGBA8 buffer inside `rect = (left, top, right, bottom)`.
/// When `scroll_px` is `Some(offset)`, draws left-aligned at `rect.left - offset` clipped cleanly to `rect`
/// (without ellipsis) for smooth marquee scrolling.
#[cfg(windows)]
#[allow(clippy::too_many_arguments)]
pub fn draw_text_rgba_scrolled(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    text: &str,
    font_px: i32,
    bold: bool,
    color_rgb: [u8; 3],
    rect: (i32, i32, i32, i32),
    center: bool,
    scroll_px: Option<i32>,
) {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, DrawTextW,
        IntersectClipRect, SelectObject, SetBkMode, SetTextColor, ANTIALIASED_QUALITY, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH,
        DIB_RGB_COLORS, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOCLIP, DT_NOPREFIX, DT_SINGLELINE,
        DT_VCENTER, FF_SWISS, FW_BOLD, FW_NORMAL, OUT_TT_PRECIS, TRANSPARENT,
    };

    if text.is_empty() || width == 0 || height == 0 {
        return;
    }
    let expected = (width as usize)
        .saturating_mul(height as usize)
        .saturating_mul(4);
    if rgba.len() < expected {
        return;
    }

    let mut wide: Vec<u16> = text.encode_utf16().collect();
    let face: Vec<u16> = font_name().encode_utf16().chain([0]).collect();

    unsafe {
        let hdc = CreateCompatibleDC(None);
        if hdc.is_invalid() {
            return;
        }
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                biHeight: -(height as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let Ok(hbmp) = CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(hdc);
            return;
        };
        if bits.is_null() {
            let _ = DeleteObject(hbmp.into());
            let _ = DeleteDC(hdc);
            return;
        }
        let old_bmp = SelectObject(hdc, hbmp.into());
        let font = CreateFontW(
            -font_px.abs(),
            0,
            0,
            0,
            if bold {
                FW_BOLD.0 as i32
            } else {
                FW_NORMAL.0 as i32
            },
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_TT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            (DEFAULT_PITCH.0 | FF_SWISS.0) as u32,
            PCWSTR(face.as_ptr()),
        );
        let old_font = if !font.is_invalid() {
            Some(SelectObject(hdc, font.into()))
        } else {
            None
        };

        let _ = SetBkMode(hdc, TRANSPARENT);
        let _ = SetTextColor(hdc, windows::Win32::Foundation::COLORREF(0x00FF_FFFF));
        let clip_l = rect.0.max(0);
        let clip_t = rect.1.max(0);
        let clip_r = rect.2.min(width as i32);
        let clip_b = rect.3.min(height as i32);
        let _ = IntersectClipRect(hdc, clip_l, clip_t, clip_r, clip_b);
        let (mut rc, flags) = if let Some(offset) = scroll_px {
            (
                RECT {
                    left: clip_l - offset,
                    top: clip_t,
                    right: clip_r + 4096,
                    bottom: clip_b,
                },
                DT_SINGLELINE | DT_NOPREFIX | DT_VCENTER | DT_LEFT | DT_NOCLIP,
            )
        } else {
            let align = if center { DT_CENTER } else { DT_LEFT };
            (
                RECT {
                    left: clip_l,
                    top: clip_t,
                    right: clip_r,
                    bottom: clip_b,
                },
                DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS | DT_VCENTER | align,
            )
        };
        let _ = DrawTextW(hdc, &mut wide, &mut rc, flags);

        let src = std::slice::from_raw_parts(bits as *const u8, expected);
        let y0 = clip_t.max(0) as u32;
        let y1 = clip_b.max(0) as u32;
        let x0 = clip_l.max(0) as u32;
        let x1 = clip_r.max(0) as u32;
        for y in y0..y1 {
            for x in x0..x1 {
                let at = ((y * width + x) * 4) as usize;
                let cov = src[at].max(src[at + 1]).max(src[at + 2]);
                if cov == 0 {
                    continue;
                }
                let a = u16::from(cov);
                let inv = 255 - a;
                for c in 0..3 {
                    rgba[at + c] =
                        ((u16::from(rgba[at + c]) * inv + u16::from(color_rgb[c]) * a) / 255) as u8;
                }
                rgba[at + 3] = 255;
            }
        }

        if let Some(old) = old_font {
            let _ = SelectObject(hdc, old);
            let _ = DeleteObject(font.into());
        }
        let _ = SelectObject(hdc, old_bmp);
        let _ = DeleteObject(hbmp.into());
        let _ = DeleteDC(hdc);
    }
}

/// Draws single-line anti-aliased text onto an RGBA8 buffer inside `rect = (left, top, right, bottom)`.
#[cfg(windows)]
#[allow(clippy::too_many_arguments)]
pub fn draw_text_rgba(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    text: &str,
    font_px: i32,
    bold: bool,
    color_rgb: [u8; 3],
    rect: (i32, i32, i32, i32),
    center: bool,
) {
    draw_text_rgba_scrolled(
        rgba, width, height, text, font_px, bold, color_rgb, rect, center, None,
    );
}

#[cfg(not(windows))]
#[allow(clippy::too_many_arguments)]
pub fn draw_text_rgba_scrolled(
    _rgba: &mut [u8],
    _width: u32,
    _height: u32,
    _text: &str,
    _font_px: i32,
    _bold: bool,
    _color_rgb: [u8; 3],
    _rect: (i32, i32, i32, i32),
    _center: bool,
    _scroll_px: Option<i32>,
) {
}

#[cfg(not(windows))]
#[allow(clippy::too_many_arguments)]
pub fn draw_text_rgba(
    _rgba: &mut [u8],
    _width: u32,
    _height: u32,
    _text: &str,
    _font_px: i32,
    _bold: bool,
    _color_rgb: [u8; 3],
    _rect: (i32, i32, i32, i32),
    _center: bool,
) {
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draw_text_rgba_renders_without_panic() {
        let mut buf = vec![0u8; 240 * 240 * 4];
        draw_text_rgba(
            &mut buf,
            240,
            240,
            "測試歌名 Test",
            22,
            true,
            [255, 255, 255],
            (20, 150, 220, 185),
            true,
        );
        #[cfg(windows)]
        {
            assert!(buf.iter().any(|&b| b > 0));
            assert!(measure_text_width("這是一段很長的測試歌曲名稱", 22, true) > 100);
        }
    }
}
