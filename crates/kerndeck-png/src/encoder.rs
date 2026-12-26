//! Minimal zero-dependency PNG encoder (RGBA8 with adaptive Sub scanline filtering + Zlib IDAT).

use kerndeck_core::compress::{crc32, zlib_compress};

fn write_chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let crc_start = out.len();
    out.extend_from_slice(tag);
    out.extend_from_slice(data);
    let c = crc32(&out[crc_start..]);
    out.extend_from_slice(&c.to_be_bytes());
}

/// Encode an `RGBA8` pixel buffer `(width * height * 4)` into a compliant PNG byte stream.
/// Automatically emits compact RGB8 (color type 2) when all pixels are opaque (25% smaller scanlines & faster zlib).
pub fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let w = width as usize;
    let h = height as usize;
    let rgba_row = w * 4;
    debug_assert_eq!(rgba.len(), rgba_row * h);

    let all_opaque = rgba.as_chunks::<4>().0.iter().all(|px| px[3] == 255);

    let (color_type, filtered) = if all_opaque {
        let rgb_row = w * 3;
        let mut buf = Vec::with_capacity((rgb_row + 1) * h);
        for y in 0..h {
            let row = &rgba[y * rgba_row..(y + 1) * rgba_row];
            buf.push(1); // PNG Sub filter (type 1)
            let mut prev = [0u8; 3];
            for px in row.as_chunks::<4>().0 {
                buf.push(px[0].wrapping_sub(prev[0]));
                buf.push(px[1].wrapping_sub(prev[1]));
                buf.push(px[2].wrapping_sub(prev[2]));
                prev = [px[0], px[1], px[2]];
            }
        }
        (2u8, buf) // Truecolour RGB8
    } else {
        let mut buf = Vec::with_capacity((rgba_row + 1) * h);
        for y in 0..h {
            let row = &rgba[y * rgba_row..(y + 1) * rgba_row];
            buf.push(1); // PNG Sub filter
            for x in 0..rgba_row {
                let left = if x >= 4 { row[x - 4] } else { 0 };
                buf.push(row[x].wrapping_sub(left));
            }
        }
        (6u8, buf) // Truecolour RGBA8
    };

    // Level 4 balances ultra-fast deflate with near-optimal PNG size on slide/chart imagery.
    let idat = zlib_compress(&filtered, 4);

    let mut out = Vec::with_capacity(idat.len() + 64);
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");

    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8; // bit depth
    ihdr[9] = color_type;
    ihdr[10] = 0; // compression method
    ihdr[11] = 0; // filter method
    ihdr[12] = 0; // interlace: none
    write_chunk(&mut out, b"IHDR", &ihdr);
    write_chunk(&mut out, b"IDAT", &idat);
    write_chunk(&mut out, b"IEND", &[]);
    out
}
