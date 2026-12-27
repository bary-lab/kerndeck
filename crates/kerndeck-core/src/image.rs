//! Zero-dependency PNG decoder (IHDR/PLTE/tRNS/IDAT + all 5 scanline filters) and JPEG header inspector.

use crate::compress::zlib_decompress;
use crate::geom::Rect;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageFormat {
    Png,
    Jpeg,
}

impl ImageFormat {
    pub fn ext(self) -> &'static str {
        match self {
            ImageFormat::Png => "png",
            ImageFormat::Jpeg => "jpg",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFit {
    Contain,
    Cover,
}

impl ImageFit {
    pub fn parse(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "cover" | "fill" | "crop" => ImageFit::Cover,
            _ => ImageFit::Contain,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ImageFit::Contain => "contain",
            ImageFit::Cover => "cover",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageInfo {
    pub format: ImageFormat,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone)]
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Inspect PNG or JPEG header bytes to extract format and pixel dimensions without full decode.
pub fn inspect_image_bytes(bytes: &[u8]) -> Result<ImageInfo, String> {
    if bytes.len() >= 24 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" && &bytes[12..16] == b"IHDR" {
        let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        if width == 0 || height == 0 {
            return Err("PNG has zero dimensions".to_string());
        }
        return Ok(ImageInfo {
            format: ImageFormat::Png,
            width,
            height,
        });
    }

    if bytes.len() >= 4 && bytes[0] == 0xFF && bytes[1] == 0xD8 {
        let mut i = 2usize;
        while i + 4 <= bytes.len() {
            while i < bytes.len() && bytes[i] != 0xFF {
                i += 1;
            }
            while i < bytes.len() && bytes[i] == 0xFF {
                i += 1;
            }
            if i >= bytes.len() {
                break;
            }
            let marker = bytes[i];
            i += 1;
            if marker == 0xD9 || marker == 0xDA {
                break;
            }
            if (0xD0..=0xD8).contains(&marker) || marker == 0x01 {
                continue;
            }
            if i + 2 > bytes.len() {
                break;
            }
            let seg_len = u16::from_be_bytes([bytes[i], bytes[i + 1]]) as usize;
            if seg_len < 2 || i + seg_len > bytes.len() {
                break;
            }
            // SOF0 / SOF1 / SOF2 / SOF3 baseline & progressive frames
            if matches!(marker, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF) && seg_len >= 7
            {
                let height = u16::from_be_bytes([bytes[i + 3], bytes[i + 4]]) as u32;
                let width = u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]) as u32;
                if width > 0 && height > 0 {
                    return Ok(ImageInfo {
                        format: ImageFormat::Jpeg,
                        width,
                        height,
                    });
                }
            }
            i += seg_len;
        }
        return Err("JPEG missing valid SOF dimension marker".to_string());
    }

    Err("Unsupported image format (expected PNG or JPEG)".to_string())
}

