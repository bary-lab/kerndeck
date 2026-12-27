//! Five consulting-firm and Silicon Valley keynote aesthetic themes with WCAG-verified palettes.

use kerndeck_core::{BrandTheme, Color, FontFamily, Shadow};
use kerndeck_dsl::Tone;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct Theme {
    pub name: &'static str,
    pub display_name: &'static str,
    pub description: &'static str,
    pub is_dark: bool,

    // Canvas & Cover
    pub bg: Color,
    pub bg_alt: Color,
    pub cover_bg_start: Color,
    pub cover_bg_end: Color,
    pub cover_ink: Color,
    pub cover_muted: Color,

    // Surfaces & Borders
    pub surface: Color,
    pub surface_soft: Color,
    pub surface_dark: Color,
    pub border: Color,
    pub divider: Color,

    // Typography Ink
    pub ink: Color,
    pub ink_secondary: Color,
    pub ink_muted: Color,

    // Semantic Accents
    pub accent: Color,
    pub accent_secondary: Color,
    pub accent_soft: Color,
    pub positive: Color,
    pub positive_soft: Color,
    pub warning: Color,
    pub warning_soft: Color,
    pub danger: Color,
    pub danger_soft: Color,

    // Typography & Geometry
    pub heading_family: FontFamily,
    pub body_family: FontFamily,
    pub card_radius: f32,
    pub card_shadow: Option<Shadow>,

    // Code Block Palette
    pub code_bg: Color,
    pub code_header_bg: Color,
    pub code_ink: Color,
    pub code_kw: Color,
    pub code_str: Color,
    pub code_num: Color,
    pub code_comment: Color,
    pub code_type: Color,

    // Data Visualization Palette (6 distinct high-harmony series colors)
    pub chart_palette: [Color; 6],
}

