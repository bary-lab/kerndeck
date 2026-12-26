//! Cross-platform TrueType system font loader, TTC face cache, and exact glyph metrics.

use kerndeck_core::{FontFamily, FontWeight};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use ttf_parser::{Face, GlyphId, OutlineBuilder};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FontSlot {
    LatinSansRegular,
    LatinSansMedium,
    LatinSansBold,
    LatinSansItalic,
    LatinSansBoldItalic,
    LatinSerifRegular,
    LatinSerifBold,
    LatinSerifItalic,
    LatinMonoRegular,
    LatinMonoBold,
    CjkSansRegular,
    CjkSansBold,
    CjkSerifRegular,
    CjkSerifBold,
}

impl FontSlot {
    pub const ALL: [FontSlot; 14] = [
        FontSlot::LatinSansRegular,
        FontSlot::LatinSansMedium,
        FontSlot::LatinSansBold,
        FontSlot::LatinSansItalic,
        FontSlot::LatinSansBoldItalic,
        FontSlot::LatinSerifRegular,
        FontSlot::LatinSerifBold,
        FontSlot::LatinSerifItalic,
        FontSlot::LatinMonoRegular,
        FontSlot::LatinMonoBold,
        FontSlot::CjkSansRegular,
        FontSlot::CjkSansBold,
        FontSlot::CjkSerifRegular,
        FontSlot::CjkSerifBold,
    ];

