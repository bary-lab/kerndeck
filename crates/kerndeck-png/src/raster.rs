//! Analytical anti-aliased 2D rasterizer + TrueType glyph scanline coverage rasterizer.

use kerndeck_core::{
    Color, DrawCmd, Fill, Gradient, ImageCmd, ImageFormat, PageScene, PathOp, Point, Rect, Shadow,
    ShapeKind, Stroke, TableCmd, TextBoxCmd, compute_image_fit, decode_png_rgba,
};
use kerndeck_font::{FontRegistry, FontSlot};
use std::collections::HashMap;
use std::f32::consts::PI;
use ttf_parser::{GlyphId, OutlineBuilder};

struct GlyphBitmap {
    min_x: i32,
    min_y: i32,
    width: usize,
    height: usize,
    alpha: Vec<u8>,
}

struct Canvas {
    w: usize,
    h: usize,
    scale: f32,
    pixels: Vec<u8>,
    clip_stack: Vec<(i32, i32, i32, i32)>,
    rounded_clip: Option<(f32, f32, f32, f32, f32)>, // (cx, cy, bx, by, r) in px
    glyph_cache: HashMap<(FontSlot, u16, u16), GlyphBitmap>,
}

impl Canvas {
    fn new(w: usize, h: usize, scale: f32) -> Self {
        Self {
            w,
            h,
            scale,
            pixels: vec![0u8; w * h * 4],
            clip_stack: vec![(0, 0, w as i32, h as i32)],
            rounded_clip: None,
            glyph_cache: HashMap::new(),
        }
    }

    fn set_rounded_clip(&mut self, rect: Rect, radius: f32) {
        let s = self.scale;
        let rw = rect.w * s;
        let rh = rect.h * s;
        let rr = (radius * s).min(rw * 0.5).min(rh * 0.5).max(0.0);
        let cx = rect.x * s + rw * 0.5;
        let cy = rect.y * s + rh * 0.5;
        self.rounded_clip = Some((cx, cy, rw * 0.5 - rr, rh * 0.5 - rr, rr));
    }

    fn clear_rounded_clip(&mut self) {
        self.rounded_clip = None;
    }

    #[inline]
    fn clip(&self) -> (i32, i32, i32, i32) {
        *self.clip_stack.last().unwrap_or(&(0, 0, self.w as i32, self.h as i32))
    }

    fn push_clip(&mut self, r: Rect) {
        let (cx0, cy0, cx1, cy1) = self.clip();
        let x0 = (r.x * self.scale).floor() as i32;
        let y0 = (r.y * self.scale).floor() as i32;
        let x1 = (r.right() * self.scale).ceil() as i32;
        let y1 = (r.bottom() * self.scale).ceil() as i32;
        self.clip_stack
            .push((cx0.max(x0), cy0.max(y0), cx1.min(x1), cy1.min(y1)));
    }

    fn pop_clip(&mut self) {
        if self.clip_stack.len() > 1 {
            self.clip_stack.pop();
        }
    }

    #[inline]
    fn blend_pixel(&mut self, x: i32, y: i32, col: Color, cov: f32) {
        if cov <= 0.002 || col.a == 0 {
            return;
        }
        let (cx0, cy0, cx1, cy1) = self.clip();
        if x < cx0 || x >= cx1 || y < cy0 || y >= cy1 {
            return;
        }
        let mut eff_cov = cov.clamp(0.0, 1.0);
        if let Some((rcx, rcy, rbx, rby, rr)) = self.rounded_clip {
            let px = (x as f32 + 0.5 - rcx).abs() - rbx;
            let py = (y as f32 + 0.5 - rcy).abs() - rby;
            let sdf = px.max(0.0).hypot(py.max(0.0)) + px.max(py).min(0.0) - rr;
            let r_cov = (0.5 - sdf).clamp(0.0, 1.0);
            eff_cov *= r_cov;
            if eff_cov <= 0.002 {
                return;
            }
        }
        let sa = (col.a as f32 / 255.0) * eff_cov;
        let idx = (y as usize * self.w + x as usize) * 4;
        if sa >= 0.998 {
            self.pixels[idx] = col.r;
            self.pixels[idx + 1] = col.g;
            self.pixels[idx + 2] = col.b;
            self.pixels[idx + 3] = 255;
            return;
        }
        let inv = 1.0 - sa;
        self.pixels[idx] = (col.r as f32 * sa + self.pixels[idx] as f32 * inv + 0.5) as u8;
        self.pixels[idx + 1] = (col.g as f32 * sa + self.pixels[idx + 1] as f32 * inv + 0.5) as u8;
        self.pixels[idx + 2] = (col.b as f32 * sa + self.pixels[idx + 2] as f32 * inv + 0.5) as u8;
        self.pixels[idx + 3] = 255;
    }

    fn eval_fill(fill: &Fill, x_pt: f32, y_pt: f32) -> Color {
        match fill {
            Fill::Solid(c) => *c,
            Fill::Gradient(Gradient::Linear { x0, y0, x1, y1, stops }) => {
                let dx = x1 - x0;
                let dy = y1 - y0;
                let len2 = (dx * dx + dy * dy).max(1e-6);
                let t = (((x_pt - x0) * dx + (y_pt - y0) * dy) / len2).clamp(0.0, 1.0);
                sample_stops(stops, t)
            }
            Fill::Gradient(Gradient::Radial { cx, cy, r, stops }) => {
                let d = ((x_pt - cx).hypot(y_pt - cy) / r.max(1e-4)).clamp(0.0, 1.0);
                sample_stops(stops, d)
            }
        }
    }

    fn fill_background(&mut self, fill: &Fill) {
        let inv_s = 1.0 / self.scale;
        match fill {
            Fill::Solid(c) => {
                for px in self.pixels.as_chunks_mut::<4>().0 {
                    px[0] = c.r;
                    px[1] = c.g;
                    px[2] = c.b;
                    px[3] = 255;
                }
            }
            Fill::Gradient(_) => {
                for y in 0..self.h {
                    let y_pt = (y as f32 + 0.5) * inv_s;
                    let row_off = y * self.w * 4;
                    for x in 0..self.w {
                        let x_pt = (x as f32 + 0.5) * inv_s;
                        let c = Self::eval_fill(fill, x_pt, y_pt);
                        let i = row_off + x * 4;
                        self.pixels[i] = c.r;
                        self.pixels[i + 1] = c.g;
                        self.pixels[i + 2] = c.b;
                        self.pixels[i + 3] = 255;
                    }
                }
            }
        }
    }