impl Theme {
    pub fn by_name(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "keynote-dark" | "keynote" | "dark" | "obsidian" => Self::keynote_dark(),
            "editorial" | "research" | "report" => Self::editorial(),
            "venture" | "vc" | "slate" | "indigo" => Self::venture(),
            "ivory" | "warm" | "boardroom" | "serif" => Self::ivory(),
            "swiss" | "bauhaus" | "minimal" | "linear" => Self::swiss(),
            "financial" | "ft" | "crimson" | "banking" => Self::financial(),
            _ => Self::executive(),
        }
    }

    /// Resolve a theme from an optional runtime `BrandTheme`, a `.kdtheme`/`.json` path, or a built-in slug.
    pub fn resolve(
        name: &str,
        base_dir: Option<&str>,
        brand_override: Option<&BrandTheme>,
    ) -> (Self, Option<BrandTheme>) {
        if let Some(brand) = brand_override {
            return (Self::from_brand(brand), Some(brand.clone()));
        }
        let low = name.trim().to_ascii_lowercase();
        if low.ends_with(".kdtheme") || low.ends_with(".json") {
            let p = Path::new(name.trim());
            let resolved = if p.is_absolute() {
                p.to_path_buf()
            } else if let Some(base) = base_dir {
                Path::new(base).join(p)
            } else {
                p.to_path_buf()
            };
            if let Ok(raw) = std::fs::read_to_string(&resolved)
                && let Ok(brand) = BrandTheme::from_json_str(&raw)
            {
                return (Self::from_brand(&brand), Some(brand));
            }
        }
        (Self::by_name(name), None)
    }

    /// Synthesize a full WCAG 2.1 AA hardened `Theme` from an imported corporate `BrandTheme`.
    pub fn from_brand(brand: &BrandTheme) -> Self {
        let mut t = Self::by_name(&brand.base);
        t.is_dark = brand.is_dark;
        t.heading_family = brand.heading_family;
        t.body_family = brand.body_family;

        let bg = Color::parse(&brand.bg).unwrap_or(t.bg);
        let surface = Color::parse(&brand.surface).unwrap_or(t.surface);
        let raw_ink = Color::parse(&brand.ink).unwrap_or(t.ink);
        let ink = Color::ensure_wcag_contrast(raw_ink, bg, 7.0);
        let raw_accent = Color::parse(&brand.accent).unwrap_or(t.accent);
        let accent = Color::ensure_wcag_contrast(raw_accent, surface, 4.5);
        let raw_accent2 = Color::parse(&brand.accent_secondary).unwrap_or(t.accent_secondary);
        let accent2 = Color::ensure_wcag_contrast(raw_accent2, surface, 4.5);

        t.bg = bg;
        t.bg_alt = if t.is_dark { bg.lighten(0.05) } else { bg.darken(0.03) };
        t.surface = surface;
        t.surface_soft = if t.is_dark {
            surface.lighten(0.06)
        } else {
            bg.lerp(ink, 0.04)
        };
        t.border = if t.is_dark {
            surface.lighten(0.14)
        } else {
            bg.lerp(ink, 0.14)
        };
        t.divider = t.border;
        t.ink = ink;
        t.ink_secondary = Color::ensure_wcag_contrast(ink.lerp(bg, 0.22), surface, 4.6);
        t.ink_muted = Color::ensure_wcag_contrast(ink.lerp(bg, 0.36), surface, 4.5);
        t.accent = accent;
        t.accent_secondary = accent2;
        t.accent_soft = if t.is_dark {
            raw_accent.lerp(surface, 0.78)
        } else {
            raw_accent.lerp(Color::WHITE, 0.88)
        };
        t.cover_bg_start = if t.is_dark {
            bg
        } else {
            raw_accent.lerp(Color::rgb(10, 16, 30), 0.74)
        };
        t.cover_bg_end = if t.is_dark {
            raw_accent.lerp(bg, 0.65)
        } else {
            raw_accent.lerp(Color::rgb(15, 23, 42), 0.50)
        };
        t.cover_ink = Color::ensure_wcag_contrast(Color::rgb(248, 250, 252), t.cover_bg_start, 7.0);
        t.cover_muted = Color::ensure_wcag_contrast(Color::rgb(203, 213, 225), t.cover_bg_start, 4.6);

        let mut pal = t.chart_palette;
        for (i, hex) in brand.chart_palette.iter().take(6).enumerate() {
            if let Some(c) = Color::parse(hex) {
                pal[i] = Color::ensure_wcag_contrast(c, surface, 3.2);
            }
        }
        pal[0] = accent;
        t.chart_palette = pal;
        t
    }

    pub fn with_accent_override(mut self, hex: Option<&str>) -> Self {
        if let Some(h) = hex
            && let Some(raw) = Color::parse(h)
        {
            // Preserve custom brand hue while guaranteeing WCAG AA contrast on card surfaces.
            let safe_accent = Color::ensure_wcag_contrast(raw, self.surface, 4.5);
            self.accent = safe_accent;
            self.accent_soft = if self.is_dark {
                raw.lerp(self.surface, 0.78)
            } else {
                raw.lerp(Color::WHITE, 0.88)
            };
            self.cover_bg_end = self.cover_bg_end.lerp(raw, 0.22);
            self.chart_palette[0] = safe_accent;
        }
        self
    }

    pub fn tone_colors(&self, tone: Tone) -> (Color, Color, Color) {
        // Returns (surface_bg, accent_fg, border_color)
        match tone {
            Tone::Positive => (self.positive_soft, self.positive, self.positive.with_alpha(0.35)),
            Tone::Warning => (self.warning_soft, self.warning, self.warning.with_alpha(0.35)),
            Tone::Danger => (self.danger_soft, self.danger, self.danger.with_alpha(0.35)),
            Tone::Accent => (self.accent_soft, self.accent, self.accent.with_alpha(0.4)),
            Tone::Dark => (
                self.surface_dark,
                if self.is_dark { self.accent } else { Color::WHITE },
                self.surface_dark.lighten(0.15),
            ),
            Tone::Soft => (self.surface_soft, self.ink, self.border),
            Tone::Outline => (self.bg, self.ink, self.border),
            Tone::Neutral => (self.surface_soft, self.ink_muted, self.border),
            Tone::Default => (self.surface, self.accent, self.border),
        }
    }

    /// 1. Executive Consulting (McKinsey / Goldman / BCG aesthetic)
    pub fn executive() -> Self {
        Self {
            name: "executive",
            display_name: "Executive Consulting",
            description: "Crisp cool-white canvas, deep navy cover, cobalt blue authority — McKinsey & Goldman grade.",
            is_dark: false,
            bg: Color::rgb(248, 250, 252),
            bg_alt: Color::rgb(241, 245, 249),
            cover_bg_start: Color::rgb(11, 23, 54),
            cover_bg_end: Color::rgb(20, 46, 98),
            cover_ink: Color::rgb(248, 250, 252),
            cover_muted: Color::rgb(186, 204, 232),
            surface: Color::rgb(255, 255, 255),
            surface_soft: Color::rgb(241, 245, 249),
            surface_dark: Color::rgb(15, 23, 42),
            border: Color::rgb(220, 228, 238),
            divider: Color::rgb(203, 213, 225),
            ink: Color::rgb(15, 23, 42),
            ink_secondary: Color::rgb(51, 65, 85),
            ink_muted: Color::rgb(71, 85, 105),
            accent: Color::rgb(29, 78, 216),
            accent_secondary: Color::rgb(2, 132, 199),
            accent_soft: Color::rgb(235, 242, 255),
            positive: Color::rgb(5, 122, 85),
            positive_soft: Color::rgb(232, 249, 241),
            warning: Color::rgb(180, 83, 9),
            warning_soft: Color::rgb(254, 243, 222),
            danger: Color::rgb(185, 28, 28),
            danger_soft: Color::rgb(254, 234, 234),
            heading_family: FontFamily::Sans,
            body_family: FontFamily::Sans,
            card_radius: 10.0,
            card_shadow: Some(Shadow {
                dx: 0.0,
                dy: 3.0,
                blur: 10.0,
                color: Color::rgba(15, 23, 42, 16),
            }),
            code_bg: Color::rgb(15, 23, 42),
            code_header_bg: Color::rgb(30, 41, 59),
            code_ink: Color::rgb(226, 232, 240),
            code_kw: Color::rgb(125, 211, 252),
            code_str: Color::rgb(110, 231, 183),
            code_num: Color::rgb(252, 211, 77),
            code_comment: Color::rgb(148, 163, 184),
            code_type: Color::rgb(196, 181, 253),
            chart_palette: [
                Color::rgb(29, 78, 216),
                Color::rgb(14, 165, 233),
                Color::rgb(13, 148, 136),
                Color::rgb(217, 119, 6),
                Color::rgb(99, 102, 241),
                Color::rgb(219, 39, 119),
            ],
        }
    }

    /// 2. Keynote Dark (Apple / Linear / OpenAI Product Launch aesthetic)
    pub fn keynote_dark() -> Self {
        Self {
            name: "keynote-dark",
            display_name: "Keynote Dark",
            description: "Obsidian deep-space canvas, luminous cyan & indigo accents, sleek glassmorphic cards.",
            is_dark: true,
            bg: Color::rgb(9, 13, 24),
            bg_alt: Color::rgb(15, 22, 38),
            cover_bg_start: Color::rgb(6, 10, 20),
            cover_bg_end: Color::rgb(19, 28, 56),
            cover_ink: Color::rgb(248, 250, 252),
            cover_muted: Color::rgb(158, 174, 200),
            surface: Color::rgb(17, 24, 39),
            surface_soft: Color::rgb(23, 33, 52),
            surface_dark: Color::rgb(11, 16, 28),
            border: Color::rgb(42, 54, 78),
            divider: Color::rgb(37, 49, 72),
            ink: Color::rgb(245, 248, 255),
            ink_secondary: Color::rgb(203, 213, 225),
            ink_muted: Color::rgb(148, 163, 184),
            accent: Color::rgb(56, 189, 248),
            accent_secondary: Color::rgb(129, 140, 248),
            accent_soft: Color::rgb(18, 42, 66),
            positive: Color::rgb(52, 211, 153),
            positive_soft: Color::rgb(14, 48, 42),
            warning: Color::rgb(251, 191, 36),
            warning_soft: Color::rgb(56, 42, 16),
            danger: Color::rgb(251, 113, 133),
            danger_soft: Color::rgb(62, 24, 35),
            heading_family: FontFamily::Sans,
            body_family: FontFamily::Sans,
            card_radius: 12.0,
            card_shadow: Some(Shadow {
                dx: 0.0,
                dy: 6.0,
                blur: 16.0,
                color: Color::rgba(0, 0, 0, 72),
            }),
            code_bg: Color::rgb(12, 17, 29),
            code_header_bg: Color::rgb(24, 33, 52),
            code_ink: Color::rgb(226, 232, 240),
            code_kw: Color::rgb(125, 211, 252),
            code_str: Color::rgb(110, 231, 183),
            code_num: Color::rgb(253, 224, 71),
            code_comment: Color::rgb(148, 163, 184),
            code_type: Color::rgb(196, 181, 253),
            chart_palette: [
                Color::rgb(56, 189, 248),
                Color::rgb(129, 140, 248),
                Color::rgb(52, 211, 153),
                Color::rgb(251, 191, 36),
                Color::rgb(251, 113, 133),
                Color::rgb(167, 139, 250),
            ],
        }
    }

    /// 3. Swiss Editorial / Equity & Technical Research Report
    pub fn editorial() -> Self {
        Self {
            name: "editorial",
            display_name: "Swiss Editorial Research",
            description: "Print-grade white paper, Georgia/Songti serif authority, deep steel-navy & crimson accents.",
            is_dark: false,
            bg: Color::rgb(255, 255, 255),
            bg_alt: Color::rgb(248, 249, 250),
            cover_bg_start: Color::rgb(19, 34, 56),
            cover_bg_end: Color::rgb(32, 54, 86),
            cover_ink: Color::rgb(255, 255, 255),
            cover_muted: Color::rgb(198, 210, 228),
            surface: Color::rgb(250, 250, 252),
            surface_soft: Color::rgb(243, 244, 246),
            surface_dark: Color::rgb(24, 34, 52),
            border: Color::rgb(214, 219, 226),
            divider: Color::rgb(194, 200, 210),
            ink: Color::rgb(17, 24, 39),
            ink_secondary: Color::rgb(55, 65, 81),
            ink_muted: Color::rgb(75, 85, 99),
            accent: Color::rgb(30, 58, 95),
            accent_secondary: Color::rgb(165, 28, 48),
            accent_soft: Color::rgb(236, 241, 248),
            positive: Color::rgb(15, 118, 110),
            positive_soft: Color::rgb(232, 247, 245),
            warning: Color::rgb(180, 83, 9),
            warning_soft: Color::rgb(254, 244, 224),
            danger: Color::rgb(165, 28, 48),
            danger_soft: Color::rgb(252, 236, 238),
            heading_family: FontFamily::Serif,
            body_family: FontFamily::Sans,
            card_radius: 6.0,
            card_shadow: None,
            code_bg: Color::rgb(22, 27, 38),
            code_header_bg: Color::rgb(36, 44, 60),
            code_ink: Color::rgb(230, 236, 245),
            code_kw: Color::rgb(147, 197, 253),
            code_str: Color::rgb(134, 239, 172),
            code_num: Color::rgb(253, 224, 71),
            code_comment: Color::rgb(156, 163, 175),
            code_type: Color::rgb(216, 180, 254),
            chart_palette: [
                Color::rgb(30, 58, 95),
                Color::rgb(165, 28, 48),
                Color::rgb(15, 118, 110),
                Color::rgb(180, 83, 9),
                Color::rgb(79, 70, 229),
                Color::rgb(100, 116, 139),
            ],
        }
    }

    /// 4. Venture Slate (Sequoia / a16z AI Infrastructure Fundraising Deck)
    pub fn venture() -> Self {
        Self {
            name: "venture",
            display_name: "Venture Indigo",
            description: "Modern VC fundraising palette — clean mist canvas, electric indigo & emerald growth indicators.",
            is_dark: false,
            bg: Color::rgb(245, 247, 252),
            bg_alt: Color::rgb(238, 242, 250),
            cover_bg_start: Color::rgb(13, 16, 33),
            cover_bg_end: Color::rgb(39, 32, 92),
            cover_ink: Color::rgb(248, 250, 252),
            cover_muted: Color::rgb(196, 202, 235),
            surface: Color::rgb(255, 255, 255),
            surface_soft: Color::rgb(238, 241, 252),
            surface_dark: Color::rgb(17, 21, 44),
            border: Color::rgb(218, 224, 240),
            divider: Color::rgb(203, 210, 230),
            ink: Color::rgb(15, 20, 40),
            ink_secondary: Color::rgb(52, 60, 84),
            ink_muted: Color::rgb(76, 86, 114),
            accent: Color::rgb(79, 70, 229),
            accent_secondary: Color::rgb(13, 148, 136),
            accent_soft: Color::rgb(238, 237, 254),
            positive: Color::rgb(5, 122, 85),
            positive_soft: Color::rgb(232, 249, 241),
            warning: Color::rgb(180, 83, 9),
            warning_soft: Color::rgb(254, 243, 222),
            danger: Color::rgb(190, 24, 93),
            danger_soft: Color::rgb(253, 235, 243),
            heading_family: FontFamily::Sans,
            body_family: FontFamily::Sans,
            card_radius: 12.0,
            card_shadow: Some(Shadow {
                dx: 0.0,
                dy: 4.0,
                blur: 12.0,
                color: Color::rgba(30, 27, 75, 16),
            }),
            code_bg: Color::rgb(17, 20, 38),
            code_header_bg: Color::rgb(30, 35, 62),
            code_ink: Color::rgb(228, 233, 246),
            code_kw: Color::rgb(165, 180, 252),
            code_str: Color::rgb(110, 231, 183),
            code_num: Color::rgb(252, 211, 77),
            code_comment: Color::rgb(148, 163, 184),
            code_type: Color::rgb(125, 211, 252),
            chart_palette: [
                Color::rgb(79, 70, 229),
                Color::rgb(13, 148, 136),
                Color::rgb(217, 119, 6),
                Color::rgb(219, 39, 119),
                Color::rgb(37, 99, 235),
                Color::rgb(124, 58, 237),
            ],
        }
    }

    /// 5. Ivory Boardroom (Warm Architectural / Sovereign Wealth & Luxury Advisory)
    pub fn ivory() -> Self {
        Self {
            name: "ivory",
            display_name: "Ivory Boardroom",
            description: "Warm alabaster paper, serif display titles, deep forest emerald & burnished amber.",
            is_dark: false,
            bg: Color::rgb(250, 248, 244),
            bg_alt: Color::rgb(243, 239, 232),
            cover_bg_start: Color::rgb(20, 36, 30),
            cover_bg_end: Color::rgb(34, 58, 49),
            cover_ink: Color::rgb(250, 248, 244),
            cover_muted: Color::rgb(198, 212, 204),
            surface: Color::rgb(255, 255, 255),
            surface_soft: Color::rgb(244, 240, 233),
            surface_dark: Color::rgb(28, 38, 34),
            border: Color::rgb(228, 222, 212),
            divider: Color::rgb(214, 206, 194),
            ink: Color::rgb(28, 25, 23),
            ink_secondary: Color::rgb(68, 64, 60),
            ink_muted: Color::rgb(87, 83, 78),
            accent: Color::rgb(20, 83, 45),
            accent_secondary: Color::rgb(180, 83, 9),
            accent_soft: Color::rgb(233, 244, 236),
            positive: Color::rgb(21, 128, 61),
            positive_soft: Color::rgb(233, 246, 237),
            warning: Color::rgb(180, 83, 9),
            warning_soft: Color::rgb(253, 242, 222),
            danger: Color::rgb(185, 28, 28),
            danger_soft: Color::rgb(253, 235, 235),
            heading_family: FontFamily::Serif,
            body_family: FontFamily::Sans,
            card_radius: 8.0,
            card_shadow: Some(Shadow {
                dx: 0.0,
                dy: 2.0,
                blur: 8.0,
                color: Color::rgba(28, 25, 23, 14),
            }),
            code_bg: Color::rgb(28, 32, 30),
            code_header_bg: Color::rgb(42, 48, 45),
            code_ink: Color::rgb(238, 236, 230),
            code_kw: Color::rgb(134, 239, 172),
            code_str: Color::rgb(253, 224, 71),
            code_num: Color::rgb(253, 186, 116),
            code_comment: Color::rgb(168, 162, 158),
            code_type: Color::rgb(147, 197, 253),
            chart_palette: [
                Color::rgb(20, 83, 45),
                Color::rgb(180, 83, 9),
                Color::rgb(30, 64, 175),
                Color::rgb(124, 45, 18),
                Color::rgb(15, 118, 110),
                Color::rgb(87, 83, 78),
            ],
        }
    }

    /// 6. Swiss Bauhaus Minimal (International Typographic Style — crisp architectural grid, vermilion & jet black)
    pub fn swiss() -> Self {
        Self {
            name: "swiss",
            display_name: "Swiss Bauhaus",
            description: "International Typographic Style — crisp architectural paper, sharp 3pt radii, jet black & Swiss vermilion.",
            is_dark: false,
            bg: Color::rgb(250, 250, 250),
            bg_alt: Color::rgb(244, 244, 245),
            cover_bg_start: Color::rgb(16, 16, 18),
            cover_bg_end: Color::rgb(32, 32, 36),
            cover_ink: Color::rgb(255, 255, 255),
            cover_muted: Color::rgb(188, 188, 196),
            surface: Color::rgb(255, 255, 255),
            surface_soft: Color::rgb(244, 244, 245),
            surface_dark: Color::rgb(18, 18, 20),
            border: Color::rgb(212, 212, 216),
            divider: Color::rgb(161, 161, 170),
            ink: Color::rgb(12, 12, 14),
            ink_secondary: Color::rgb(52, 52, 58),
            ink_muted: Color::rgb(82, 82, 91),
            accent: Color::rgb(204, 34, 34),
            accent_secondary: Color::rgb(24, 24, 27),
            accent_soft: Color::rgb(254, 240, 240),
            positive: Color::rgb(15, 118, 110),
            positive_soft: Color::rgb(236, 248, 247),
            warning: Color::rgb(180, 83, 9),
            warning_soft: Color::rgb(254, 244, 224),
            danger: Color::rgb(185, 28, 28),
            danger_soft: Color::rgb(254, 238, 238),
            heading_family: FontFamily::Sans,
            body_family: FontFamily::Sans,
            card_radius: 3.0,
            card_shadow: None,
            code_bg: Color::rgb(18, 18, 20),
            code_header_bg: Color::rgb(34, 34, 38),
            code_ink: Color::rgb(240, 240, 244),
            code_kw: Color::rgb(248, 113, 113),
            code_str: Color::rgb(134, 239, 172),
            code_num: Color::rgb(253, 224, 71),
            code_comment: Color::rgb(161, 161, 170),
            code_type: Color::rgb(147, 197, 253),
            chart_palette: [
                Color::rgb(204, 34, 34),
                Color::rgb(24, 24, 27),
                Color::rgb(15, 118, 110),
                Color::rgb(37, 99, 235),
                Color::rgb(180, 83, 9),
                Color::rgb(113, 113, 122),
            ],
        }
    }

    /// 7. Institutional Financial (Financial Times / Wall Street Research — warm salmon-parchment & deep burgundy-navy)
    pub fn financial() -> Self {
        Self {
            name: "financial",
            display_name: "Institutional Financial",
            description: "Financial Times & sell-side research aesthetic — warm parchment paper, serif display, deep burgundy & Oxford navy.",
            is_dark: false,
            bg: Color::rgb(255, 246, 238),
            bg_alt: Color::rgb(249, 236, 224),
            cover_bg_start: Color::rgb(46, 16, 30),
            cover_bg_end: Color::rgb(78, 22, 46),
            cover_ink: Color::rgb(255, 248, 242),
            cover_muted: Color::rgb(228, 200, 208),
            surface: Color::rgb(255, 252, 248),
            surface_soft: Color::rgb(248, 238, 228),
            surface_dark: Color::rgb(36, 22, 30),
            border: Color::rgb(228, 210, 196),
            divider: Color::rgb(208, 188, 172),
            ink: Color::rgb(28, 20, 18),
            ink_secondary: Color::rgb(72, 58, 52),
            ink_muted: Color::rgb(96, 78, 70),
            accent: Color::rgb(136, 19, 55),
            accent_secondary: Color::rgb(15, 76, 129),
            accent_soft: Color::rgb(250, 234, 238),
            positive: Color::rgb(15, 118, 110),
            positive_soft: Color::rgb(232, 246, 244),
            warning: Color::rgb(161, 72, 10),
            warning_soft: Color::rgb(253, 241, 222),
            danger: Color::rgb(159, 18, 57),
            danger_soft: Color::rgb(252, 234, 238),
            heading_family: FontFamily::Serif,
            body_family: FontFamily::Sans,
            card_radius: 5.0,
            card_shadow: Some(Shadow {
                dx: 0.0,
                dy: 2.0,
                blur: 6.0,
                color: Color::rgba(60, 28, 24, 14),
            }),
            code_bg: Color::rgb(30, 22, 26),
            code_header_bg: Color::rgb(48, 34, 42),
            code_ink: Color::rgb(244, 236, 232),
            code_kw: Color::rgb(251, 146, 170),
            code_str: Color::rgb(134, 239, 172),
            code_num: Color::rgb(253, 224, 71),
            code_comment: Color::rgb(176, 158, 154),
            code_type: Color::rgb(147, 197, 253),
            chart_palette: [
                Color::rgb(136, 19, 55),
                Color::rgb(15, 76, 129),
                Color::rgb(15, 118, 110),
                Color::rgb(180, 83, 9),
                Color::rgb(88, 28, 135),
                Color::rgb(100, 88, 82),
            ],
        }
    }
}

