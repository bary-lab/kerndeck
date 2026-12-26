//! Shared IEEE 802.3 CRC32 and `miniz_oxide` Deflate/Zlib utilities powering PPTX, PDF, and PNG.

/// Standard IEEE 802.3 CRC32 (used by ZIP archives and PNG chunks).
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Raw DEFLATE compression (for ZIP entries in `.pptx`).
pub fn deflate_raw(data: &[u8], level: u8) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec(data, level)
}

/// Raw DEFLATE decompression (for ZIP verification in tests).
pub fn inflate_raw(data: &[u8]) -> Result<Vec<u8>, String> {
    miniz_oxide::inflate::decompress_to_vec(data).map_err(|e| format!("inflate error: {e:?}"))
}

/// Zlib-wrapped DEFLATE compression (for PDF `/FlateDecode` streams and PNG `IDAT`).
pub fn zlib_compress(data: &[u8], level: u8) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(data, level)
}

/// Zlib-wrapped DEFLATE decompression (for PDF/PNG verification in tests).
pub fn zlib_decompress(data: &[u8]) -> Result<Vec<u8>, String> {
    miniz_oxide::inflate::decompress_to_vec_zlib(data)
        .map_err(|e| format!("zlib inflate error: {e:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_standard_vector() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn deflate_and_zlib_roundtrip() {
        let payload = b"KernDeck pure-Rust OOXML + PDF + PNG engine! ".repeat(64);
        let d = deflate_raw(&payload, 6);
        assert!(d.len() < payload.len() / 4);
        assert_eq!(inflate_raw(&d).unwrap(), payload);

        let z = zlib_compress(&payload, 6);
        assert_eq!(zlib_decompress(&z).unwrap(), payload);
    }
}