    fn draw_rounded_rect_shadow(
        &mut self,
        rect: Rect,
        radius: f32,
        sh: Shadow,
        opaque_occluder: bool,
    ) {
        let s = self.scale;
        let sigma = (sh.blur * s * 0.45).max(1.0);
        let pad = (sigma * 2.6).ceil();
        let sr = Rect::new(rect.x + sh.dx, rect.y + sh.dy, rect.w, rect.h);
        let rx0 = sr.x * s;
        let ry0 = sr.y * s;
        let rw = sr.w * s;
        let rh = sr.h * s;
        let rr = (radius * s).min(rw * 0.5).min(rh * 0.5);
        let cx = rx0 + rw * 0.5;
        let cy = ry0 + rh * 0.5;
        let bx = rw * 0.5 - rr;
        let by = rh * 0.5 - rr;

        let (cl0, ct0, cl1, ct1) = self.clip();
        let x0 = ((rx0 - pad).floor() as i32).max(cl0);
        let y0 = ((ry0 - pad).floor() as i32).max(ct0);
        let x1 = ((rx0 + rw + pad).ceil() as i32).min(cl1);
        let y1 = ((ry0 + rh + pad).ceil() as i32).min(ct1);

        // Compute guaranteed opaque interior of the caster rect to skip completely occluded shadow pixels!
        let occ_r = (radius * s).min(rect.w * s * 0.5).min(rect.h * s * 0.5);
        let occ_x0 = ((rect.x * s + occ_r + 1.0).ceil() as i32).max(x0);
        let occ_x1 = (((rect.x + rect.w) * s - occ_r - 1.0).floor() as i32).min(x1);
        let occ_y0 = ((rect.y * s + occ_r + 1.0).ceil() as i32).max(y0);
        let occ_y1 = (((rect.y + rect.h) * s - occ_r - 1.0).floor() as i32).min(y1);
        let use_occ = opaque_occluder && occ_x1 > occ_x0 && occ_y1 > occ_y0;

        let inv_sigma = 1.0 / (sigma * 0.72);
        for y in y0..y1 {
            let py = (y as f32 + 0.5 - cy).abs() - by;
            let skip_mid = use_occ && y >= occ_y0 && y < occ_y1;
            if skip_mid {
                for x in x0..occ_x0 {
                    let px = (x as f32 + 0.5 - cx).abs() - bx;
                    let sdf = px.max(0.0).hypot(py.max(0.0)) + px.max(py).min(0.0) - rr;
                    let cov = 1.0 / (1.0 + (sdf * inv_sigma).exp());
                    if cov > 0.004 {
                        self.blend_pixel(x, y, sh.color, cov);
                    }
                }
                for x in occ_x1..x1 {
                    let px = (x as f32 + 0.5 - cx).abs() - bx;
                    let sdf = px.max(0.0).hypot(py.max(0.0)) + px.max(py).min(0.0) - rr;
                    let cov = 1.0 / (1.0 + (sdf * inv_sigma).exp());
                    if cov > 0.004 {
                        self.blend_pixel(x, y, sh.color, cov);
                    }
                }
            } else {
                for x in x0..x1 {
                    let px = (x as f32 + 0.5 - cx).abs() - bx;
                    let sdf = px.max(0.0).hypot(py.max(0.0)) + px.max(py).min(0.0) - rr;
                    let cov = 1.0 / (1.0 + (sdf * inv_sigma).exp());
                    if cov > 0.004 {
                        self.blend_pixel(x, y, sh.color, cov);
                    }
                }
            }
        }
    }

    fn draw_rect(
        &mut self,
        rect: Rect,
        radius: f32,
        fill: Option<&Fill>,
        stroke: Option<&Stroke>,
        shadow: Option<Shadow>,
    ) {
        let opaque_fill = matches!(fill, Some(Fill::Solid(c)) if c.a == 255);
        if let Some(sh) = shadow {
            self.draw_rounded_rect_shadow(rect, radius, sh, opaque_fill);
        }
        let s = self.scale;
        let rx0 = rect.x * s;
        let ry0 = rect.y * s;
        let rw = rect.w * s;
        let rh = rect.h * s;
        if rw <= 0.0 || rh <= 0.0 {
            return;
        }
        let rr = (radius * s).min(rw * 0.5).min(rh * 0.5).max(0.0);
        let cx = rx0 + rw * 0.5;
        let cy = ry0 + rh * 0.5;
        let bx = rw * 0.5 - rr;
        let by = rh * 0.5 - rr;
        let sw = stroke.map_or(0.0, |st| st.width * s);

        let (cl0, ct0, cl1, ct1) = self.clip();
        let expand = (sw * 0.5 + 1.5).ceil();
        let x0 = ((rx0 - expand).floor() as i32).max(cl0);
        let y0 = ((ry0 - expand).floor() as i32).max(ct0);
        let x1 = ((rx0 + rw + expand).ceil() as i32).min(cl1);
        let y1 = ((ry0 + rh + expand).ceil() as i32).min(ct1);

        // Fast-path interior horizontal span bounds for opaque solid fills (zero SDF/hypot math!)
        let margin_in = sw + 1.5;
        let fast_col = if self.rounded_clip.is_none() {
            match fill {
                Some(Fill::Solid(c)) if c.a == 255 => Some(*c),
                _ => None,
            }
        } else {
            None
        };
        let in_x0 = ((rx0 + rr.max(margin_in)).ceil() as i32).max(x0);
        let in_x1 = ((rx0 + rw - rr.max(margin_in)).floor() as i32).min(x1);
        let in_y0 = ((ry0 + rr.max(margin_in)).ceil() as i32).max(y0);
        let in_y1 = ((ry0 + rh - rr.max(margin_in)).floor() as i32).min(y1);
        let can_fast_fill = fast_col.is_some() && in_x1 > in_x0 && in_y1 > in_y0;

        let inv_s = 1.0 / s;
        for y in y0..y1 {
            let py = (y as f32 + 0.5 - cy).abs() - by;
            let y_pt = (y as f32 + 0.5) * inv_s;
            if can_fast_fill && y >= in_y0 && y < in_y1 {
                let c = fast_col.unwrap();
                // Left edge strip (AA border + stroke)
                for x in x0..in_x0 {
                    let px = (x as f32 + 0.5 - cx).abs() - bx;
                    let sdf = px.max(0.0).hypot(py.max(0.0)) + px.max(py).min(0.0) - rr;
                    let cov = (0.5 - sdf).clamp(0.0, 1.0);
                    if cov > 0.002 {
                        self.blend_pixel(x, y, c, cov);
                    }
                    if let Some(st) = stroke {
                        let half = sw * 0.5;
                        let dist = (sdf + half).abs() - half;
                        let scov = (0.5 - dist).clamp(0.0, 1.0);
                        if scov > 0.002 {
                            self.blend_pixel(x, y, st.color, scov);
                        }
                    }
                }
                // Tight opaque interior memcpy-like span!
                let row_start = (y as usize * self.w + in_x0 as usize) * 4;
                let row_end = (y as usize * self.w + in_x1 as usize) * 4;
                for px in self.pixels[row_start..row_end].as_chunks_mut::<4>().0 {
                    px[0] = c.r;
                    px[1] = c.g;
                    px[2] = c.b;
                    px[3] = 255;
                }
                // Right edge strip
                for x in in_x1..x1 {
                    let px = (x as f32 + 0.5 - cx).abs() - bx;
                    let sdf = px.max(0.0).hypot(py.max(0.0)) + px.max(py).min(0.0) - rr;
                    let cov = (0.5 - sdf).clamp(0.0, 1.0);
                    if cov > 0.002 {
                        self.blend_pixel(x, y, c, cov);
                    }
                    if let Some(st) = stroke {
                        let half = sw * 0.5;
                        let dist = (sdf + half).abs() - half;
                        let scov = (0.5 - dist).clamp(0.0, 1.0);
                        if scov > 0.002 {
                            self.blend_pixel(x, y, st.color, scov);
                        }
                    }
                }
                continue;
            }
            for x in x0..x1 {
                let px = (x as f32 + 0.5 - cx).abs() - bx;
                let sdf = px.max(0.0).hypot(py.max(0.0)) + px.max(py).min(0.0) - rr;
                if let Some(f) = fill {
                    let cov = (0.5 - sdf).clamp(0.0, 1.0);
                    if cov > 0.002 {
                        let col = Self::eval_fill(f, (x as f32 + 0.5) * inv_s, y_pt);
                        self.blend_pixel(x, y, col, cov);
                    }
                }
                if let Some(st) = stroke {
                    // Inner-centered border stroke
                    let half = sw * 0.5;
                    let dist = (sdf + half).abs() - half;
                    let cov = (0.5 - dist).clamp(0.0, 1.0);
                    if cov > 0.002 {
                        self.blend_pixel(x, y, st.color, cov);
                    }
                }
            }
        }
    }

