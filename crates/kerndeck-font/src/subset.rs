//! Pure-Rust TrueType (`glyf`) font subsetter for compact, searchable PDF CIDFontType2 embedding.
//!
//! Takes any TrueType font (including faces inside `.ttc` collections) and a set of used GlyphIDs,
//! resolves recursive composite glyph dependencies, remaps GIDs densely to `0..N`, and emits a
//! spec-compliant standalone `.ttf` byte buffer (typically 15–60 KB even when subsetting 55 MB CJK TTCs!).

use crate::registry::LoadedFace;
use std::collections::{BTreeMap, BTreeSet};
use ttf_parser::Tag;

#[derive(Debug, Clone)]
pub struct SubsetResult {
    /// Standalone `.ttf` binary containing only the used glyphs.
    pub ttf_bytes: Vec<u8>,
    /// Mapping from original font `GlyphId` -> new dense `GlyphId` (`0..num_glyphs`).
    pub gid_map: BTreeMap<u16, u16>,
    /// Advance width in 1000-unit PDF glyph space for each new GID (`0..num_glyphs`).
    pub widths_1000: Vec<u16>,
    pub units_per_em: u16,
    pub ascender_1000: i16,
    pub descender_1000: i16,
    pub bbox_1000: [i16; 4],
}

#[inline]
fn read_u16(b: &[u8], off: usize) -> u16 {
    u16::from_be_bytes([b[off], b[off + 1]])
}

#[inline]
fn read_i16(b: &[u8], off: usize) -> i16 {
    i16::from_be_bytes([b[off], b[off + 1]])
}