/// Pure-Rust PNG decoder supporting 8-bit Grayscale, RGB, Indexed (PLTE+tRNS), Gray+Alpha, and RGBA.
pub fn decode_png_rgba(bytes: &[u8]) -> Result<DecodedImage, String> {
    if bytes.len() < 33 || &bytes[0..8] != b"\x89PNG\r\n\x1a\n" {
        return Err("Invalid PNG signature".to_string());
    }

    let mut width = 0u32;
    let mut height = 0u32;
    let mut bit_depth = 0u8;
    let mut color_type = 0u8;
    let mut interlace = 0u8;
    let mut palette: Vec<[u8; 3]> = Vec::new();
    let mut trns: Vec<u8> = Vec::new();
    let mut idat = Vec::new();

    let mut pos = 8usize;
    while pos + 12 <= bytes.len() {
        let len = u32::from_be_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]])
            as usize;
        let tag = &bytes[pos + 4..pos + 8];
        let data_start = pos + 8;
        let Some(data_end) = data_start.checked_add(len) else {
            return Err("PNG chunk length overflow".to_string());
        };
        let Some(next_pos) = data_end.checked_add(4) else {
            return Err("PNG chunk offset overflow".to_string());
        };
        if next_pos > bytes.len() {
            return Err("Truncated PNG chunk".to_string());
        }
        let chunk = &bytes[data_start..data_end];
        match tag {
            b"IHDR" => {
                if chunk.len() != 13 {
                    return Err("Invalid IHDR chunk length".to_string());
                }
                width = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                height = u32::from_be_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
                bit_depth = chunk[8];
                color_type = chunk[9];
                interlace = chunk[12];
            }
            b"PLTE" => {
                for rgb in chunk.as_chunks::<3>().0 {
                    palette.push(*rgb);
                }
            }
            b"tRNS" => {
                trns.extend_from_slice(chunk);
            }
            b"IDAT" => {
                idat.extend_from_slice(chunk);
            }
            b"IEND" => break,
            _ => {}
        }
        pos = data_end + 4;
    }

    if width == 0 || height == 0 {
        return Err("PNG missing IHDR".to_string());
    }
    if interlace != 0 {
        return Err("Interlaced Adam7 PNG not supported".to_string());
    }
    if bit_depth != 8 {
        return Err(format!("Unsupported PNG bit depth {bit_depth} (expected 8)"));
    }

    let bpp: usize = match color_type {
        0 => 1, // Grayscale
        2 => 3, // RGB
        3 => 1, // Indexed
        4 => 2, // Gray + Alpha
        6 => 4, // RGBA
        other => return Err(format!("Unsupported PNG color type {other}")),
    };

    let raw = zlib_decompress(&idat)?;
    let w = width as usize;
    let h = height as usize;
    let stride = w * bpp;
    let expected = h * (stride + 1);
    if raw.len() < expected {
        return Err(format!(
            "Decompressed PNG stream too short ({} < {})",
            raw.len(),
            expected
        ));
    }

    let mut prev_row = vec![0u8; stride];
    let mut cur_row = vec![0u8; stride];
    let mut rgba = Vec::with_capacity(w * h * 4);

    for y in 0..h {
        let row_off = y * (stride + 1);
        let filter = raw[row_off];
        let src = &raw[row_off + 1..row_off + 1 + stride];

        for x in 0..stride {
            let a = if x >= bpp { cur_row[x - bpp] } else { 0 };
            let b = prev_row[x];
            let c = if x >= bpp { prev_row[x - bpp] } else { 0 };
            let recon = match filter {
                0 => src[x],
                1 => src[x].wrapping_add(a),
                2 => src[x].wrapping_add(b),
                3 => src[x].wrapping_add(((a as u16 + b as u16) / 2) as u8),
                4 => src[x].wrapping_add(paeth_predictor(a, b, c)),
                other => return Err(format!("Unknown PNG scanline filter {other}")),
            };
            cur_row[x] = recon;
        }

        match color_type {
            0 => {
                for &g in &cur_row {
                    rgba.extend_from_slice(&[g, g, g, 255]);
                }
            }
            2 => {
                for rgb in cur_row.as_chunks::<3>().0 {
                    rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
                }
            }
            3 => {
                for &idx in &cur_row {
                    let rgb = palette.get(idx as usize).copied().unwrap_or([0, 0, 0]);
                    let alpha = trns.get(idx as usize).copied().unwrap_or(255);
                    rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], alpha]);
                }
            }
            4 => {
                for ga in cur_row.as_chunks::<2>().0 {
                    rgba.extend_from_slice(&[ga[0], ga[0], ga[0], ga[1]]);
                }
            }
            6 => {
                rgba.extend_from_slice(&cur_row);
            }
            _ => unreachable!(),
        }

        std::mem::swap(&mut prev_row, &mut cur_row);
    }

    Ok(DecodedImage {
        width,
        height,
        rgba,
    })
}

#[inline]
fn paeth_predictor(a: u8, b: u8, c: u8) -> u8 {
    let a = a as i32;
    let b = b as i32;
    let c = c as i32;
    let p = a + b - c;
    let pa = (p - a).abs();
    let pb = (p - b).abs();
    let pc = (p - c).abs();
    if pa <= pb && pa <= pc {
        a as u8
    } else if pb <= pc {
        b as u8
    } else {
        c as u8
    }
}

