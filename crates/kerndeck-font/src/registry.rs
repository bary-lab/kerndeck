//! Cross-platform TrueType system font loader with lazy on-demand TTC loading & glyph advance cache.
//!
//! Zero disk I/O at startup (`< 0.1 ms` cold init): each `FontSlot` is loaded on first use,
//! shared `.ttc` buffers are read at most once, and per-character glyph IDs & advances are cached.

use kerndeck_core::{FontFamily, FontWeight};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, RwLock};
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

    fn candidates(self) -> &'static [(&'static str, u32)] {
        #[cfg(target_os = "macos")]
        {
            match self {
                FontSlot::LatinSansRegular => &[
                    ("/System/Library/Fonts/HelveticaNeue.ttc", 0),
                    ("/System/Library/Fonts/Avenir Next.ttc", 7),
                    ("/System/Library/Fonts/Supplemental/Arial.ttf", 0),
                ],
                FontSlot::LatinSansMedium => &[
                    ("/System/Library/Fonts/HelveticaNeue.ttc", 10),
                    ("/System/Library/Fonts/Avenir Next.ttc", 5),
                    ("/System/Library/Fonts/HelveticaNeue.ttc", 0),
                    ("/System/Library/Fonts/Supplemental/Arial.ttf", 0),
                ],
                FontSlot::LatinSansBold => &[
                    ("/System/Library/Fonts/HelveticaNeue.ttc", 1),
                    ("/System/Library/Fonts/Avenir Next.ttc", 0),
                    ("/System/Library/Fonts/Supplemental/Arial Bold.ttf", 0),
                ],
                FontSlot::LatinSansItalic => &[
                    ("/System/Library/Fonts/HelveticaNeue.ttc", 2),
                    ("/System/Library/Fonts/Avenir Next.ttc", 4),
                    ("/System/Library/Fonts/Supplemental/Arial Italic.ttf", 0),
                ],
                FontSlot::LatinSansBoldItalic => &[
                    ("/System/Library/Fonts/HelveticaNeue.ttc", 3),
                    ("/System/Library/Fonts/Avenir Next.ttc", 1),
                    ("/System/Library/Fonts/Supplemental/Arial Bold Italic.ttf", 0),
                ],
                FontSlot::LatinSerifRegular => &[
                    ("/System/Library/Fonts/Supplemental/Georgia.ttf", 0),
                    ("/System/Library/Fonts/NewYork.ttf", 0),
                    ("/System/Library/Fonts/Supplemental/Times New Roman.ttf", 0),
                ],
                FontSlot::LatinSerifBold => &[
                    ("/System/Library/Fonts/Supplemental/Georgia Bold.ttf", 0),
                    ("/System/Library/Fonts/Supplemental/Times New Roman Bold.ttf", 0),
                ],
                FontSlot::LatinSerifItalic => &[
                    ("/System/Library/Fonts/Supplemental/Georgia Italic.ttf", 0),
                    ("/System/Library/Fonts/Supplemental/Times New Roman Italic.ttf", 0),
                ],
                FontSlot::LatinMonoRegular => &[
                    ("/System/Library/Fonts/Menlo.ttc", 0),
                    ("/System/Library/Fonts/SFNSMono.ttf", 0),
                    ("/System/Library/Fonts/Supplemental/Courier New.ttf", 0),
                ],
                FontSlot::LatinMonoBold => &[
                    ("/System/Library/Fonts/Menlo.ttc", 1),
                    ("/System/Library/Fonts/Supplemental/Courier New Bold.ttf", 0),
                ],
                FontSlot::CjkSansRegular => &[
                    ("/System/Library/Fonts/STHeiti Light.ttc", 1),
                    ("/System/Library/Fonts/STHeiti Medium.ttc", 1),
                    ("/System/Library/Fonts/Supplemental/Arial Unicode.ttf", 0),
                ],
                FontSlot::CjkSansBold => &[
                    ("/System/Library/Fonts/STHeiti Medium.ttc", 1),
                    ("/System/Library/Fonts/STHeiti Light.ttc", 1),
                    ("/System/Library/Fonts/Supplemental/Arial Unicode.ttf", 0),
                ],
                FontSlot::CjkSerifRegular => &[
                    ("/System/Library/Fonts/Supplemental/Songti.ttc", 6),
                    ("/System/Library/Fonts/STHeiti Light.ttc", 1),
                ],
                FontSlot::CjkSerifBold => &[
                    ("/System/Library/Fonts/Supplemental/Songti.ttc", 1),
                    ("/System/Library/Fonts/STHeiti Medium.ttc", 1),
                ],
            }
        }
        #[cfg(target_os = "windows")]
        {
            match self {
                FontSlot::LatinSansRegular => &[
                    ("C:\\Windows\\Fonts\\arial.ttf", 0),
                    ("C:\\Windows\\Fonts\\segoeui.ttf", 0),
                    ("C:\\Windows\\Fonts\\calibri.ttf", 0),
                ],
                FontSlot::LatinSansMedium => &[
                    ("C:\\Windows\\Fonts\\seguisb.ttf", 0),
                    ("C:\\Windows\\Fonts\\arial.ttf", 0),
                    ("C:\\Windows\\Fonts\\segoeui.ttf", 0),
                    ("C:\\Windows\\Fonts\\segoeuib.ttf", 0),
                ],
                FontSlot::LatinSansBold => &[
                    ("C:\\Windows\\Fonts\\arialbd.ttf", 0),
                    ("C:\\Windows\\Fonts\\segoeuib.ttf", 0),
                    ("C:\\Windows\\Fonts\\calibrib.ttf", 0),
                ],
                FontSlot::LatinSansItalic => &[
                    ("C:\\Windows\\Fonts\\ariali.ttf", 0),
                    ("C:\\Windows\\Fonts\\segoeuii.ttf", 0),
                    ("C:\\Windows\\Fonts\\calibrii.ttf", 0),
                ],
                FontSlot::LatinSansBoldItalic => &[
                    ("C:\\Windows\\Fonts\\arialbi.ttf", 0),
                    ("C:\\Windows\\Fonts\\segoeuiz.ttf", 0),
                    ("C:\\Windows\\Fonts\\calibriz.ttf", 0),
                ],
                FontSlot::LatinSerifRegular => &[
                    ("C:\\Windows\\Fonts\\georgia.ttf", 0),
                    ("C:\\Windows\\Fonts\\times.ttf", 0),
                    ("C:\\Windows\\Fonts\\cambria.ttc", 0),
                ],
                FontSlot::LatinSerifBold => &[
                    ("C:\\Windows\\Fonts\\georgiab.ttf", 0),
                    ("C:\\Windows\\Fonts\\timesbd.ttf", 0),
                    ("C:\\Windows\\Fonts\\cambriab.ttf", 0),
                ],
                FontSlot::LatinSerifItalic => &[
                    ("C:\\Windows\\Fonts\\georgiai.ttf", 0),
                    ("C:\\Windows\\Fonts\\timesi.ttf", 0),
                    ("C:\\Windows\\Fonts\\cambriai.ttf", 0),
                ],
                FontSlot::LatinMonoRegular => &[
                    ("C:\\Windows\\Fonts\\consola.ttf", 0),
                    ("C:\\Windows\\Fonts\\cour.ttf", 0),
                ],
                FontSlot::LatinMonoBold => &[
                    ("C:\\Windows\\Fonts\\consolab.ttf", 0),
                    ("C:\\Windows\\Fonts\\courbd.ttf", 0),
                ],
                FontSlot::CjkSansRegular => &[
                    ("C:\\Windows\\Fonts\\msyh.ttc", 0),
                    ("C:\\Windows\\Fonts\\msyh.ttf", 0),
                    ("C:\\Windows\\Fonts\\simhei.ttf", 0),
                    ("C:\\Windows\\Fonts\\YuGothR.ttc", 0),
                ],
                FontSlot::CjkSansBold => &[
                    ("C:\\Windows\\Fonts\\msyhbd.ttc", 0),
                    ("C:\\Windows\\Fonts\\msyhbd.ttf", 0),
                    ("C:\\Windows\\Fonts\\simhei.ttf", 0),
                    ("C:\\Windows\\Fonts\\YuGothB.ttc", 0),
                ],
                FontSlot::CjkSerifRegular => &[
                    ("C:\\Windows\\Fonts\\simsun.ttc", 0),
                    ("C:\\Windows\\Fonts\\msyh.ttc", 0),
                ],
                FontSlot::CjkSerifBold => &[
                    ("C:\\Windows\\Fonts\\simsun.ttc", 0),
                    ("C:\\Windows\\Fonts\\msyhbd.ttc", 0),
                ],
            }
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            // Prefer metric-compatible Liberation (Arial/Times/Courier twins) & Noto before wider DejaVu.
            match self {
                FontSlot::LatinSansRegular => &[
                    ("/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf", 0),
                    ("/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf", 0),
                    ("/usr/share/fonts/liberation-sans/LiberationSans-Regular.ttf", 0),
                    ("/usr/share/fonts/liberation/LiberationSans-Regular.ttf", 0),
                    ("/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf", 0),
                    ("/usr/share/fonts/noto/NotoSans-Regular.ttf", 0),
                    ("/usr/share/fonts/google-noto/NotoSans-Regular.ttf", 0),
                    ("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 0),
                    ("/usr/share/fonts/TTF/DejaVuSans.ttf", 0),
                ],
                FontSlot::LatinSansMedium => &[
                    ("/usr/share/fonts/truetype/noto/NotoSans-Medium.ttf", 0),
                    ("/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf", 0),
                    ("/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf", 0),
                    ("/usr/share/fonts/liberation-sans/LiberationSans-Regular.ttf", 0),
                    ("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 0),
                    ("/usr/share/fonts/TTF/DejaVuSans.ttf", 0),
                ],
                FontSlot::LatinSansBold => &[
                    ("/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf", 0),
                    ("/usr/share/fonts/truetype/liberation2/LiberationSans-Bold.ttf", 0),
                    ("/usr/share/fonts/liberation-sans/LiberationSans-Bold.ttf", 0),
                    ("/usr/share/fonts/liberation/LiberationSans-Bold.ttf", 0),
                    ("/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf", 0),
                    ("/usr/share/fonts/noto/NotoSans-Bold.ttf", 0),
                    ("/usr/share/fonts/google-noto/NotoSans-Bold.ttf", 0),
                    ("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 0),
                    ("/usr/share/fonts/TTF/DejaVuSans-Bold.ttf", 0),
                ],
                FontSlot::LatinSansItalic => &[
                    ("/usr/share/fonts/truetype/liberation/LiberationSans-Italic.ttf", 0),
                    ("/usr/share/fonts/truetype/liberation2/LiberationSans-Italic.ttf", 0),
                    ("/usr/share/fonts/liberation-sans/LiberationSans-Italic.ttf", 0),
                    ("/usr/share/fonts/truetype/noto/NotoSans-Italic.ttf", 0),
                    ("/usr/share/fonts/truetype/dejavu/DejaVuSans-Oblique.ttf", 0),
                    ("/usr/share/fonts/TTF/DejaVuSans-Oblique.ttf", 0),
                    ("/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf", 0),
                    ("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 0),
                ],
                FontSlot::LatinSansBoldItalic => &[
                    ("/usr/share/fonts/truetype/liberation/LiberationSans-BoldItalic.ttf", 0),
                    ("/usr/share/fonts/truetype/liberation2/LiberationSans-BoldItalic.ttf", 0),
                    ("/usr/share/fonts/liberation-sans/LiberationSans-BoldItalic.ttf", 0),
                    ("/usr/share/fonts/truetype/noto/NotoSans-BoldItalic.ttf", 0),
                    ("/usr/share/fonts/truetype/dejavu/DejaVuSans-BoldOblique.ttf", 0),
                    ("/usr/share/fonts/TTF/DejaVuSans-BoldOblique.ttf", 0),
                    ("/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf", 0),
                    ("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 0),
                ],
                FontSlot::LatinSerifRegular => &[
                    ("/usr/share/fonts/truetype/liberation/LiberationSerif-Regular.ttf", 0),
                    ("/usr/share/fonts/truetype/liberation2/LiberationSerif-Regular.ttf", 0),
                    ("/usr/share/fonts/liberation-serif/LiberationSerif-Regular.ttf", 0),
                    ("/usr/share/fonts/truetype/noto/NotoSerif-Regular.ttf", 0),
                    ("/usr/share/fonts/noto/NotoSerif-Regular.ttf", 0),
                    ("/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf", 0),
                    ("/usr/share/fonts/TTF/DejaVuSerif.ttf", 0),
                ],
                FontSlot::LatinSerifBold => &[
                    ("/usr/share/fonts/truetype/liberation/LiberationSerif-Bold.ttf", 0),
                    ("/usr/share/fonts/truetype/liberation2/LiberationSerif-Bold.ttf", 0),
                    ("/usr/share/fonts/liberation-serif/LiberationSerif-Bold.ttf", 0),
                    ("/usr/share/fonts/truetype/noto/NotoSerif-Bold.ttf", 0),
                    ("/usr/share/fonts/noto/NotoSerif-Bold.ttf", 0),
                    ("/usr/share/fonts/truetype/dejavu/DejaVuSerif-Bold.ttf", 0),
                    ("/usr/share/fonts/TTF/DejaVuSerif-Bold.ttf", 0),
                ],
                FontSlot::LatinSerifItalic => &[
                    ("/usr/share/fonts/truetype/liberation/LiberationSerif-Italic.ttf", 0),
                    ("/usr/share/fonts/truetype/liberation2/LiberationSerif-Italic.ttf", 0),
                    ("/usr/share/fonts/liberation-serif/LiberationSerif-Italic.ttf", 0),
                    ("/usr/share/fonts/truetype/noto/NotoSerif-Italic.ttf", 0),
                    ("/usr/share/fonts/truetype/dejavu/DejaVuSerif-Italic.ttf", 0),
                    ("/usr/share/fonts/TTF/DejaVuSerif-Italic.ttf", 0),
                    ("/usr/share/fonts/truetype/liberation/LiberationSerif-Regular.ttf", 0),
                    ("/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf", 0),
                ],
                FontSlot::LatinMonoRegular => &[
                    ("/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf", 0),
                    ("/usr/share/fonts/truetype/liberation2/LiberationMono-Regular.ttf", 0),
                    ("/usr/share/fonts/liberation-mono/LiberationMono-Regular.ttf", 0),
                    ("/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf", 0),
                    ("/usr/share/fonts/TTF/DejaVuSansMono.ttf", 0),
                ],
                FontSlot::LatinMonoBold => &[
                    ("/usr/share/fonts/truetype/liberation/LiberationMono-Bold.ttf", 0),
                    ("/usr/share/fonts/truetype/liberation2/LiberationMono-Bold.ttf", 0),
                    ("/usr/share/fonts/liberation-mono/LiberationMono-Bold.ttf", 0),
                    ("/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf", 0),
                    ("/usr/share/fonts/TTF/DejaVuSansMono-Bold.ttf", 0),
                    ("/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf", 0),
                    ("/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf", 0),
                ],
                FontSlot::CjkSansRegular => &[
                    ("/usr/share/fonts/truetype/wqy/wqy-microhei.ttc", 0),
                    ("/usr/share/fonts/wenquanyi/wqy-zenhei/wqy-zenhei.ttc", 0),
                    ("/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc", 0),
                    ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 2),
                    ("/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", 2),
                    ("/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc", 2),
                ],
                FontSlot::CjkSansBold => &[
                    ("/usr/share/fonts/truetype/wqy/wqy-microhei.ttc", 0),
                    ("/usr/share/fonts/wenquanyi/wqy-zenhei/wqy-zenhei.ttc", 0),
                    ("/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc", 0),
                    ("/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc", 2),
                    ("/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc", 2),
                    ("/usr/share/fonts/google-noto-cjk/NotoSansCJK-Bold.ttc", 2),
                ],
                FontSlot::CjkSerifRegular => &[
                    ("/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc", 0),
                    ("/usr/share/fonts/truetype/wqy/wqy-microhei.ttc", 0),
                    ("/usr/share/fonts/opentype/noto/NotoSerifCJK-Regular.ttc", 2),
                    ("/usr/share/fonts/noto-cjk/NotoSerifCJK-Regular.ttc", 2),
                    ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 2),
                ],
                FontSlot::CjkSerifBold => &[
                    ("/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc", 0),
                    ("/usr/share/fonts/truetype/wqy/wqy-microhei.ttc", 0),
                    ("/usr/share/fonts/opentype/noto/NotoSerifCJK-Bold.ttc", 2),
                    ("/usr/share/fonts/noto-cjk/NotoSerifCJK-Bold.ttc", 2),
                    ("/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc", 2),
                ],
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

/// Cached raw glyph metrics (`gid`, `hor_advance`, `units_per_em`) so repeated layout never re-parses SFNT tables.
type SlotGlyphCache = HashMap<(FontSlot, char), Option<(u16, u16, u16)>>;
type KernCache = HashMap<(FontSlot, u16, u16), i16>;

struct RegistryState {
    allow_system_lazy: bool,
    /// `Some(face)` = loaded, `None` = attempted and unavailable.
    slots: HashMap<FontSlot, Option<Arc<LoadedFace>>>,
    file_cache: HashMap<String, Arc<Vec<u8>>>,
    glyph_cache: SlotGlyphCache,
    kern_cache: KernCache,
}

pub struct FontRegistry {
    state: RwLock<RegistryState>,
}

impl Default for FontRegistry {
    fn default() -> Self {
        Self::load_system()
    }
}

impl FontRegistry {
    pub fn empty() -> Self {
        Self {
            state: RwLock::new(RegistryState {
                allow_system_lazy: false,
                slots: HashMap::new(),
                file_cache: HashMap::new(),
                glyph_cache: HashMap::new(),
                kern_cache: HashMap::new(),
            }),
        }
    }

    /// Instant zero-I/O initialization: discovers and loads system TrueType fonts lazily on first use!
    pub fn load_system() -> Self {
        Self {
            state: RwLock::new(RegistryState {
                allow_system_lazy: true,
                slots: HashMap::new(),
                file_cache: HashMap::new(),
                glyph_cache: HashMap::new(),
                kern_cache: HashMap::new(),
            }),
        }
    }

    fn ensure_slot(&self, slot: FontSlot) -> Option<Arc<LoadedFace>> {
        {
            let r = self.state.read().unwrap();
            if let Some(entry) = r.slots.get(&slot) {
                return entry.clone();
            }
            if !r.allow_system_lazy {
                return None;
            }
        }
        let mut w = self.state.write().unwrap();
        if let Some(entry) = w.slots.get(&slot) {
            return entry.clone();
        }
        let mut loaded: Option<Arc<LoadedFace>> = None;
        for &(path, face_index) in slot.candidates() {
            if let Some(face) = load_face_inner(&mut w.file_cache, path, face_index) {
                loaded = Some(Arc::new(face));
                break;
            }
        }
        w.slots.insert(slot, loaded.clone());
        loaded
    }

    pub fn load_from_path(&self, slot: FontSlot, path: &str, face_index: u32) -> bool {
        let mut w = self.state.write().unwrap();
        if let Some(face) = load_face_inner(&mut w.file_cache, path, face_index) {
            w.slots.insert(slot, Some(Arc::new(face)));
            true
        } else {
            false
        }
    }

    pub fn face(&self, slot: FontSlot) -> Option<Arc<LoadedFace>> {
        self.ensure_slot(slot)
    }

    pub fn has_truetype(&self, slot: FontSlot) -> bool {
        self.ensure_slot(slot).is_some_and(|f| f.is_truetype)
    }

    pub fn has_cjk_truetype(&self) -> bool {
        self.has_truetype(FontSlot::CjkSansRegular) || self.has_truetype(FontSlot::CjkSerifRegular)
    }

    pub fn loaded_count(&self) -> usize {
        self.state
            .read()
            .unwrap()
            .slots
            .values()
            .filter(|v| v.is_some())
            .count()
    }

    pub fn ascender_ratio(&self, family: FontFamily, weight: FontWeight, italic: bool) -> f32 {
        let slot = FontSlot::for_style(family, weight, italic, false);
        self.ensure_slot(slot)
            .or_else(|| self.ensure_slot(FontSlot::LatinSansRegular))
            .map_or(0.80, |f| f.ascender_ratio())
    }

    fn lookup_in_slot(&self, slot: FontSlot, ch: char) -> Option<(u16, u16, u16)> {
        {
            let r = self.state.read().unwrap();
            if let Some(&cached) = r.glyph_cache.get(&(slot, ch)) {
                return cached;
            }
        }
        let loaded = self.ensure_slot(slot)?;
        let res = loaded.as_face().and_then(|face| {
            let gid = face.glyph_index(ch)?;
            if gid.0 == 0 {
                return None;
            }
            let adv = face
                .glyph_hor_advance(gid)
                .unwrap_or(loaded.units_per_em / 2);
            Some((gid.0, adv, loaded.units_per_em))
        });
        self.state.write().unwrap().glyph_cache.insert((slot, ch), res);
        res
    }

    /// Resolve a character to a concrete loaded `(FontSlot, GlyphId)` with script & symbol fallback.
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
            if let Some((gid, adv, upem)) = self.lookup_in_slot(slot, ch) {
                return Some(GlyphLookup {
                    slot,
                    glyph_id: GlyphId(gid),
                    advance_pt: (adv as f32 / upem as f32) * size_pt,
                    units_per_em: upem,
                });
            }
        }
        None
    }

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

    pub fn kerning_pt(&self, slot: FontSlot, left: GlyphId, right: GlyphId, size_pt: f32) -> f32 {
        let loaded = match self.ensure_slot(slot) {
            Some(l) => l,
            None => return 0.0,
        };
        let key = (slot, left.0, right.0);
        if let Some(&raw_k) = self.state.read().unwrap().kern_cache.get(&key) {
            return (raw_k as f32 / loaded.units_per_em as f32) * size_pt;
        }
        let mut raw_k = 0i16;
        if let Some(face) = loaded.as_face()
            && let Some(kern) = face.tables().kern
        {
            for sub in kern.subtables {
                if sub.horizontal
                    && !sub.variable
                    && let Some(k) = sub.glyphs_kerning(left, right)
                {
                    raw_k = k;
                    break;
                }
            }
        }
        self.state.write().unwrap().kern_cache.insert(key, raw_k);
        (raw_k as f32 / loaded.units_per_em as f32) * size_pt
    }

    pub fn outline_glyph(
        &self,
        slot: FontSlot,
        glyph_id: GlyphId,
        builder: &mut dyn OutlineBuilder,
    ) -> Option<ttf_parser::Rect> {
        let loaded = self.ensure_slot(slot)?;
        let face = loaded.as_face()?;
        face.outline_glyph(glyph_id, builder)
    }
}

fn load_face_inner(
    file_cache: &mut HashMap<String, Arc<Vec<u8>>>,
    path: &str,
    face_index: u32,
) -> Option<LoadedFace> {
    if !Path::new(path).exists() {
        return None;
    }
    let data = if let Some(cached) = file_cache.get(path) {
        Arc::clone(cached)
    } else {
        let bytes = std::fs::read(path).ok()?;
        let arc = Arc::new(bytes);
        file_cache.insert(path.to_string(), Arc::clone(&arc));
        arc
    };
    let (units_per_em, ascender, descender, line_gap, is_truetype) = {
        let face = Face::parse(&data, face_index).ok()?;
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
    Some(LoadedFace {
        data,
        face_index,
        units_per_em,
        ascender,
        descender,
        line_gap,
        is_truetype,
        source_path: path.to_string(),
    })
}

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
    fn loads_system_fonts_lazily_and_measures_latin_and_cjk() {
        let reg = FontRegistry::load_system();
        // Zero eager disk I/O before first glyph query!
        assert_eq!(reg.loaded_count(), 0);

        let w_i = reg.char_advance('i', FontFamily::Sans, FontWeight::Regular, false, 16.0);
        let w_w = reg.char_advance('W', FontFamily::Sans, FontWeight::Regular, false, 16.0);
        let w_zh = reg.char_advance('算', FontFamily::Sans, FontWeight::Regular, false, 16.0);

        if reg.face(FontSlot::LatinSansRegular).is_some() {
            assert!(reg.loaded_count() >= 1);
        }
        assert!(w_w > w_i * 2.2, "w_w={w_w}, w_i={w_i}");
        assert!(w_zh > 13.0 && w_zh < 19.0, "w_zh={w_zh}");
    }

    #[test]
    fn headless_empty_registry_provides_proportional_synthetic_metrics() {
        let reg = FontRegistry::empty();
        assert_eq!(reg.loaded_count(), 0);
        let w_i = reg.char_advance('i', FontFamily::Sans, FontWeight::Regular, false, 16.0);
        let w_w = reg.char_advance('W', FontFamily::Sans, FontWeight::Regular, false, 16.0);
        let w_b = reg.char_advance('A', FontFamily::Sans, FontWeight::Bold, false, 16.0);
        let w_r = reg.char_advance('A', FontFamily::Sans, FontWeight::Regular, false, 16.0);
        let w_m1 = reg.char_advance('i', FontFamily::Mono, FontWeight::Regular, false, 16.0);
        let w_m2 = reg.char_advance('W', FontFamily::Mono, FontWeight::Regular, false, 16.0);
        let w_zh = reg.char_advance('算', FontFamily::Sans, FontWeight::Regular, false, 16.0);

        assert!(w_w > w_i * 2.5);
        assert!(w_b > w_r);
        assert!((w_m1 - w_m2).abs() < 0.01, "monospace fallback must stay fixed-width");
        assert!((w_zh - 16.0).abs() < 0.01, "CJK fallback must be full-em");
    }
}