    fn draw_circle(
        &mut self,
        cx_pt: f32,
        cy_pt: f32,
        r_pt: f32,
        fill: Option<&Fill>,
        stroke: Option<&Stroke>,
        shadow: Option<Shadow>,
    ) {
        if let Some(sh) = shadow {
            let rect = Rect::new(cx_pt - r_pt, cy_pt - r_pt, r_pt * 2.0, r_pt * 2.0);
            self.draw_rounded_rect_shadow(rect, r_pt, sh, false);
        }
        let s = self.scale;
        let cx = cx_pt * s;
        let cy = cy_pt * s;
        let r = r_pt * s;
        let sw = stroke.map_or(0.0, |st| st.width * s);
        let pad = (r + sw * 0.5 + 1.5).ceil();
        let (cl0, ct0, cl1, ct1) = self.clip();
        let x0 = ((cx - pad).floor() as i32).max(cl0);
        let y0 = ((cy - pad).floor() as i32).max(ct0);
        let x1 = ((cx + pad).ceil() as i32).min(cl1);
        let y1 = ((cy + pad).ceil() as i32).min(ct1);
        let inv_s = 1.0 / s;

        for y in y0..y1 {
            let dy = y as f32 + 0.5 - cy;
            let y_pt = (y as f32 + 0.5) * inv_s;
            for x in x0..x1 {
                let dx = x as f32 + 0.5 - cx;
                let sdf = dx.hypot(dy) - r;
                if let Some(f) = fill {
                    let cov = (0.5 - sdf).clamp(0.0, 1.0);
                    if cov > 0.002 {
                        let col = Self::eval_fill(f, (x as f32 + 0.5) * inv_s, y_pt);
                        self.blend_pixel(x, y, col, cov);
                    }
                }
                if let Some(st) = stroke {
                    let dist = sdf.abs() - sw * 0.5;
                    let cov = (0.5 - dist).clamp(0.0, 1.0);
                    if cov > 0.002 {
                        self.blend_pixel(x, y, st.color, cov);
                    }
                }
            }
        }
    }

    fn draw_line(&mut self, x1_pt: f32, y1_pt: f32, x2_pt: f32, y2_pt: f32, stroke: &Stroke) {
        if let Some(dash) = &stroke.dash
            && dash.len() >= 2
        {
            let dx = x2_pt - x1_pt;
            let dy = y2_pt - y1_pt;
            let len = dx.hypot(dy);
            if len < 1e-4 {
                return;
            }
            let ux = dx / len;
            let uy = dy / len;
            let mut pos = 0.0_f32;
            let mut draw_on = true;
            let mut di = 0usize;
            let solid = Stroke::solid(stroke.color, stroke.width);
            while pos < len {
                let seg = dash[di % dash.len()].max(0.5);
                let next = (pos + seg).min(len);
                if draw_on {
                    self.draw_solid_segment(
                        x1_pt + ux * pos,
                        y1_pt + uy * pos,
                        x1_pt + ux * next,
                        y1_pt + uy * next,
                        &solid,
                    );
                }
                pos = next;
                draw_on = !draw_on;
                di += 1;
            }
            return;
        }
        self.draw_solid_segment(x1_pt, y1_pt, x2_pt, y2_pt, stroke);
    }