/// Compute destination rectangle and normalized source crop `(u0, v0, u1, v1)` for `Contain` or `Cover`.
pub fn compute_image_fit(frame: Rect, img_w: u32, img_h: u32, fit: ImageFit) -> (Rect, (f32, f32, f32, f32)) {
    let iw = (img_w.max(1)) as f32;
    let ih = (img_h.max(1)) as f32;
    let img_ar = iw / ih;
    let frame_ar = (frame.w / frame.h.max(1e-4)).max(1e-4);

    match fit {
        ImageFit::Contain => {
            let (dw, dh) = if img_ar >= frame_ar {
                (frame.w, frame.w / img_ar)
            } else {
                (frame.h * img_ar, frame.h)
            };
            let dx = frame.x + (frame.w - dw) * 0.5;
            let dy = frame.y + (frame.h - dh) * 0.5;
            (Rect::new(dx, dy, dw, dh), (0.0, 0.0, 1.0, 1.0))
        }
        ImageFit::Cover => {
            if img_ar >= frame_ar {
                // Image is wider than frame -> crop left & right evenly
                let keep_u = (frame_ar / img_ar).clamp(0.01, 1.0);
                let pad_u = (1.0 - keep_u) * 0.5;
                (frame, (pad_u, 0.0, 1.0 - pad_u, 1.0))
            } else {
                // Image is taller than frame -> crop top & bottom evenly
                let keep_v = (img_ar / frame_ar).clamp(0.01, 1.0);
                let pad_v = (1.0 - keep_v) * 0.5;
                (frame, (0.0, pad_v, 1.0, 1.0 - pad_v))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compress::{crc32, zlib_compress};

    fn make_minimal_png(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
        let mut raw = Vec::new();
        for _ in 0..h {
            raw.extend_from_slice(&[1, rgb[0], rgb[1], rgb[2]]);
            raw.resize(raw.len() + ((w as usize).saturating_sub(1)) * 3, 0);
        }
        let idat = zlib_compress(&raw, 4);
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut chunk = |tag: &[u8; 4], data: &[u8]| {
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            let cs = out.len();
            out.extend_from_slice(tag);
            out.extend_from_slice(data);
            out.extend_from_slice(&crc32(&out[cs..]).to_be_bytes());
        };
        let mut ihdr = [0u8; 13];
        ihdr[0..4].copy_from_slice(&w.to_be_bytes());
        ihdr[4..8].copy_from_slice(&h.to_be_bytes());
        ihdr[8] = 8;
        ihdr[9] = 2;
        chunk(b"IHDR", &ihdr);
        chunk(b"IDAT", &idat);
        chunk(b"IEND", &[]);
        out
    }

    #[test]
    fn roundtrips_png_and_inspects_jpeg_header() {
        let png = make_minimal_png(8, 6, [29, 78, 216]);
        let info = inspect_image_bytes(&png).expect("inspect png");
        assert_eq!(info.format, ImageFormat::Png);
        assert_eq!((info.width, info.height), (8, 6));

        let dec = decode_png_rgba(&png).expect("decode png");
        assert_eq!((dec.width, dec.height), (8, 6));
        assert_eq!(&dec.rgba[0..4], &[29, 78, 216, 255]);
        assert_eq!(&dec.rgba[dec.rgba.len() - 4..], &[29, 78, 216, 255]);

        // Minimal JPEG SOI + SOF0 marker (width=640, height=360)
        let jpeg = [
            0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x0B, 0x08, 0x01, 0x68, 0x02, 0x80, 0x01, 0x01, 0x11,
            0x00, 0xFF, 0xD9,
        ];
        let jinfo = inspect_image_bytes(&jpeg).expect("inspect jpeg");
        assert_eq!(jinfo.format, ImageFormat::Jpeg);
        assert_eq!((jinfo.width, jinfo.height), (640, 360));
    }
}