pub struct ThemeCatalog;

impl ThemeCatalog {
    pub fn all() -> [Theme; 7] {
        [
            Theme::executive(),
            Theme::keynote_dark(),
            Theme::editorial(),
            Theme::venture(),
            Theme::ivory(),
            Theme::swiss(),
            Theme::financial(),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_seven_themes_pass_wcag_aa_contrast() {
        for t in ThemeCatalog::all() {
            assert!(
                Color::contrast_ratio(t.ink, t.bg) >= 7.0,
                "theme {} ink on bg failed AAA",
                t.name
            );
            assert!(
                Color::contrast_ratio(t.ink, t.surface) >= 7.0,
                "theme {} ink on surface failed AAA",
                t.name
            );
            assert!(
                Color::contrast_ratio(t.ink_muted, t.surface) >= 4.5,
                "theme {} muted ink on surface failed AA: {:.2}",
                t.name,
                Color::contrast_ratio(t.ink_muted, t.surface)
            );
            assert!(
                Color::contrast_ratio(t.cover_ink, t.cover_bg_start) >= 7.0,
                "theme {} cover ink failed",
                t.name
            );
            assert!(
                Color::contrast_ratio(t.cover_muted, t.cover_bg_end) >= 4.5,
                "theme {} cover muted failed: {:.2}",
                t.name,
                Color::contrast_ratio(t.cover_muted, t.cover_bg_end)
            );
        }

        // Enterprise custom brand override keeps WCAG AA safety even for very light brand colors
        let branded = Theme::executive().with_accent_override(Some("#38BDF8"));
        assert!(Color::contrast_ratio(branded.accent, branded.surface) >= 4.5);
    }
}