    pub fn ps_name(self) -> &'static str {
        match self {
            FontSlot::LatinSansRegular => "KernSans-Regular",
            FontSlot::LatinSansMedium => "KernSans-Medium",
            FontSlot::LatinSansBold => "KernSans-Bold",
            FontSlot::LatinSansItalic => "KernSans-Italic",
            FontSlot::LatinSansBoldItalic => "KernSans-BoldItalic",
            FontSlot::LatinSerifRegular => "KernSerif-Regular",
            FontSlot::LatinSerifBold => "KernSerif-Bold",
            FontSlot::LatinSerifItalic => "KernSerif-Italic",
            FontSlot::LatinMonoRegular => "KernMono-Regular",
            FontSlot::LatinMonoBold => "KernMono-Bold",
            FontSlot::CjkSansRegular => "KernCJKSans-Regular",
            FontSlot::CjkSansBold => "KernCJKSans-Bold",
            FontSlot::CjkSerifRegular => "KernCJKSerif-Regular",
            FontSlot::CjkSerifBold => "KernCJKSerif-Bold",
        }
    }

    pub fn is_cjk(self) -> bool {
        matches!(
            self,
            FontSlot::CjkSansRegular
                | FontSlot::CjkSansBold
                | FontSlot::CjkSerifRegular
                | FontSlot::CjkSerifBold
        )
    }

    pub fn for_style(family: FontFamily, weight: FontWeight, italic: bool, cjk: bool) -> Self {
        if cjk {
            return match (family, weight.is_bold()) {
                (FontFamily::Serif, true) => FontSlot::CjkSerifBold,
                (FontFamily::Serif, false) => FontSlot::CjkSerifRegular,
                (_, true) => FontSlot::CjkSansBold,
                (_, false) => FontSlot::CjkSansRegular,
            };
        }
        match family {
            FontFamily::Sans => match (weight, italic) {
                (w, true) if w.is_bold() => FontSlot::LatinSansBoldItalic,
                (_, true) => FontSlot::LatinSansItalic,
                (w, false) if w.is_bold() => FontSlot::LatinSansBold,
                (FontWeight::Medium, false) => FontSlot::LatinSansMedium,
                _ => FontSlot::LatinSansRegular,
            },
            FontFamily::Serif => match (weight.is_bold(), italic) {
                (true, _) => FontSlot::LatinSerifBold,
                (false, true) => FontSlot::LatinSerifItalic,
                (false, false) => FontSlot::LatinSerifRegular,
            },
            FontFamily::Mono => {
                if weight.is_bold() {
                    FontSlot::LatinMonoBold
                } else {
                    FontSlot::LatinMonoRegular
                }
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct LoadedFace {
    pub data: Arc<Vec<u8>>,
    pub face_index: u32,
    pub units_per_em: u16,
    pub ascender: i16,
    pub descender: i16,
    pub line_gap: i16,
    pub is_truetype: bool,
    pub source_path: String,
}

impl LoadedFace {
    pub fn as_face(&self) -> Option<Face<'_>> {
        Face::parse(&self.data, self.face_index).ok()
    }

    #[inline]
    pub fn ascender_ratio(&self) -> f32 {
        (self.ascender as f32 / self.units_per_em as f32).clamp(0.68, 0.96)
    }

    #[inline]
    pub fn descender_ratio(&self) -> f32 {
        (self.descender.abs() as f32 / self.units_per_em as f32).clamp(0.15, 0.35)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct GlyphLookup {
    pub slot: FontSlot,
    pub glyph_id: GlyphId,
    pub advance_pt: f32,
    pub units_per_em: u16,
}

pub struct FontRegistry {
    faces: HashMap<FontSlot, LoadedFace>,
    /// Shared file cache so a `.ttc` file is read into memory at most once.
    file_cache: HashMap<String, Arc<Vec<u8>>>,
}

impl Default for FontRegistry {
    fn default() -> Self {
        Self::load_system()
    }
}

impl FontRegistry {
    pub fn empty() -> Self {
        Self {
            faces: HashMap::new(),
            file_cache: HashMap::new(),
        }
    }

    /// Discover and load crisp TrueType system fonts on macOS, Linux, or Windows.
    pub fn load_system() -> Self {
        let mut reg = Self::empty();

        // Latin Sans: Helvetica Neue (macOS), Arial/Segoe UI (Windows), Noto/DejaVu/Liberation (Linux)
        reg.try_load_first(
            FontSlot::LatinSansRegular,
            &[
                ("/System/Library/Fonts/HelveticaNeue.ttc", 0),
                ("/System/Library/Fonts/Avenir Next.ttc", 7),
                ("/System/Library/Fonts/Supplemental/Arial.ttf", 0),
                ("/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf", 0),
                ("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 0),
                ("/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf", 0),
                ("C:\\Windows\\Fonts\\segoeui.ttf", 0),
                ("C:\\Windows\\Fonts\\arial.ttf", 0),
            ],
        );
        reg.try_load_first(
            FontSlot::LatinSansMedium,
            &[
                ("/System/Library/Fonts/HelveticaNeue.ttc", 10),
                ("/System/Library/Fonts/Avenir Next.ttc", 5),
                ("/System/Library/Fonts/HelveticaNeue.ttc", 0),
                ("/System/Library/Fonts/Supplemental/Arial.ttf", 0),
                ("/usr/share/fonts/truetype/noto/NotoSans-Medium.ttf", 0),
                ("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 0),
                ("C:\\Windows\\Fonts\\segoeuib.ttf", 0),
            ],
        );
        reg.try_load_first(
            FontSlot::LatinSansBold,
            &[
                ("/System/Library/Fonts/HelveticaNeue.ttc", 1),
                ("/System/Library/Fonts/Avenir Next.ttc", 0),
                ("/System/Library/Fonts/Supplemental/Arial Bold.ttf", 0),
                ("/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf", 0),
                ("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 0),
                ("/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf", 0),
                ("C:\\Windows\\Fonts\\segoeuib.ttf", 0),
                ("C:\\Windows\\Fonts\\arialbd.ttf", 0),
            ],
        );
        reg.try_load_first(
            FontSlot::LatinSansItalic,
            &[
                ("/System/Library/Fonts/HelveticaNeue.ttc", 2),
                ("/System/Library/Fonts/Avenir Next.ttc", 4),
                ("/System/Library/Fonts/Supplemental/Arial Italic.ttf", 0),
                ("/usr/share/fonts/truetype/dejavu/DejaVuSans-Oblique.ttf", 0),
                ("C:\\Windows\\Fonts\\segoeuii.ttf", 0),
            ],
        );
        reg.try_load_first(
            FontSlot::LatinSansBoldItalic,
            &[
                ("/System/Library/Fonts/HelveticaNeue.ttc", 3),
                ("/System/Library/Fonts/Avenir Next.ttc", 1),
                ("/System/Library/Fonts/Supplemental/Arial Bold Italic.ttf", 0),
                ("/usr/share/fonts/truetype/dejavu/DejaVuSans-BoldOblique.ttf", 0),
                ("C:\\Windows\\Fonts\\segoeuiz.ttf", 0),
            ],
        );

        // Latin Serif: Georgia (macOS/Windows), Noto/DejaVu Serif (Linux)
        reg.try_load_first(
            FontSlot::LatinSerifRegular,
            &[
                ("/System/Library/Fonts/Supplemental/Georgia.ttf", 0),
                ("/System/Library/Fonts/NewYork.ttf", 0),
                ("/System/Library/Fonts/Supplemental/Times New Roman.ttf", 0),
                ("/usr/share/fonts/truetype/noto/NotoSerif-Regular.ttf", 0),
                ("/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf", 0),
                ("C:\\Windows\\Fonts\\georgia.ttf", 0),
            ],
        );
        reg.try_load_first(
            FontSlot::LatinSerifBold,
            &[
                ("/System/Library/Fonts/Supplemental/Georgia Bold.ttf", 0),
                ("/System/Library/Fonts/Supplemental/Times New Roman Bold.ttf", 0),
                ("/usr/share/fonts/truetype/noto/NotoSerif-Bold.ttf", 0),
                ("/usr/share/fonts/truetype/dejavu/DejaVuSerif-Bold.ttf", 0),
                ("C:\\Windows\\Fonts\\georgiab.ttf", 0),
            ],
        );
        reg.try_load_first(
            FontSlot::LatinSerifItalic,
            &[
                ("/System/Library/Fonts/Supplemental/Georgia Italic.ttf", 0),
                ("/System/Library/Fonts/Supplemental/Times New Roman Italic.ttf", 0),
                ("/usr/share/fonts/truetype/dejavu/DejaVuSerif-Italic.ttf", 0),
                ("C:\\Windows\\Fonts\\georgiai.ttf", 0),
            ],
        );

        // Monospace: Menlo / SFNSMono (macOS), DejaVu Sans Mono (Linux), Consolas (Windows)
        reg.try_load_first(
            FontSlot::LatinMonoRegular,
            &[
                ("/System/Library/Fonts/Menlo.ttc", 0),
                ("/System/Library/Fonts/SFNSMono.ttf", 0),
                ("/System/Library/Fonts/Supplemental/Courier New.ttf", 0),
                ("/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf", 0),
                ("C:\\Windows\\Fonts\\consola.ttf", 0),
            ],
        );
        reg.try_load_first(
            FontSlot::LatinMonoBold,
            &[
                ("/System/Library/Fonts/Menlo.ttc", 1),
                ("/System/Library/Fonts/Supplemental/Courier New Bold.ttf", 0),
                ("/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf", 0),
                ("C:\\Windows\\Fonts\\consolab.ttf", 0),
            ],
        );

        // CJK Sans (TrueType `glyf` preferred so PDF subsetting embeds cleanly!)
        reg.try_load_first(
            FontSlot::CjkSansRegular,
            &[
                ("/System/Library/Fonts/STHeiti Light.ttc", 1),
                ("/System/Library/Fonts/STHeiti Medium.ttc", 1),
                ("/System/Library/Fonts/Supplemental/Arial Unicode.ttf", 0),
                ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 2),
                ("/usr/share/fonts/truetype/wqy/wqy-microhei.ttc", 0),
                ("C:\\Windows\\Fonts\\msyh.ttc", 0),
            ],
        );
        reg.try_load_first(
            FontSlot::CjkSansBold,
            &[
                ("/System/Library/Fonts/STHeiti Medium.ttc", 1),
                ("/System/Library/Fonts/STHeiti Light.ttc", 1),
                ("/System/Library/Fonts/Supplemental/Arial Unicode.ttf", 0),
                ("/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc", 2),
                ("C:\\Windows\\Fonts\\msyhbd.ttc", 0),
            ],
        );

        // CJK Serif: Songti SC (TrueType `glyf`!)
        reg.try_load_first(
            FontSlot::CjkSerifRegular,
            &[
                ("/System/Library/Fonts/Supplemental/Songti.ttc", 6),
                ("/System/Library/Fonts/STHeiti Light.ttc", 1),
                ("C:\\Windows\\Fonts\\simsun.ttc", 0),
            ],
        );
        reg.try_load_first(
            FontSlot::CjkSerifBold,
            &[
                ("/System/Library/Fonts/Supplemental/Songti.ttc", 1),
                ("/System/Library/Fonts/STHeiti Medium.ttc", 1),
                ("C:\\Windows\\Fonts\\simsun.ttc", 0),
            ],
        );

        reg
    }

    fn try_load_first(&mut self, slot: FontSlot, candidates: &[(&str, u32)]) {
        for &(path, face_index) in candidates {
            if self.load_from_path(slot, path, face_index) {
                return;
            }
        }
    }

    pub fn load_from_path(&mut self, slot: FontSlot, path: &str, face_index: u32) -> bool {
        if !Path::new(path).exists() {
            return false;
        }
        let data = if let Some(cached) = self.file_cache.get(path) {
            Arc::clone(cached)
        } else {
            match std::fs::read(path) {
                Ok(bytes) => {
                    let arc = Arc::new(bytes);
                    self.file_cache.insert(path.to_string(), Arc::clone(&arc));
                    arc
                }
                Err(_) => return false,
            }
        };
        let (units_per_em, ascender, descender, line_gap, is_truetype) = {
            let Ok(face) = Face::parse(&data, face_index) else {
                return false;
            };
            let is_tt = face
                .raw_face()
                .table(ttf_parser::Tag::from_bytes(b"glyf"))
                .is_some();
            (
                face.units_per_em(),
                face.ascender(),
                face.descender(),
                face.line_gap(),
                is_tt,
            )
        };
        let loaded = LoadedFace {
            data,
            face_index,
            units_per_em,
            ascender,
            descender,
            line_gap,
            is_truetype,
            source_path: path.to_string(),
        };
        self.faces.insert(slot, loaded);
        true
    }

    pub fn face(&self, slot: FontSlot) -> Option<&LoadedFace> {
        self.faces.get(&slot)
    }

    pub fn loaded_count(&self) -> usize {
        self.faces.len()
    }

    pub fn ascender_ratio(&self, family: FontFamily, weight: FontWeight, italic: bool) -> f32 {
        let slot = FontSlot::for_style(family, weight, italic, false);
        self.faces
            .get(&slot)
            .or_else(|| self.faces.get(&FontSlot::LatinSansRegular))
            .map_or(0.80, LoadedFace::ascender_ratio)
    }

    /// Resolve a character to a concrete loaded `(FontSlot, GlyphId)` with intelligent script & symbol fallback.
    pub fn resolve_glyph(
        &self,
        ch: char,
        family: FontFamily,
        weight: FontWeight,
        italic: bool,
        size_pt: f32,
    ) -> Option<GlyphLookup> {
        let cjk = crate::wrap::is_cjk_char(ch);
        let primary = FontSlot::for_style(family, weight, italic, cjk);

        let fallback_chain: [FontSlot; 7] = if cjk {
            [
                primary,
                FontSlot::CjkSansRegular,
                FontSlot::CjkSansBold,
                FontSlot::CjkSerifRegular,
                FontSlot::LatinSansRegular,
                FontSlot::LatinMonoRegular,
                FontSlot::LatinSerifRegular,
            ]
        } else {
            [
                primary,
                FontSlot::LatinSansRegular,
                FontSlot::LatinMonoRegular,
                FontSlot::CjkSansRegular,
                FontSlot::LatinSerifRegular,
                FontSlot::CjkSansBold,
                FontSlot::LatinSansBold,
            ]
        };

        for slot in fallback_chain {
            if let Some(loaded) = self.faces.get(&slot)
                && let Some(face) = loaded.as_face()
                && let Some(gid) = face.glyph_index(ch)
                && gid.0 != 0
            {
                let adv = face
                    .glyph_hor_advance(gid)
                    .unwrap_or(loaded.units_per_em / 2);
                let advance_pt = (adv as f32 / loaded.units_per_em as f32) * size_pt;
                return Some(GlyphLookup {
                    slot,
                    glyph_id: gid,
                    advance_pt,
                    units_per_em: loaded.units_per_em,
                });
            }
        }
        None
    }

    /// Measure a single character's horizontal advance in points (using real TrueType metrics, with calibrated fallback).
    pub fn char_advance(
        &self,
        ch: char,
        family: FontFamily,
        weight: FontWeight,
        italic: bool,
        size_pt: f32,
    ) -> f32 {
        if let Some(g) = self.resolve_glyph(ch, family, weight, italic, size_pt) {
            return g.advance_pt;
        }
        fallback_char_advance(ch, family, weight, size_pt)
    }

    /// Pairwise kerning adjustment in points between two glyphs in the same font slot.
    pub fn kerning_pt(&self, slot: FontSlot, left: GlyphId, right: GlyphId, size_pt: f32) -> f32 {
        let Some(loaded) = self.faces.get(&slot) else {
            return 0.0;
        };
        let Some(face) = loaded.as_face() else {
            return 0.0;
        };
        let Some(kern) = face.tables().kern else {
            return 0.0;
        };
        for sub in kern.subtables {
            if sub.horizontal && !sub.variable
                && let Some(k) = sub.glyphs_kerning(left, right)
            {
                return (k as f32 / loaded.units_per_em as f32) * size_pt;
            }
        }
        0.0
    }

    /// Extract vector outline commands for a resolved glyph via `ttf-parser::OutlineBuilder`.
    pub fn outline_glyph(
        &self,
        slot: FontSlot,
        glyph_id: GlyphId,
        builder: &mut dyn OutlineBuilder,
    ) -> Option<ttf_parser::Rect> {
        let loaded = self.faces.get(&slot)?;
        let face = loaded.as_face()?;
        face.outline_glyph(glyph_id, builder)
    }
}

/// Deterministic fallback proportional metrics when running in a fontless minimal container.
fn fallback_char_advance(ch: char, family: FontFamily, weight: FontWeight, size_pt: f32) -> f32 {
    if crate::wrap::is_cjk_char(ch) {
        return size_pt * 1.0;
    }
    if family == FontFamily::Mono {
        return size_pt * 0.60;
    }
    let base = match ch {
        ' ' => 0.28,
        'i' | 'l' | '!' | '|' | '.' | ',' | ':' | ';' | '\'' | '`' => 0.27,
        'I' | 'j' | 't' | 'f' | 'r' | '(' | ')' | '[' | ']' | '-' | '/' => 0.34,
        'm' | 'w' | 'M' | 'W' | '@' | '%' => 0.84,
        'A'..='Z' => 0.66,
        '0'..='9' => 0.56,
        '—' | '–' => 0.90,
        _ => 0.54,
    };
    let weight_mul = if weight.is_bold() { 1.06 } else { 1.0 };
    size_pt * base * weight_mul
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_system_fonts_and_measures_latin_and_cjk() {
        let reg = FontRegistry::load_system();
        assert!(reg.loaded_count() >= 1, "expected macOS/host TrueType fonts");

        let w_i = reg.char_advance('i', FontFamily::Sans, FontWeight::Regular, false, 16.0);
        let w_w = reg.char_advance('W', FontFamily::Sans, FontWeight::Regular, false, 16.0);
        let w_zh = reg.char_advance('算', FontFamily::Sans, FontWeight::Regular, false, 16.0);

        // Proportional Latin must measure 'W' significantly wider than 'i' (not char-count guessing!).
        assert!(w_w > w_i * 2.2, "w_w={w_w}, w_i={w_i}");
        // CJK full-width glyph should be close to 1.0em.
        assert!(w_zh > 13.0 && w_zh < 19.0, "w_zh={w_zh}");
    }
}