    fn draw_solid_segment(&mut self, x1_pt: f32, y1_pt: f32, x2_pt: f32, y2_pt: f32, stroke: &Stroke) {
        let s = self.scale;
        let ax = x1_pt * s;
        let ay = y1_pt * s;
        let bx = x2_pt * s;
        let by = y2_pt * s;
        let half_w = (stroke.width * s * 0.5).max(0.35);
        let pad = (half_w + 1.5).ceil();

        let (cl0, ct0, cl1, ct1) = self.clip();
        let x0 = ((ax.min(bx) - pad).floor() as i32).max(cl0);
        let y0 = ((ay.min(by) - pad).floor() as i32).max(ct0);
        let x1 = ((ax.max(bx) + pad).ceil() as i32).min(cl1);
        let y1 = ((ay.max(by) + pad).ceil() as i32).min(ct1);

        let abx = bx - ax;
        let aby = by - ay;
        let ab_len2 = (abx * abx + aby * aby).max(1e-6);

        for y in y0..y1 {
            let py = y as f32 + 0.5 - ay;
            for x in x0..x1 {
                let px = x as f32 + 0.5 - ax;
                let t = ((px * abx + py * aby) / ab_len2).clamp(0.0, 1.0);
                let dx = px - abx * t;
                let dy = py - aby * t;
                let dist = dx.hypot(dy) - half_w;
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.002 {
                    self.blend_pixel(x, y, stroke.color, cov);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_arc_wedge(
        &mut self,
        cx_pt: f32,
        cy_pt: f32,
        r_outer_pt: f32,
        r_inner_pt: f32,
        start_rad: f32,
        end_rad: f32,
        fill: &Fill,
        stroke: Option<&Stroke>,
    ) {
        let s = self.scale;
        let cx = cx_pt * s;
        let cy = cy_pt * s;
        let ro = r_outer_pt * s;
        let ri = r_inner_pt * s;
        let sweep = (end_rad - start_rad).clamp(0.0, 2.0 * PI);
        let full = sweep >= 2.0 * PI - 1e-3;
        let pad = (ro + 2.0).ceil();

        let (cl0, ct0, cl1, ct1) = self.clip();
        let x0 = ((cx - pad).floor() as i32).max(cl0);
        let y0 = ((cy - pad).floor() as i32).max(ct0);
        let x1 = ((cx + pad).ceil() as i32).min(cl1);
        let y1 = ((cy + pad).ceil() as i32).min(ct1);
        let inv_s = 1.0 / s;

        let (s_sin, s_cos) = start_rad.sin_cos();
        let (e_sin, e_cos) = end_rad.sin_cos();

        for y in y0..y1 {
            let dy = y as f32 + 0.5 - cy;
            let y_pt = (y as f32 + 0.5) * inv_s;
            for x in x0..x1 {
                let dx = x as f32 + 0.5 - cx;
                let r = dx.hypot(dy);
                let d_out = r - ro;
                let d_in = if ri > 0.5 { ri - r } else { -1000.0 };
                let radial_sdf = d_out.max(d_in);
                if radial_sdf > 1.0 {
                    continue;
                }
                let cov = if full {
                    (0.5 - radial_sdf).clamp(0.0, 1.0)
                } else {
                    let mut ang = dy.atan2(dx) - start_rad;
                    while ang < 0.0 {
                        ang += 2.0 * PI;
                    }
                    while ang >= 2.0 * PI {
                        ang -= 2.0 * PI;
                    }
                    // Signed perpendicular distance to start & end radial rays for crisp AA wedge edges!
                    let d_start = -dx * s_sin + dy * s_cos; // > 0 inside start ray
                    let d_end = dx * e_sin - dy * e_cos; // > 0 inside end ray
                    let inside_ang = ang <= sweep;
                    let edge_dist = if sweep <= PI {
                        d_start.min(d_end)
                    } else if inside_ang {
                        d_start.max(d_end).abs().min(if ang < 0.25 { d_start.abs() } else { 10.0 })
                    } else {
                        -d_start.abs().min(d_end.abs())
                    };
                    let ang_sdf = if inside_ang {
                        -edge_dist.abs()
                    } else {
                        edge_dist.abs()
                    };
                    let sdf = radial_sdf.max(ang_sdf);
                    (0.5 - sdf).clamp(0.0, 1.0)
                };
                if cov > 0.002 {
                    let col = Self::eval_fill(fill, (x as f32 + 0.5) * inv_s, y_pt);
                    self.blend_pixel(x, y, col, cov);
                }
            }
        }

        if let Some(st) = stroke
            && !full
        {
            // Clean separator lines along wedge rays
            let sx0 = cx_pt + r_inner_pt * s_cos;
            let sy0 = cy_pt + r_inner_pt * s_sin;
            let sx1 = cx_pt + r_outer_pt * s_cos;
            let sy1 = cy_pt + r_outer_pt * s_sin;
            self.draw_solid_segment(sx0, sy0, sx1, sy1, st);
        }
    }

    fn fill_polygon(&mut self, pts: &[Point], fill: &Fill) {
        if pts.len() < 3 {
            return;
        }
        let s = self.scale;
        let scaled: Vec<(f32, f32)> = pts.iter().map(|p| (p.x * s, p.y * s)).collect();
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for &(x, y) in &scaled {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
        let (cl0, ct0, cl1, ct1) = self.clip();
        let bx0 = (min_x.floor() as i32).max(cl0);
        let by0 = (min_y.floor() as i32).max(ct0);
        let bx1 = (max_x.ceil() as i32).min(cl1);
        let by1 = (max_y.ceil() as i32).min(ct1);
        if bx1 <= bx0 || by1 <= by0 {
            return;
        }
        let bw = (bx1 - bx0) as usize;
        let bh = (by1 - by0) as usize;
        let mut edges = Vec::with_capacity(scaled.len());
        for i in 0..scaled.len() {
            let (x0, y0) = scaled[i];
            let (x1, y1) = scaled[(i + 1) % scaled.len()];
            edges.push((x0 - bx0 as f32, y0 - by0 as f32, x1 - bx0 as f32, y1 - by0 as f32));
        }
        let mask = rasterize_edges_aa(&edges, bw, bh);
        let inv_s = 1.0 / s;
        for y in 0..bh {
            let py = by0 + y as i32;
            let y_pt = (py as f32 + 0.5) * inv_s;
            for x in 0..bw {
                let a = mask[y * bw + x];
                if a > 0 {
                    let px = bx0 + x as i32;
                    let col = Self::eval_fill(fill, (px as f32 + 0.5) * inv_s, y_pt);
                    self.blend_pixel(px, py, col, a as f32 / 255.0);
                }
            }
        }
    }

    fn draw_text_box(&mut self, tb: &TextBoxCmd, fonts: &FontRegistry) {
        for line in &tb.lines {
            for span in &line.spans {
                let mut cursor_x = span.x;
                let mut prev_char: Option<char> = None;
                let mut prev_glyph: Option<(FontSlot, GlyphId)> = None;

                for ch in span.text.chars() {
                    if let Some(pc) = prev_char {
                        cursor_x += kerndeck_font::wrap::cjk_latin_gap(pc, ch, span.style.size_pt);
                    }
                    if let Some(g) = fonts.resolve_glyph(
                        ch,
                        span.style.family,
                        span.style.weight,
                        span.style.italic,
                        span.style.size_pt,
                    ) {
                        if let Some((pslot, pgid)) = prev_glyph
                            && pslot == g.slot
                        {
                            cursor_x +=
                                fonts.kerning_pt(pslot, pgid, g.glyph_id, span.style.size_pt);
                        }
                        if !ch.is_whitespace() {
                            self.draw_glyph(
                                fonts,
                                g.slot,
                                g.glyph_id,
                                g.units_per_em,
                                span.style.size_pt,
                                cursor_x,
                                span.y_baseline,
                                span.style.color,
                            );
                        }
                        cursor_x += g.advance_pt + span.style.letter_spacing;
                        prev_glyph = Some((g.slot, g.glyph_id));
                    } else {
                        cursor_x += fonts.char_advance(
                            ch,
                            span.style.family,
                            span.style.weight,
                            span.style.italic,
                            span.style.size_pt,
                        ) + span.style.letter_spacing;
                        prev_glyph = None;
                    }
                    prev_char = Some(ch);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_glyph(
        &mut self,
        fonts: &FontRegistry,
        slot: FontSlot,
        glyph_id: GlyphId,
        units_per_em: u16,
        size_pt: f32,
        x_pt: f32,
        baseline_y_pt: f32,
        color: Color,
    ) {
        let size_px = size_pt * self.scale;
        let size_key = (size_px * 4.0).round() as u16;
        let cache_key = (slot, glyph_id.0, size_key);

        self.glyph_cache.entry(cache_key).or_insert_with(|| {
            let font_scale = size_px / units_per_em as f32;
            rasterize_ttf_glyph(fonts, slot, glyph_id, font_scale)
        });

        let Some(bmp) = self.glyph_cache.get(&cache_key) else {
            return;
        };
        if bmp.width == 0 || bmp.height == 0 {
            return;
        }
        let gx = (x_pt * self.scale).round() as i32 + bmp.min_x;
        let gy = (baseline_y_pt * self.scale).round() as i32 + bmp.min_y;
        let bw = bmp.width;
        let bh = bmp.height;
        // Borrow alpha slice via raw copy? Better: avoid holding borrow on `self.glyph_cache` while blending.
        // We iterate directly on `self.pixels`!
        let (cl0, ct0, cl1, ct1) = *self
            .clip_stack
            .last()
            .unwrap_or(&(0, 0, self.w as i32, self.h as i32));
        let col_a = color.a as f32 / 255.0;
        let w = self.w;
        for row in 0..bh {
            let py = gy + row as i32;
            if py < ct0 || py >= ct1 {
                continue;
            }
            let alpha_row = &bmp.alpha[row * bw..(row + 1) * bw];
            let pix_row_off = py as usize * w * 4;
            for (col_i, &a) in alpha_row.iter().enumerate() {
                if a == 0 {
                    continue;
                }
                let px = gx + col_i as i32;
                if px < cl0 || px >= cl1 {
                    continue;
                }
                let sa = (a as f32 / 255.0) * col_a;
                let inv = 1.0 - sa;
                let idx = pix_row_off + px as usize * 4;
                self.pixels[idx] =
                    (color.r as f32 * sa + self.pixels[idx] as f32 * inv + 0.5) as u8;
                self.pixels[idx + 1] =
                    (color.g as f32 * sa + self.pixels[idx + 1] as f32 * inv + 0.5) as u8;
                self.pixels[idx + 2] =
                    (color.b as f32 * sa + self.pixels[idx + 2] as f32 * inv + 0.5) as u8;
                self.pixels[idx + 3] = 255;
            }
        }
    }

    fn draw_table(&mut self, tbl: &TableCmd, fonts: &FontRegistry) {
        self.push_clip(tbl.rect);
        if tbl.radius > 0.2 {
            self.set_rounded_clip(tbl.rect, tbl.radius);
        }
        let mut cy = tbl.rect.y;
        for (r_idx, (row, &rh)) in tbl.rows.iter().zip(&tbl.row_heights).enumerate() {
            let mut cx = tbl.rect.x;
            for (cell, &cw) in row.iter().zip(&tbl.col_widths) {
                if let Some(bg) = cell.fill {
                    let cr = Rect::new(cx, cy, cw + 0.3, rh + 0.3);
                    self.draw_rect(cr, 0.0, Some(&Fill::Solid(bg)), None, None);
                }
                self.draw_text_box(&cell.text_box, fonts);
                cx += cw;
            }
            // Horizontal row divider
            if r_idx + 1 < tbl.rows.len() {
                self.draw_solid_segment(
                    tbl.rect.x,
                    cy + rh,
                    tbl.rect.right(),
                    cy + rh,
                    &Stroke::solid(tbl.border_color, tbl.border_width),
                );
            }
            cy += rh;
        }
        // Subtle vertical column separators
        let mut vx = tbl.rect.x;
        for &cw in tbl.col_widths.iter().take(tbl.col_widths.len().saturating_sub(1)) {
            vx += cw;
            self.draw_solid_segment(
                vx,
                tbl.rect.y,
                vx,
                tbl.rect.bottom(),
                &Stroke::solid(tbl.border_color.with_alpha(0.55), tbl.border_width * 0.8),
            );
        }
        self.clear_rounded_clip();
        self.pop_clip();
        // Crisp rounded outer table frame
        self.draw_rect(
            tbl.rect,
            tbl.radius,
            None,
            Some(&Stroke::solid(tbl.border_color, tbl.border_width * 1.15)),
            None,
        );
    }

    fn draw_image(&mut self, img: &ImageCmd) {
        let (dest, (u0, v0, u1, v1)) =
            compute_image_fit(img.rect, img.pixel_w, img.pixel_h, img.fit);
        if dest.w <= 0.5 || dest.h <= 0.5 {
            return;
        }
        if let Some(sh) = img.shadow {
            self.draw_rounded_rect_shadow(dest, img.radius, sh, true);
        }

        if img.format == ImageFormat::Png
            && let Ok(dec) = decode_png_rgba(&img.bytes)
        {
            let sw = dec.width as usize;
            let sh = dec.height as usize;
            if sw > 0 && sh > 0 {
                let s = self.scale;
                let dx0 = dest.x * s;
                let dy0 = dest.y * s;
                let dw = (dest.w * s).max(1.0);
                let dh = (dest.h * s).max(1.0);
                let (cl0, ct0, cl1, ct1) = self.clip();
                let x0 = (dx0.floor() as i32).max(cl0);
                let y0 = (dy0.floor() as i32).max(ct0);
                let x1 = ((dx0 + dw).ceil() as i32).min(cl1);
                let y1 = ((dy0 + dh).ceil() as i32).min(ct1);

                self.push_clip(dest);
                if img.radius > 0.1 {
                    self.set_rounded_clip(dest, img.radius);
                }

                let du = u1 - u0;
                let dv = v1 - v0;
                for y in y0..y1 {
                    let ty = ((y as f32 + 0.5 - dy0) / dh).clamp(0.0, 1.0);
                    let fy = (v0 + ty * dv) * (sh as f32 - 1.0).max(0.0);
                    let iy0 = (fy.floor() as usize).min(sh - 1);
                    let iy1 = (iy0 + 1).min(sh - 1);
                    let wy = fy - iy0 as f32;
                    let row0 = iy0 * sw * 4;
                    let row1 = iy1 * sw * 4;

                    for x in x0..x1 {
                        let tx = ((x as f32 + 0.5 - dx0) / dw).clamp(0.0, 1.0);
                        let fx = (u0 + tx * du) * (sw as f32 - 1.0).max(0.0);
                        let ix0 = (fx.floor() as usize).min(sw - 1);
                        let ix1 = (ix0 + 1).min(sw - 1);
                        let wx = fx - ix0 as f32;

                        let i00 = row0 + ix0 * 4;
                        let i10 = row0 + ix1 * 4;
                        let i01 = row1 + ix0 * 4;
                        let i11 = row1 + ix1 * 4;

                        let bilerp = |ch: usize| -> u8 {
                            let c00 = dec.rgba[i00 + ch] as f32;
                            let c10 = dec.rgba[i10 + ch] as f32;
                            let c01 = dec.rgba[i01 + ch] as f32;
                            let c11 = dec.rgba[i11 + ch] as f32;
                            let top = c00 + (c10 - c00) * wx;
                            let bot = c01 + (c11 - c01) * wx;
                            (top + (bot - top) * wy + 0.5).clamp(0.0, 255.0) as u8
                        };
                        let col = Color::rgba(bilerp(0), bilerp(1), bilerp(2), bilerp(3));
                        self.blend_pixel(x, y, col, 1.0);
                    }
                }
                self.clear_rounded_clip();
                self.pop_clip();
            }
        } else {
            // Clean branded placeholder for JPEG in PNG rasterizer (JPEG embeds losslessly in PDF & PPTX)
            self.draw_rect(
                dest,
                img.radius,
                Some(&Fill::Solid(Color::rgb(226, 232, 240))),
                None,
                None,
            );
        }

        if let Some(st) = &img.border {
            self.draw_rect(dest, img.radius, None, Some(st), None);
        }
    }
}

fn sample_stops(stops: &[(f32, Color)], t: f32) -> Color {
    if stops.is_empty() {
        return Color::WHITE;
    }
    if stops.len() == 1 || t <= stops[0].0 {
        return stops[0].1;
    }
    for w in stops.windows(2) {
        if t <= w[1].0 {
            let span = (w[1].0 - w[0].0).max(1e-5);
            return w[0].1.lerp(w[1].1, (t - w[0].0) / span);
        }
    }
    stops[stops.len() - 1].1
}

/// Flatten a TrueType/OpenType glyph outline into oriented line segments (screen Y-down coordinates).
struct Flattener {
    scale: f32,
    start: (f32, f32),
    cur: (f32, f32),
    edges: Vec<(f32, f32, f32, f32)>,
}

impl Flattener {
    fn new(scale: f32) -> Self {
        Self {
            scale,
            start: (0.0, 0.0),
            cur: (0.0, 0.0),
            edges: Vec::new(),
        }
    }

    fn push_seg(&mut self, x0: f32, y0: f32, x1: f32, y1: f32) {
        if (y1 - y0).abs() > 1e-6 || (x1 - x0).abs() > 1e-6 {
            self.edges.push((x0, y0, x1, y1));
        }
    }
}

impl OutlineBuilder for Flattener {
    fn move_to(&mut self, x: f32, y: f32) {
        let p = (x * self.scale, -y * self.scale);
        self.start = p;
        self.cur = p;
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let p = (x * self.scale, -y * self.scale);
        self.push_seg(self.cur.0, self.cur.1, p.0, p.1);
        self.cur = p;
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let p0 = self.cur;
        let p1 = (x1 * self.scale, -y1 * self.scale);
        let p2 = (x * self.scale, -y * self.scale);
        // Adaptive subdivision based on control point deviation
        let dev = ((p0.0 + p2.0) * 0.5 - p1.0).hypot((p0.1 + p2.1) * 0.5 - p1.1);
        let steps = (dev * 1.5).sqrt().ceil().clamp(2.0, 16.0) as usize;
        let mut prev = p0;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let mt = 1.0 - t;
            let nx = mt * mt * p0.0 + 2.0 * mt * t * p1.0 + t * t * p2.0;
            let ny = mt * mt * p0.1 + 2.0 * mt * t * p1.1 + t * t * p2.1;
            self.push_seg(prev.0, prev.1, nx, ny);
            prev = (nx, ny);
        }
        self.cur = p2;
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let p0 = self.cur;
        let p1 = (x1 * self.scale, -y1 * self.scale);
        let p2 = (x2 * self.scale, -y2 * self.scale);
        let p3 = (x * self.scale, -y * self.scale);
        let d1 = (p1.0 - p0.0).hypot(p1.1 - p0.1);
        let d2 = (p2.0 - p3.0).hypot(p2.1 - p3.1);
        let steps = ((d1 + d2) * 0.8).sqrt().ceil().clamp(3.0, 20.0) as usize;
        let mut prev = p0;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let mt = 1.0 - t;
            let nx = mt * mt * mt * p0.0
                + 3.0 * mt * mt * t * p1.0
                + 3.0 * mt * t * t * p2.0
                + t * t * t * p3.0;
            let ny = mt * mt * mt * p0.1
                + 3.0 * mt * mt * t * p1.1
                + 3.0 * mt * t * t * p2.1
                + t * t * t * p3.1;
            self.push_seg(prev.0, prev.1, nx, ny);
            prev = (nx, ny);
        }
        self.cur = p3;
    }

    fn close(&mut self) {
        self.push_seg(self.cur.0, self.cur.1, self.start.0, self.start.1);
        self.cur = self.start;
    }
}

fn rasterize_ttf_glyph(
    fonts: &FontRegistry,
    slot: FontSlot,
    glyph_id: GlyphId,
    font_scale: f32,
) -> GlyphBitmap {
    let mut flat = Flattener::new(font_scale);
    let Some(_) = fonts.outline_glyph(slot, glyph_id, &mut flat) else {
        return GlyphBitmap {
            min_x: 0,
            min_y: 0,
            width: 0,
            height: 0,
            alpha: Vec::new(),
        };
    };
    if flat.edges.is_empty() {
        return GlyphBitmap {
            min_x: 0,
            min_y: 0,
            width: 0,
            height: 0,
            alpha: Vec::new(),
        };
    }

    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for &(x0, y0, x1, y1) in &flat.edges {
        min_x = min_x.min(x0).min(x1);
        min_y = min_y.min(y0).min(y1);
        max_x = max_x.max(x0).max(x1);
        max_y = max_y.max(y0).max(y1);
    }

    let ix0 = min_x.floor() as i32 - 1;
    let iy0 = min_y.floor() as i32 - 1;
    let ix1 = max_x.ceil() as i32 + 1;
    let iy1 = max_y.ceil() as i32 + 1;
    let w = (ix1 - ix0).max(1) as usize;
    let h = (iy1 - iy0).max(1) as usize;

    let ox = ix0 as f32;
    let oy = iy0 as f32;
    for e in &mut flat.edges {
        e.0 -= ox;
        e.1 -= oy;
        e.2 -= ox;
        e.3 -= oy;
    }

    let alpha = rasterize_edges_aa(&flat.edges, w, h);
    GlyphBitmap {
        min_x: ix0,
        min_y: iy0,
        width: w,
        height: h,
        alpha,
    }
}

/// Exact analytical signed-area scanline coverage rasterizer (non-zero winding rule, crisp subpixel AA).
fn rasterize_edges_aa(edges: &[(f32, f32, f32, f32)], w: usize, h: usize) -> Vec<u8> {
    let mut accum = vec![0.0_f32; (w + 1) * h];

    for &(mut x0, mut y0, mut x1, mut y1) in edges {
        if (y1 - y0).abs() < 1e-6 {
            continue;
        }
        let dir = if y1 > y0 {
            1.0_f32
        } else {
            std::mem::swap(&mut x0, &mut x1);
            std::mem::swap(&mut y0, &mut y1);
            -1.0_f32
        };

        let y_start = (y0.floor() as i32).max(0);
        let y_end = (y1.ceil() as i32).min(h as i32);
        let dx_dy = (x1 - x0) / (y1 - y0);

        for row in y_start..y_end {
            let ry0 = (row as f32).max(y0);
            let ry1 = ((row + 1) as f32).min(y1);
            let dy = ry1 - ry0;
            if dy <= 1e-6 {
                continue;
            }
            let sy0 = x0 + (ry0 - y0) * dx_dy;
            let sy1 = x0 + (ry1 - y0) * dx_dy;
            let row_off = row as usize * (w + 1);

            let (lx, rx) = if sy0 <= sy1 { (sy0, sy1) } else { (sy1, sy0) };
            let px0 = lx.floor() as i32;
            let px1 = rx.floor() as i32;

            if px0 == px1 {
                let mid_x = (lx + rx) * 0.5;
                if px0 >= 0 && (px0 as usize) < w {
                    let frac = (px0 as f32 + 1.0 - mid_x).clamp(0.0, 1.0);
                    accum[row_off + px0 as usize] += dir * dy * frac;
                    accum[row_off + px0 as usize + 1] += dir * dy * (1.0 - frac);
                } else if px0 < 0 {
                    accum[row_off] += dir * dy;
                }
            } else {
                // Span across multiple pixels horizontally
                let span_x = (rx - lx).max(1e-6);
                let mut cur_x = lx;
                for px in px0..=px1 {
                    let next_x = ((px + 1) as f32).min(rx);
                    let seg_dx = next_x - cur_x;
                    if seg_dx > 1e-6 {
                        let sub_dy = dy * (seg_dx / span_x);
                        let mid = (cur_x + next_x) * 0.5;
                        if px >= 0 && (px as usize) < w {
                            let frac = (px as f32 + 1.0 - mid).clamp(0.0, 1.0);
                            accum[row_off + px as usize] += dir * sub_dy * frac;
                            accum[row_off + px as usize + 1] += dir * sub_dy * (1.0 - frac);
                        } else if px < 0 {
                            accum[row_off] += dir * sub_dy;
                        }
                    }
                    cur_x = next_x;
                }
            }
        }
    }

    let mut out = vec![0u8; w * h];
    for row in 0..h {
        let mut coverage = 0.0_f32;
        let row_off = row * (w + 1);
        let out_off = row * w;
        for col in 0..w {
            coverage += accum[row_off + col];
            let a = coverage.abs().clamp(0.0, 1.0);
            out[out_off + col] = (a * 255.0 + 0.5) as u8;
        }
    }
    out
}

/// Rasterize an entire `PageScene` into `(width_px, height_px, rgba8_bytes)`.
pub fn render_page_to_rgba(page: &PageScene, fonts: &FontRegistry, scale: f32) -> (u32, u32, Vec<u8>) {
    let w = (page.size.w * scale).round().max(1.0) as usize;
    let h = (page.size.h * scale).round().max(1.0) as usize;
    let mut canvas = Canvas::new(w, h, scale);
    canvas.fill_background(&page.background);

    for cmd in &page.commands {
        match cmd {
            DrawCmd::Rect { rect, radius, fill, stroke, shadow } => {
                canvas.draw_rect(*rect, *radius, fill.as_ref(), stroke.as_ref(), *shadow);
            }
            DrawCmd::Shape { rect, kind, fill, stroke, shadow } => {
                if let Some(sh) = shadow {
                    canvas.draw_rounded_rect_shadow(*rect, 6.0, *sh, false);
                }
                match kind {
                    ShapeKind::Diamond => {
                        let cx = rect.x + rect.w * 0.5;
                        let cy = rect.y + rect.h * 0.5;
                        let pts = [
                            Point::new(cx, rect.y),
                            Point::new(rect.right(), cy),
                            Point::new(cx, rect.bottom()),
                            Point::new(rect.x, cy),
                        ];
                        if let Some(f) = fill {
                            canvas.fill_polygon(&pts, f);
                        }
                        if let Some(st) = stroke {
                            for i in 0..4 {
                                let a = pts[i];
                                let b = pts[(i + 1) % 4];
                                canvas.draw_line(a.x, a.y, b.x, b.y, st);
                            }
                        }
                    }
                    ShapeKind::Cylinder => {
                        let rx = rect.w * 0.5;
                        let ry = (rect.h * 0.15).clamp(4.0, 11.0);
                        let cx = rect.x + rx;
                        let top_y = rect.y + ry;
                        let bot_y = rect.bottom() - ry;
                        let mut outline = Vec::with_capacity(42);
                        for i in 0..=16 {
                            let a = std::f32::consts::PI + std::f32::consts::PI * (i as f32 / 16.0);
                            outline.push(Point::new(cx + rx * a.cos(), top_y + ry * a.sin()));
                        }
                        for i in 0..=16 {
                            let a = std::f32::consts::PI * (i as f32 / 16.0);
                            outline.push(Point::new(cx + rx * a.cos(), bot_y + ry * a.sin()));
                        }
                        if let Some(f) = fill {
                            canvas.fill_polygon(&outline, f);
                        }
                        if let Some(st) = stroke {
                            for pair in outline.windows(2) {
                                canvas.draw_line(pair[0].x, pair[0].y, pair[1].x, pair[1].y, st);
                            }
                            if let (Some(last), Some(first)) = (outline.last(), outline.first()) {
                                canvas.draw_line(last.x, last.y, first.x, first.y, st);
                            }
                            // Front rim of top ellipse lid
                            let mut rim = Vec::with_capacity(17);
                            for i in 0..=16 {
                                let a = std::f32::consts::PI * (i as f32 / 16.0);
                                rim.push(Point::new(cx + rx * a.cos(), top_y + ry * a.sin()));
                            }
                            for pair in rim.windows(2) {
                                canvas.draw_line(pair[0].x, pair[0].y, pair[1].x, pair[1].y, st);
                            }
                        }
                    }
                }
            }
            DrawCmd::Line { x1, y1, x2, y2, stroke } => {
                canvas.draw_line(*x1, *y1, *x2, *y2, stroke);
            }
            DrawCmd::Polyline { points, stroke, fill, closed } => {
                if let Some(f) = fill
                    && points.len() >= 3
                {
                    canvas.fill_polygon(points, f);
                }
                if let Some(st) = stroke
                    && points.len() >= 2
                {
                    for pair in points.windows(2) {
                        canvas.draw_line(pair[0].x, pair[0].y, pair[1].x, pair[1].y, st);
                    }
                    if *closed && points.len() >= 3 {
                        let last = points[points.len() - 1];
                        let first = points[0];
                        canvas.draw_line(last.x, last.y, first.x, first.y, st);
                    }
                }
            }
            DrawCmd::Circle { cx, cy, r, fill, stroke, shadow } => {
                canvas.draw_circle(*cx, *cy, *r, fill.as_ref(), stroke.as_ref(), *shadow);
            }
            DrawCmd::ArcWedge { cx, cy, r_outer, r_inner, start_rad, end_rad, fill, stroke } => {
                canvas.draw_arc_wedge(
                    *cx,
                    *cy,
                    *r_outer,
                    *r_inner,
                    *start_rad,
                    *end_rad,
                    fill,
                    stroke.as_ref(),
                );
            }
            DrawCmd::Path { ops, fill, stroke } => {
                let pts = flatten_path_ops(ops);
                if let Some(f) = fill
                    && pts.len() >= 3
                {
                    canvas.fill_polygon(&pts, f);
                }
                if let Some(st) = stroke
                    && pts.len() >= 2
                {
                    for pair in pts.windows(2) {
                        canvas.draw_line(pair[0].x, pair[0].y, pair[1].x, pair[1].y, st);
                    }
                }
            }
            DrawCmd::TextBox(tb) => canvas.draw_text_box(tb, fonts),
            DrawCmd::Table(tbl) => canvas.draw_table(tbl, fonts),
            DrawCmd::Image(img) => canvas.draw_image(img),
            DrawCmd::PushClip(r) => canvas.push_clip(*r),
            DrawCmd::PopClip => canvas.pop_clip(),
            DrawCmd::GroupStart { .. } | DrawCmd::GroupEnd => {}
        }
    }

    (w as u32, h as u32, canvas.pixels)
}

fn flatten_path_ops(ops: &[PathOp]) -> Vec<Point> {
    let mut pts = Vec::new();
    let mut cur = Point::default();
    let mut start = Point::default();
    for op in ops {
        match *op {
            PathOp::MoveTo(p) => {
                cur = p;
                start = p;
                pts.push(p);
            }
            PathOp::LineTo(p) => {
                cur = p;
                pts.push(p);
            }
            PathOp::QuadTo(p1, p2) => {
                for i in 1..=8 {
                    let t = i as f32 / 8.0;
                    let mt = 1.0 - t;
                    pts.push(Point::new(
                        mt * mt * cur.x + 2.0 * mt * t * p1.x + t * t * p2.x,
                        mt * mt * cur.y + 2.0 * mt * t * p1.y + t * t * p2.y,
                    ));
                }
                cur = p2;
            }
            PathOp::CubicTo(p1, p2, p3) => {
                for i in 1..=12 {
                    let t = i as f32 / 12.0;
                    let mt = 1.0 - t;
                    pts.push(Point::new(
                        mt * mt * mt * cur.x
                            + 3.0 * mt * mt * t * p1.x
                            + 3.0 * mt * t * t * p2.x
                            + t * t * t * p3.x,
                        mt * mt * mt * cur.y
                            + 3.0 * mt * mt * t * p1.y
                            + 3.0 * mt * t * t * p2.y
                            + t * t * t * p3.y,
                    ));
                }
                cur = p3;
            }
            PathOp::Close => {
                pts.push(start);
                cur = start;
            }
        }
    }
    pts
}
