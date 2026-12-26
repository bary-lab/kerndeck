//! RGBA color algebra and exact WCAG 2.1 relative luminance & contrast ratio utilities.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const TRANSPARENT: Self = Self::rgba(0, 0, 0, 0);
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    pub const WHITE: Self = Self::rgb(255, 255, 255);

    #[inline]
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    #[inline]
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    #[inline]
    pub fn with_alpha(self, alpha: f32) -> Self {
        let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        Self { a, ..self }
    }

    #[inline]
    pub fn alpha_f32(self) -> f32 {
        self.a as f32 / 255.0
    }

    /// Parse `#RGB`, `#RRGGBB`, `#RRGGBBAA` or a small set of standard CSS color names.
    pub fn parse(input: &str) -> Option<Self> {
        let s = input.trim();
        if let Some(hex) = s.strip_prefix('#') {
            return match hex.len() {
                3 => {
                    let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
                    let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
                    let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
                    Some(Self::rgb(r, g, b))
                }
                6 => {
                    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                    Some(Self::rgb(r, g, b))
                }
                8 => {
                    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                    let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                    Some(Self::rgba(r, g, b, a))
                }
                _ => None,
            };
        }
        match s.to_ascii_lowercase().as_str() {
            "white" => Some(Self::WHITE),
            "black" => Some(Self::BLACK),
            "transparent" => Some(Self::TRANSPARENT),
            "red" => Some(Self::rgb(220, 38, 38)),
            "green" => Some(Self::rgb(22, 163, 74)),
            "blue" => Some(Self::rgb(37, 99, 235)),
            "amber" | "orange" => Some(Self::rgb(217, 119, 6)),
            "purple" | "violet" => Some(Self::rgb(124, 58, 237)),
            "cyan" | "teal" => Some(Self::rgb(8, 145, 178)),
            "gray" | "grey" | "slate" => Some(Self::rgb(100, 116, 139)),
            _ => None,
        }
    }

    pub fn to_hex_rgb(self) -> String {
        format!("{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn to_hex_string(self) -> String {
        if self.a == 255 {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            format!("#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, self.a)
        }
    }

    /// Porter-Duff SrcOver compositing of `self` over opaque `bg`.
    pub fn blend_over(self, bg: Color) -> Color {
        if self.a == 255 {
            return self;
        }
        if self.a == 0 {
            return bg;
        }
        let sa = self.a as f32 / 255.0;
        let da = bg.a as f32 / 255.0;
        let out_a = sa + da * (1.0 - sa);
        if out_a <= 1e-6 {
            return Color::TRANSPARENT;
        }
        let blend = |sc: u8, dc: u8| -> u8 {
            let v = ((sc as f32 * sa) + (dc as f32 * da * (1.0 - sa))) / out_a;
            v.round().clamp(0.0, 255.0) as u8
        };
        Color::rgba(
            blend(self.r, bg.r),
            blend(self.g, bg.g),
            blend(self.b, bg.b),
            (out_a * 255.0).round().clamp(0.0, 255.0) as u8,
        )
    }

    pub fn lerp(self, other: Color, t: f32) -> Color {
        let t = t.clamp(0.0, 1.0);
        let mix = |a: u8, b: u8| -> u8 {
            (a as f32 + (b as f32 - a as f32) * t)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        Color::rgba(
            mix(self.r, other.r),
            mix(self.g, other.g),
            mix(self.b, other.b),
            mix(self.a, other.a),
        )
    }

    pub fn lighten(self, amount: f32) -> Color {
        self.lerp(Color::rgba(255, 255, 255, self.a), amount)
    }

    pub fn darken(self, amount: f32) -> Color {
        self.lerp(Color::rgba(0, 0, 0, self.a), amount)
    }

    /// WCAG 2.1 relative luminance in `[0.0, 1.0]`.
    pub fn relative_luminance(self) -> f64 {
        fn linearize(c: u8) -> f64 {
            let s = c as f64 / 255.0;
            if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * linearize(self.r) + 0.7152 * linearize(self.g) + 0.0722 * linearize(self.b)
    }

    /// WCAG 2.1 contrast ratio in `[1.0, 21.0]`, alpha-compositing foreground over background first.
    pub fn contrast_ratio(fg: Color, bg: Color) -> f64 {
        let effective_bg = if bg.a < 255 {
            bg.blend_over(Color::WHITE)
        } else {
            bg
        };
        let effective_fg = fg.blend_over(effective_bg);
        let l1 = effective_fg.relative_luminance();
        let l2 = effective_bg.relative_luminance();
        let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }

    /// Adjust `fg` toward white or black until `contrast_ratio(fg, bg) >= min_ratio`, preserving tint.
    pub fn ensure_wcag_contrast(fg: Color, bg: Color, min_ratio: f64) -> Color {
        if Self::contrast_ratio(fg, bg) >= min_ratio {
            return fg;
        }
        let bg_lum = bg.relative_luminance();
        // Move toward pure white on dark backgrounds, toward crisp obsidian on light/bright backgrounds.
        let target = if bg_lum < 0.25 {
            Color::rgba(255, 255, 255, 255)
        } else {
            Color::rgba(9, 13, 24, 255)
        };
        // If foreground is achromatic (white/black/neutral gray), snap directly to crisp target ink
        // rather than stopping at a muddy mid-gray at 4.5:1.
        let max_c = fg.r.max(fg.g).max(fg.b);
        let min_c = fg.r.min(fg.g).min(fg.b);
        if max_c - min_c <= 16 && (fg.r > 235 || fg.r < 25) {
            return target;
        }
        let opaque_fg = Color::rgb(fg.r, fg.g, fg.b);
        let mut lo = 0.0_f32;
        let mut hi = 1.0_f32;
        let mut best = target;
        for _ in 0..16 {
            let mid = 0.5 * (lo + hi);
            let candidate = opaque_fg.lerp(target, mid);
            if Self::contrast_ratio(candidate, bg) >= min_ratio {
                best = candidate;
                hi = mid;
            } else {
                lo = mid;
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_and_names() {
        assert_eq!(Color::parse("#fff"), Some(Color::WHITE));
        assert_eq!(Color::parse("#0F172A"), Some(Color::rgb(15, 23, 42)));
        assert_eq!(Color::parse("#2563EB80"), Some(Color::rgba(37, 99, 235, 128)));
        assert_eq!(Color::parse("white"), Some(Color::WHITE));
        assert_eq!(Color::parse("bad"), None);
    }

    #[test]
    fn wcag_contrast_and_auto_fix() {
        let bw = Color::contrast_ratio(Color::BLACK, Color::WHITE);
        assert!((bw - 21.0).abs() < 0.01);

        let low = Color::rgb(180, 185, 195);
        assert!(Color::contrast_ratio(low, Color::WHITE) < 4.5);
        let fixed = Color::ensure_wcag_contrast(low, Color::WHITE, 4.5);
        assert!(Color::contrast_ratio(fixed, Color::WHITE) >= 4.5);

        let dark_bg = Color::rgb(15, 23, 42);
        let dim_fg = Color::rgb(55, 65, 81);
        assert!(Color::contrast_ratio(dim_fg, dark_bg) < 4.5);
        let fixed_dark = Color::ensure_wcag_contrast(dim_fg, dark_bg, 4.5);
        assert!(Color::contrast_ratio(fixed_dark, dark_bg) >= 4.5);
    }
}