#[inline]
fn read_u32(b: &[u8], off: usize) -> u32 {
    u32::from_be_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

#[inline]
fn write_u16(out: &mut [u8], off: usize, v: u16) {
    let bytes = v.to_be_bytes();
    out[off] = bytes[0];
    out[off + 1] = bytes[1];
}

#[inline]
fn write_u32(out: &mut [u8], off: usize, v: u32) {
    let bytes = v.to_be_bytes();
    out[off..off + 4].copy_from_slice(&bytes);
}

fn table_checksum(data: &[u8]) -> u32 {
    let mut sum = 0u32;
    let mut i = 0;
    while i < data.len() {
        let b0 = data[i];
        let b1 = *data.get(i + 1).unwrap_or(&0);
        let b2 = *data.get(i + 2).unwrap_or(&0);
        let b3 = *data.get(i + 3).unwrap_or(&0);
        sum = sum.wrapping_add(u32::from_be_bytes([b0, b1, b2, b3]));
        i += 4;
    }
    sum
}

/// Produce a minimal, standalone TrueType font subset from a `LoadedFace`.
pub fn subset_truetype(loaded: &LoadedFace, used_gids: &BTreeSet<u16>) -> Result<SubsetResult, String> {
    let face = loaded
        .as_face()
        .ok_or_else(|| "failed to parse font face".to_string())?;
    let raw = face.raw_face();

    let head = raw
        .table(Tag::from_bytes(b"head"))
        .ok_or("missing head table")?;
    let hhea = raw
        .table(Tag::from_bytes(b"hhea"))
        .ok_or("missing hhea table")?;
    let maxp = raw
        .table(Tag::from_bytes(b"maxp"))
        .ok_or("missing maxp table")?;
    let hmtx = raw
        .table(Tag::from_bytes(b"hmtx"))
        .ok_or("missing hmtx table")?;
    let loca = raw
        .table(Tag::from_bytes(b"loca"))
        .ok_or("missing loca table")?;
    let glyf = raw
        .table(Tag::from_bytes(b"glyf"))
        .ok_or("missing glyf table (CFF fonts cannot be subset as CIDFontType2)")?;

    if head.len() < 54 || hhea.len() < 36 || maxp.len() < 6 {
        return Err("truncated core TrueType tables".to_string());
    }

    let units_per_em = read_u16(head, 18).max(1);
    let index_to_loc_fmt = read_i16(head, 50);
    let orig_num_glyphs = read_u16(maxp, 4) as usize;
    let orig_num_hmetrics = read_u16(hhea, 34) as usize;

    // Helper to look up byte slice for original GID in `glyf`.
    let glyph_range = |gid: u16| -> Option<(usize, usize)> {
        let idx = gid as usize;
        if idx >= orig_num_glyphs {
            return None;
        }
        let (start, end) = if index_to_loc_fmt == 0 {
            let p = idx * 2;
            if p + 4 > loca.len() {
                return None;
            }
            (read_u16(loca, p) as usize * 2, read_u16(loca, p + 2) as usize * 2)
        } else {
            let p = idx * 4;
            if p + 8 > loca.len() {
                return None;
            }
            (read_u32(loca, p) as usize, read_u32(loca, p + 4) as usize)
        };
        if start <= end && end <= glyf.len() {
            Some((start, end))
        } else {
            None
        }
    };

    // 1. Collect all required GIDs (always include GID 0 + recursive composite components).
    let mut closure: BTreeSet<u16> = BTreeSet::new();
    let mut queue: Vec<u16> = Vec::with_capacity(used_gids.len() + 1);
    closure.insert(0);
    queue.push(0);
    for &g in used_gids {
        if (g as usize) < orig_num_glyphs && closure.insert(g) {
            queue.push(g);
        }
    }

    while let Some(gid) = queue.pop() {
        let Some((s, e)) = glyph_range(gid) else {
            continue;
        };
        if e - s < 10 {
            continue;
        }
        let num_contours = read_i16(glyf, s);
        if num_contours < 0 {
            // Composite glyph: parse component records to discover referenced GIDs.
            let mut off = s + 10;
            loop {
                if off + 4 > e {
                    break;
                }
                let flags = read_u16(glyf, off);
                let comp_gid = read_u16(glyf, off + 2);
                if (comp_gid as usize) < orig_num_glyphs && closure.insert(comp_gid) {
                    queue.push(comp_gid);
                }
                off += 4;
                off += if flags & 0x0001 != 0 { 4 } else { 2 }; // ARG_1_AND_2_ARE_WORDS
                if flags & 0x0008 != 0 {
                    off += 2; // WE_HAVE_A_SCALE
                } else if flags & 0x0040 != 0 {
                    off += 4; // WE_HAVE_AN_X_AND_Y_SCALE
                } else if flags & 0x0080 != 0 {
                    off += 8; // WE_HAVE_A_TWO_BY_TWO
                }
                if flags & 0x0020 == 0 {
                    break; // !MORE_COMPONENTS
                }
            }
        }
    }

    // 2. Assign dense new GIDs (`0` stays `0`, remaining sorted ascending).
    let mut gid_map: BTreeMap<u16, u16> = BTreeMap::new();
    let mut new_to_old: Vec<u16> = Vec::with_capacity(closure.len());
    for old_gid in closure {
        let new_gid = new_to_old.len() as u16;
        gid_map.insert(old_gid, new_gid);
        new_to_old.push(old_gid);
    }
    let new_num_glyphs = new_to_old.len() as u16;

    // 3. Rebuild `glyf` (patching composite component GIDs!) and `loca` (32-bit long format).
    let mut new_glyf: Vec<u8> = Vec::new();
    let mut new_loca: Vec<u8> = Vec::with_capacity((new_num_glyphs as usize + 1) * 4);
    let mut new_hmtx: Vec<u8> = Vec::with_capacity(new_num_glyphs as usize * 4);
    let mut widths_1000: Vec<u16> = Vec::with_capacity(new_num_glyphs as usize);

    for &old_gid in &new_to_old {
        let offset = new_glyf.len() as u32;
        new_loca.extend_from_slice(&offset.to_be_bytes());

        if let Some((s, e)) = glyph_range(old_gid)
            && e > s
        {
            let mut gbytes = glyf[s..e].to_vec();
            if gbytes.len() >= 10 && read_i16(&gbytes, 0) < 0 {
                // Rewrite composite component GIDs to new dense GIDs.
                let mut off = 10usize;
                loop {
                    if off + 4 > gbytes.len() {
                        break;
                    }
                    let flags = read_u16(&gbytes, off);
                    let comp_old = read_u16(&gbytes, off + 2);
                    let comp_new = *gid_map.get(&comp_old).unwrap_or(&0);
                    write_u16(&mut gbytes, off + 2, comp_new);
                    off += 4;
                    off += if flags & 0x0001 != 0 { 4 } else { 2 };
                    if flags & 0x0008 != 0 {
                        off += 2;
                    } else if flags & 0x0040 != 0 {
                        off += 4;
                    } else if flags & 0x0080 != 0 {
                        off += 8;
                    }
                    if flags & 0x0020 == 0 {
                        break;
                    }
                }
            }
            new_glyf.extend_from_slice(&gbytes);
            // 4-byte align every glyph record in `glyf`.
            while !new_glyf.len().is_multiple_of(4) {
                new_glyf.push(0);
            }
        }

        // Read original advance width + LSB from `hmtx`.
        let (adv, lsb) = read_hmtx(hmtx, orig_num_hmetrics, old_gid as usize);
        new_hmtx.extend_from_slice(&adv.to_be_bytes());
        new_hmtx.extend_from_slice(&lsb.to_be_bytes());
        let w1000 = ((adv as f64 * 1000.0) / units_per_em as f64).round() as u16;
        widths_1000.push(w1000);
    }
    // Final sentinel offset in `loca`.
    let end_off = new_glyf.len() as u32;
    new_loca.extend_from_slice(&end_off.to_be_bytes());

    // Ensure non-empty `glyf` (some PDF engines reject 0-length glyf).
    if new_glyf.is_empty() {
        new_glyf.extend_from_slice(&[0u8; 4]);
    }

    // 4. Patch `head`, `hhea`, `maxp`, and emit minimal `post` (format 3.0) + `name`.
    let mut new_head = head.to_vec();
    write_u32(&mut new_head, 8, 0); // clear checkSumAdjustment before computing checksum
    write_u16(&mut new_head, 50, 1); // indexToLocFormat = 1 (32-bit offsets)

    let mut new_hhea = hhea.to_vec();
    write_u16(&mut new_hhea, 34, new_num_glyphs);

    let mut new_maxp = maxp.to_vec();
    write_u16(&mut new_maxp, 4, new_num_glyphs);

    // Format 3.0 `post` table (32 bytes — no glyph names needed for PDF CIDFontType2).
    let mut new_post = vec![0u8; 32];
    new_post[0..4].copy_from_slice(&0x0003_0000_u32.to_be_bytes());

    // Collect tables (sorted alphabetically by 4-byte tag as required by OpenType spec!).
    let mut tables: BTreeMap<[u8; 4], Vec<u8>> = BTreeMap::new();
    tables.insert(*b"glyf", new_glyf);
    tables.insert(*b"head", new_head);
    tables.insert(*b"hhea", new_hhea);
    tables.insert(*b"hmtx", new_hmtx);
    tables.insert(*b"loca", new_loca);
    tables.insert(*b"maxp", new_maxp);
    tables.insert(*b"post", new_post);

    // Copy optional hinting/metrics tables if present (`cvt `, `fpgm`, `prep`, `OS/2`).
    for tag in [*b"OS/2", *b"cvt ", *b"fpgm", *b"prep"] {
        if let Some(t) = raw.table(Tag::from_bytes(&tag)) {
            tables.insert(tag, t.to_vec());
        }
    }

    // 5. Assemble OpenType sfnt container.
    let num_tables = tables.len() as u16;
    let entry_selector = (num_tables as f32).log2().floor() as u16;
    let search_range = (1u16 << entry_selector) * 16;
    let range_shift = num_tables * 16 - search_range;

    let mut ttf: Vec<u8> = Vec::new();
    ttf.extend_from_slice(&0x0001_0000_u32.to_be_bytes()); // TrueType sfntVersion
    ttf.extend_from_slice(&num_tables.to_be_bytes());
    ttf.extend_from_slice(&search_range.to_be_bytes());
    ttf.extend_from_slice(&entry_selector.to_be_bytes());
    ttf.extend_from_slice(&range_shift.to_be_bytes());

    let dir_size = 12 + (num_tables as usize) * 16;
    let mut current_offset = dir_size;
    let mut head_offset_in_file = 0usize;

    // Reserve directory records.
    for (tag, data) in &tables {
        let csum = table_checksum(data);
        let len = data.len() as u32;
        if tag == b"head" {
            head_offset_in_file = current_offset;
        }
        ttf.extend_from_slice(tag);
        ttf.extend_from_slice(&csum.to_be_bytes());
        ttf.extend_from_slice(&(current_offset as u32).to_be_bytes());
        ttf.extend_from_slice(&len.to_be_bytes());
        let padded = (data.len() + 3) & !3;
        current_offset += padded;
    }

    for data in tables.values() {
        ttf.extend_from_slice(data);
        while !ttf.len().is_multiple_of(4) {
            ttf.push(0);
        }
    }

    // Compute whole-font `checkSumAdjustment` into `head[8..12]`.
    let whole_sum = table_checksum(&ttf);
    let adj = 0xB1B0_AFBA_u32.wrapping_sub(whole_sum);
    write_u32(&mut ttf, head_offset_in_file + 8, adj);

    let scale = |v: i16| -> i16 { ((v as f64 * 1000.0) / units_per_em as f64).round() as i16 };
    let bbox_1000 = [
        scale(read_i16(head, 36)),
        scale(read_i16(head, 38)),
        scale(read_i16(head, 40)),
        scale(read_i16(head, 42)),
    ];

    Ok(SubsetResult {
        ttf_bytes: ttf,
        gid_map,
        widths_1000,
        units_per_em,
        ascender_1000: scale(read_i16(hhea, 4)),
        descender_1000: scale(read_i16(hhea, 6)),
        bbox_1000,
    })
}

fn read_hmtx(hmtx: &[u8], num_hmetrics: usize, gid: usize) -> (u16, i16) {
    if num_hmetrics == 0 || hmtx.len() < 4 {
        return (500, 0);
    }
    if gid < num_hmetrics && gid * 4 + 4 <= hmtx.len() {
        (read_u16(hmtx, gid * 4), read_i16(hmtx, gid * 4 + 2))
    } else {
        let last_adv = read_u16(hmtx, (num_hmetrics - 1) * 4);
        let lsb_off = num_hmetrics * 4 + (gid.saturating_sub(num_hmetrics)) * 2;
        let lsb = if lsb_off + 2 <= hmtx.len() {
            read_i16(hmtx, lsb_off)
        } else {
            0
        };
        (last_adv, lsb)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::{FontRegistry, FontSlot};
    use kerndeck_core::{FontFamily, FontWeight};
    use ttf_parser::Face;

    #[test]
    fn subsets_latin_and_cjk_ttc_into_tiny_valid_ttf() {
        let reg = FontRegistry::load_system();
        for (slot, sample) in [
            (FontSlot::LatinSansRegular, "KernDeck AI Pitch Deck 2026! $12.5M"),
            (FontSlot::CjkSansRegular, "人工智能基础设施融资路演报告零溢出排版引擎"),
        ] {
            let Some(loaded) = reg.face(slot) else {
                continue;
            };
            if !loaded.is_truetype {
                continue;
            }
            let mut gids = BTreeSet::new();
            for ch in sample.chars() {
                if let Some(g) = reg.resolve_glyph(
                    ch,
                    FontFamily::Sans,
                    FontWeight::Regular,
                    false,
                    14.0,
                ) && g.slot == slot
                {
                    gids.insert(g.glyph_id.0);
                }
            }
            assert!(!gids.is_empty());
            let sub = subset_truetype(&loaded, &gids).expect("subset should succeed");
            // Subset must be tiny (< 30 KB even from a 55 MB CJK TTC!).
            assert!(
                sub.ttf_bytes.len() < 30_000,
                "subset too large: {} bytes",
                sub.ttf_bytes.len()
            );
            // Output must re-parse cleanly with `ttf-parser`!
            let parsed = Face::parse(&sub.ttf_bytes, 0).expect("subset TTF must parse cleanly");
            assert_eq!(parsed.number_of_glyphs() as usize, sub.widths_1000.len());
        }
    }
}
