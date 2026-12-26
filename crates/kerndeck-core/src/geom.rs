//! 2D geometric primitives in typographical points (`1 pt = 1/72 in = 12,700 EMU`).

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    #[inline]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Size {
    pub w: f32,
    pub h: f32,
}

impl Size {
    #[inline]
    pub const fn new(w: f32, h: f32) -> Self {
        Self { w, h }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Edges {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl Edges {
    #[inline]
    pub const fn uniform(v: f32) -> Self {
        Self {
            top: v,
            right: v,
            bottom: v,
            left: v,
        }
    }

    #[inline]
    pub const fn hv(horiz: f32, vert: f32) -> Self {
        Self {
            top: vert,
            right: horiz,
            bottom: vert,
            left: horiz,
        }
    }

    #[inline]
    pub const fn new(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    #[inline]
    pub fn horizontal(self) -> f32 {
        self.left + self.right
    }

    #[inline]
    pub fn vertical(self) -> f32 {
        self.top + self.bottom
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    #[inline]
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    #[inline]
    pub fn right(self) -> f32 {
        self.x + self.w
    }

    #[inline]
    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    #[inline]
    pub fn center(self) -> Point {
        Point::new(self.x + self.w * 0.5, self.y + self.h * 0.5)
    }

    #[inline]
    pub fn area(self) -> f32 {
        self.w.max(0.0) * self.h.max(0.0)
    }

    #[inline]
    pub fn inset(self, edges: Edges) -> Self {
        Self {
            x: self.x + edges.left,
            y: self.y + edges.top,
            w: (self.w - edges.horizontal()).max(0.0),
            h: (self.h - edges.vertical()).max(0.0),
        }
    }

    #[inline]
    pub fn expand(self, delta: f32) -> Self {
        Self {
            x: self.x - delta,
            y: self.y - delta,
            w: (self.w + delta * 2.0).max(0.0),
            h: (self.h + delta * 2.0).max(0.0),
        }
    }

    pub fn intersection(self, other: Rect) -> Option<Rect> {
        let x0 = self.x.max(other.x);
        let y0 = self.y.max(other.y);
        let x1 = self.right().min(other.right());
        let y1 = self.bottom().min(other.bottom());
        if x1 > x0 && y1 > y0 {
            Some(Rect::new(x0, y0, x1 - x0, y1 - y0))
        } else {
            None
        }
    }

    pub fn intersection_area(self, other: Rect) -> f32 {
        self.intersection(other).map_or(0.0, Rect::area)
    }

    /// True if `other` lies completely within `self` up to `eps` tolerance.
    pub fn contains_rect(self, other: Rect, eps: f32) -> bool {
        other.x >= self.x - eps
            && other.y >= self.y - eps
            && other.right() <= self.right() + eps
            && other.bottom() <= self.bottom() + eps
    }
}

/// Standard physical page / slide dimensions in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PageSize {
    /// 16:9 Widescreen PowerPoint (`13.333 in × 7.5 in` = `960 × 540 pt`, `12192000 × 6858000 EMU`).
    Slide16x9,
    /// 4:3 Classic Presentation (`10 in × 7.5 in` = `720 × 540 pt`).
    Slide4x3,
    /// ISO 216 A4 Portrait (`210 × 297 mm` = `595.28 × 841.89 pt`).
    A4,
    /// ISO 216 A4 Landscape (`841.89 × 595.28 pt`).
    A4Landscape,
    /// US Letter Portrait (`8.5 × 11 in` = `612 × 792 pt`).
    Letter,
    /// Custom width & height in points.
    Custom(f32, f32),
}

impl PageSize {
    pub fn size(self) -> Size {
        match self {
            PageSize::Slide16x9 => Size::new(960.0, 540.0),
            PageSize::Slide4x3 => Size::new(720.0, 540.0),
            PageSize::A4 => Size::new(595.28, 841.89),
            PageSize::A4Landscape => Size::new(841.89, 595.28),
            PageSize::Letter => Size::new(612.0, 792.0),
            PageSize::Custom(w, h) => Size::new(w, h),
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "16:9" | "16x9" | "slide" | "widescreen" => Some(PageSize::Slide16x9),
            "4:3" | "4x3" => Some(PageSize::Slide4x3),
            "a4" | "a4-portrait" => Some(PageSize::A4),
            "a4-landscape" => Some(PageSize::A4Landscape),
            "letter" => Some(PageSize::Letter),
            _ => None,
        }
    }
}

/// Convert typographical points to OOXML English Metric Units (`1 pt = 12,700 EMU`).
#[inline]
pub fn pt_to_emu(pt: f32) -> i64 {
    (pt as f64 * 12_700.0).round() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slide_emu_exact() {
        let s = PageSize::Slide16x9.size();
        assert_eq!(pt_to_emu(s.w), 12_192_000);
        assert_eq!(pt_to_emu(s.h), 6_858_000);
    }

    #[test]
    fn rect_intersection_checks() {
        let a = Rect::new(0.0, 0.0, 100.0, 50.0);
        let b = Rect::new(80.0, 25.0, 50.0, 50.0);
        assert_eq!(a.intersection_area(b), 20.0 * 25.0);
        let c = Rect::new(200.0, 200.0, 10.0, 10.0);
        assert_eq!(a.intersection_area(c), 0.0);
    }
}
