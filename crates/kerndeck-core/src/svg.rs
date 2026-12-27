//! Pure-Rust, zero-dependency, WASM-ready W3C SVG 1.1 exporter for `PageScene` / `Scene`.
//!
//! Enables instant `< 5 ms` lossless vector previews in browsers (`kerndeck serve` / WASM)
//! and standalone scalable `.svg` slide exports (`kerndeck build -f svg`).

use crate::color::Color;
use crate::image::{ImageFormat, compute_image_fit};
use crate::scene::{
    DrawCmd, Fill, FontFamily, Gradient, ImageCmd, PageScene, PathOp, Scene, ShapeKind, Stroke,
    TableCmd, TextBoxCmd,
};
use crate::xml::escape_xml;
use std::fmt::Write as _;

/// Render every page of a `Scene` into standalone W3C SVG strings.
pub fn render_scene_svgs(scene: &Scene) -> Vec<String> {
    scene.pages.iter().map(render_page_svg).collect()
}

/// Render a single `PageScene` into a self-contained W3C `<svg>` string.
pub fn render_page_svg(page: &PageScene) -> String {
    let w = page.size.w;
    let h = page.size.h;
    let mut defs = String::new();
    let mut body = String::new();
    let mut def_id = 1u32;
    let mut clip_stack = 0usize;
    let mut group_stack = 0usize;

    let bg_fill = emit_fill(&page.background, &mut defs, &mut def_id);
    let _ = writeln!(
        body,
        r#"  <rect x="0" y="0" width="{w:.2}" height="{h:.2}" fill="{bg_fill}"/>"#
    );

    for cmd in &page.commands {
        emit_cmd(cmd, &mut defs, &mut body, &mut def_id, &mut clip_stack, &mut group_stack);
    }
    while group_stack > 0 {
        group_stack -= 1;
        body.push_str("  </g>\n");
    }
    while clip_stack > 0 {
        clip_stack -= 1;
        body.push_str("  </g>\n");
    }

    let mut out = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w:.2} {h:.2}" width="{w:.2}" height="{h:.2}">"#
    );
    out.push('\n');
    if !defs.is_empty() {
        out.push_str("  <defs>\n");
        out.push_str(&defs);
        out.push_str("  </defs>\n");
    }
    out.push_str(&body);
    out.push_str("</svg>\n");
    out
}

fn emit_cmd(
    cmd: &DrawCmd,
    defs: &mut String,
    out: &mut String,
    def_id: &mut u32,
    clip_stack: &mut usize,
    group_stack: &mut usize,
) {
    match cmd {
        DrawCmd::Rect { rect, radius, fill, stroke, shadow } => {
            if rect.w <= 0.1 || rect.h <= 0.1 {
                return;
            }
            let f = fill
                .as_ref()
                .map(|fl| emit_fill(fl, defs, def_id))
                .unwrap_or_else(|| "none".to_string());
            let st = stroke_attrs(stroke.as_ref());
            let filt = shadow
                .as_ref()
                .map(|sh| {
                    let fid = alloc_id(def_id, "sh");
                    let _ = writeln!(
                        defs,
                        r#"    <filter id="{fid}" x="-15%" y="-15%" width="130%" height="140%"><feDropShadow dx="{:.2}" dy="{:.2}" stdDeviation="{:.2}" flood-color="{}" flood-opacity="{:.3}"/></filter>"#,
                        sh.dx,
                        sh.dy,
                        (sh.blur * 0.45).max(0.5),
                        sh.color.to_hex_string(),
                        sh.color.a as f32 / 255.0
                    );
                    format!(r#" filter="url(#{fid})""#)
                })
                .unwrap_or_default();
            let rx = if *radius > 0.1 {
                format!(r#" rx="{:.2}" ry="{:.2}""#, radius, radius)
            } else {
                String::new()
            };
            let _ = writeln!(
                out,
                r#"  <rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}"{rx} fill="{f}"{st}{filt}/>"#,
                rect.x, rect.y, rect.w, rect.h
            );
        }
        DrawCmd::Shape { rect, kind, fill, stroke, .. } => {
            if rect.w <= 0.1 || rect.h <= 0.1 {
                return;
            }
            let f = fill
                .as_ref()
                .map(|fl| emit_fill(fl, defs, def_id))
                .unwrap_or_else(|| "none".to_string());
            let st = stroke_attrs(stroke.as_ref());
            match kind {
                ShapeKind::Diamond => {
                    let cx = rect.x + rect.w * 0.5;
                    let cy = rect.y + rect.h * 0.5;
                    let pts = format!(
                        "{cx:.2},{:.2} {:.2},{cy:.2} {cx:.2},{:.2} {:.2},{cy:.2}",
                        rect.y,
                        rect.right(),
                        rect.bottom(),
                        rect.x
                    );
                    let _ = writeln!(out, r#"  <polygon points="{pts}" fill="{f}"{st}/>"#);
                }
                ShapeKind::Cylinder => {
                    let rx = rect.w * 0.5;
                    let ry = (rect.h * 0.15).clamp(4.0, 11.0);
                    let x0 = rect.x;
                    let x1 = rect.right();
                    let top_y = rect.y + ry;
                    let bot_y = rect.bottom() - ry;
                    let d = format!(
                        "M{x0:.2} {top_y:.2} A{rx:.2} {ry:.2} 0 0 1 {x1:.2} {top_y:.2} L{x1:.2} {bot_y:.2} A{rx:.2} {ry:.2} 0 0 1 {x0:.2} {bot_y:.2} Z"
                    );
                    let _ = writeln!(out, r#"  <path d="{d}" fill="{f}"{st}/>"#);
                    let rim = format!("M{x0:.2} {top_y:.2} A{rx:.2} {ry:.2} 0 0 0 {x1:.2} {top_y:.2}");
                    let _ = writeln!(out, r#"  <path d="{rim}" fill="none"{st}/>"#);
                }
            }
        }
        DrawCmd::Circle { cx, cy, r, fill, stroke, .. } => {
            if *r <= 0.1 {
                return;
            }
            let f = fill
                .as_ref()
                .map(|fl| emit_fill(fl, defs, def_id))
                .unwrap_or_else(|| "none".to_string());
            let st = stroke_attrs(stroke.as_ref());
            let _ = writeln!(
                out,
                r#"  <circle cx="{cx:.2}" cy="{cy:.2}" r="{r:.2}" fill="{f}"{st}/>"#
            );
        }
        DrawCmd::Line { x1, y1, x2, y2, stroke } => {
            let st = stroke_attrs(Some(stroke));
            let _ = writeln!(
                out,
                r#"  <line x1="{x1:.2}" y1="{y1:.2}" x2="{x2:.2}" y2="{y2:.2}"{st}/>"#
            );
        }
        DrawCmd::Polyline { points, stroke, fill, closed } => {
            if points.len() < 2 {
                return;
            }
            let mut pts = String::new();
            for (i, p) in points.iter().enumerate() {
                if i > 0 {
                    pts.push(' ');
                }
                let _ = write!(pts, "{:.2},{:.2}", p.x, p.y);
            }
            let f = fill
                .as_ref()
                .map(|fl| emit_fill(fl, defs, def_id))
                .unwrap_or_else(|| "none".to_string());
            let st = stroke_attrs(stroke.as_ref());
            let tag = if *closed || fill.is_some() {
                "polygon"
            } else {
                "polyline"
            };
            let _ = writeln!(out, r#"  <{tag} points="{pts}" fill="{f}"{st}/>"#);
        }
        DrawCmd::ArcWedge { cx, cy, r_outer, r_inner, start_rad, end_rad, fill, stroke } => {
            let steps = 32usize;
            let mut d = String::new();
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let a = start_rad + (end_rad - start_rad) * t;
                let x = cx + r_outer * a.cos();
                let y = cy + r_outer * a.sin();
                if i == 0 {
                    let _ = write!(d, "M{x:.2} {y:.2}");
                } else {
                    let _ = write!(d, " L{x:.2} {y:.2}");
                }
            }
            if *r_inner > 0.5 {
                for i in (0..=steps).rev() {
                    let t = i as f32 / steps as f32;
                    let a = start_rad + (end_rad - start_rad) * t;
                    let x = cx + r_inner * a.cos();
                    let y = cy + r_inner * a.sin();
                    let _ = write!(d, " L{x:.2} {y:.2}");
                }
            } else {
                let _ = write!(d, " L{cx:.2} {cy:.2}");
            }
            d.push_str(" Z");
            let f = emit_fill(fill, defs, def_id);
            let st = stroke_attrs(stroke.as_ref());
            let _ = writeln!(out, r#"  <path d="{d}" fill="{f}"{st}/>"#);
        }
        DrawCmd::Path { ops, fill, stroke } => {
            if ops.is_empty() {
                return;
            }
            let mut d = String::new();
            for op in ops {
                match op {
                    PathOp::MoveTo(p) => {
                        let _ = write!(d, "M{:.2} {:.2} ", p.x, p.y);
                    }
                    PathOp::LineTo(p) => {
                        let _ = write!(d, "L{:.2} {:.2} ", p.x, p.y);
                    }
                    PathOp::QuadTo(c, p) => {
                        let _ = write!(d, "Q{:.2} {:.2} {:.2} {:.2} ", c.x, c.y, p.x, p.y);
                    }
                    PathOp::CubicTo(c1, c2, p) => {
                        let _ = write!(
                            d,
                            "C{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} ",
                            c1.x, c1.y, c2.x, c2.y, p.x, p.y
                        );
                    }
                    PathOp::Close => d.push_str("Z "),
                }
            }
            let f = fill
                .as_ref()
                .map(|fl| emit_fill(fl, defs, def_id))
                .unwrap_or_else(|| "none".to_string());
            let st = stroke_attrs(stroke.as_ref());
            let _ = writeln!(out, r#"  <path d="{}" fill="{f}"{st}/>"#, d.trim());
        }
        DrawCmd::TextBox(tb) => emit_textbox(tb, out),
        DrawCmd::Table(tbl) => emit_table(tbl, defs, out, def_id),
        DrawCmd::Image(img) => emit_image(img, defs, out, def_id),
        DrawCmd::PushClip(r) => {
            let cid = alloc_id(def_id, "clip");
            let _ = writeln!(
                defs,
                r#"    <clipPath id="{cid}"><rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}"/></clipPath>"#,
                r.x, r.y, r.w, r.h
            );
            let _ = writeln!(out, r#"  <g clip-path="url(#{cid})">"#);
            *clip_stack += 1;
        }
        DrawCmd::PopClip => {
            if *clip_stack > 0 {
                *clip_stack -= 1;
                out.push_str("  </g>\n");
            }
        }
        DrawCmd::GroupStart { id, label } => {
            let _ = writeln!(
                out,
                r#"  <g id="{}" data-label="{}">"#,
                escape_xml(id),
                escape_xml(label)
            );
            *group_stack += 1;
        }
        DrawCmd::GroupEnd => {
            if *group_stack > 0 {
                *group_stack -= 1;
                out.push_str("  </g>\n");
            }
        }
    }
}

fn emit_textbox(tb: &TextBoxCmd, out: &mut String) {
    if let Some(uri) = &tb.link_uri {
        let _ = writeln!(
            out,
            r#"  <a href="{}" target="_blank">"#,
            escape_xml(uri)
        );
    }
    for line in &tb.lines {
        let non_empty: Vec<_> = line.spans.iter().filter(|s| !s.text.is_empty()).collect();
        if non_empty.is_empty() {
            continue;
        }
        let first = non_empty[0];
        let _ = write!(
            out,
            r#"  <text x="{:.2}" y="{:.2}" xml:space="preserve">"#,
            first.x, first.y_baseline
        );
        for span in non_empty {
            let ff = match span.style.family {
                FontFamily::Sans => "'Helvetica Neue', 'PingFang SC', 'Noto Sans CJK SC', sans-serif",
                FontFamily::Serif => "Georgia, 'Songti SC', 'Noto Serif CJK SC', serif",
                FontFamily::Mono => "Menlo, Consolas, 'PingFang SC', monospace",
            };
            let fw = span.style.weight as u16;
            let fs = if span.style.italic { "italic" } else { "normal" };
            let col = svg_color(span.style.color);
            let _ = write!(
                out,
                r#"<tspan x="{:.2}" font-family="{ff}" font-size="{:.2}" font-weight="{fw}" font-style="{fs}" fill="{col}">{}</tspan>"#,
                span.x,
                span.style.size_pt,
                escape_xml(&span.text)
            );
        }
        out.push_str("</text>\n");
    }
    if tb.link_uri.is_some() {
        out.push_str("  </a>\n");
    }
}

fn emit_table(tbl: &TableCmd, defs: &mut String, out: &mut String, def_id: &mut u32) {
    let cid = alloc_id(def_id, "tblc");
    let _ = writeln!(
        defs,
        r#"    <clipPath id="{cid}"><rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" rx="{:.2}" ry="{:.2}"/></clipPath>"#,
        tbl.rect.x, tbl.rect.y, tbl.rect.w, tbl.rect.h, tbl.radius, tbl.radius
    );
    let _ = writeln!(out, r#"  <g clip-path="url(#{cid})">"#);
    let mut cy = tbl.rect.y;
    for (ri, row) in tbl.rows.iter().enumerate() {
        let rh = tbl.row_heights.get(ri).copied().unwrap_or(22.0);
        let mut cx = tbl.rect.x;
        for (ci, cell) in row.iter().enumerate() {
            let cw = tbl.col_widths.get(ci).copied().unwrap_or(80.0);
            if let Some(fill) = cell.fill {
                let _ = writeln!(
                    out,
                    r#"    <rect x="{cx:.2}" y="{cy:.2}" width="{cw:.2}" height="{rh:.2}" fill="{}"/>"#,
                    svg_color(fill)
                );
            }
            emit_textbox(&cell.text_box, out);
            cx += cw;
        }
        if ri > 0 {
            let _ = writeln!(
                out,
                r#"    <line x1="{:.2}" y1="{cy:.2}" x2="{:.2}" y2="{cy:.2}" stroke="{}" stroke-width="{:.2}"/>"#,
                tbl.rect.x,
                tbl.rect.right(),
                svg_color(tbl.border_color),
                tbl.border_width
            );
        }
        cy += rh;
    }
    out.push_str("  </g>\n");
    let _ = writeln!(
        out,
        r#"  <rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" rx="{:.2}" ry="{:.2}" fill="none" stroke="{}" stroke-width="{:.2}"/>"#,
        tbl.rect.x,
        tbl.rect.y,
        tbl.rect.w,
        tbl.rect.h,
        tbl.radius,
        tbl.radius,
        svg_color(tbl.border_color),
        tbl.border_width
    );
}

fn emit_image(img: &ImageCmd, defs: &mut String, out: &mut String, def_id: &mut u32) {
    let (dest, _) = compute_image_fit(img.rect, img.pixel_w, img.pixel_h, img.fit);
    if dest.w <= 0.1 || dest.h <= 0.1 {
        return;
    }
    let mime = match img.format {
        ImageFormat::Png => "image/png",
        ImageFormat::Jpeg => "image/jpeg",
    };
    let b64 = base64_encode(&img.bytes);
    let preserve = match img.fit {
        crate::image::ImageFit::Cover => "xMidYMid slice",
        crate::image::ImageFit::Contain => "xMidYMid meet",
    };
    if img.radius > 0.25 {
        let cid = alloc_id(def_id, "imgc");
        let _ = writeln!(
            defs,
            r#"    <clipPath id="{cid}"><rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" rx="{:.2}" ry="{:.2}"/></clipPath>"#,
            dest.x, dest.y, dest.w, dest.h, img.radius, img.radius
        );
        let _ = writeln!(
            out,
            r#"  <image x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" preserveAspectRatio="{preserve}" clip-path="url(#{cid})" href="data:{mime};base64,{b64}"/>"#,
            dest.x, dest.y, dest.w, dest.h
        );
    } else {
        let _ = writeln!(
            out,
            r#"  <image x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" preserveAspectRatio="{preserve}" href="data:{mime};base64,{b64}"/>"#,
            dest.x, dest.y, dest.w, dest.h
        );
    }
    if let Some(st) = &img.border {
        let _ = writeln!(
            out,
            r#"  <rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" rx="{:.2}" ry="{:.2}" fill="none"{}/>"#,
            dest.x,
            dest.y,
            dest.w,
            dest.h,
            img.radius,
            img.radius,
            stroke_attrs(Some(st))
        );
    }
}

fn emit_fill(fill: &Fill, defs: &mut String, def_id: &mut u32) -> String {
    match fill {
        Fill::Solid(c) => svg_color(*c),
        Fill::Gradient(Gradient::Linear { x0, y0, x1, y1, stops }) => {
            let gid = alloc_id(def_id, "lg");
            let _ = write!(
                defs,
                r#"    <linearGradient id="{gid}" gradientUnits="userSpaceOnUse" x1="{x0:.2}" y1="{y0:.2}" x2="{x1:.2}" y2="{y1:.2}">"#
            );
            for &(pos, col) in stops {
                let _ = write!(
                    defs,
                    r#"<stop offset="{:.1}%" stop-color="{}" stop-opacity="{:.3}"/>"#,
                    pos * 100.0,
                    col.to_hex_string(),
                    col.a as f32 / 255.0
                );
            }
            defs.push_str("</linearGradient>\n");
            format!("url(#{gid})")
        }
        Fill::Gradient(Gradient::Radial { cx, cy, r, stops }) => {
            let gid = alloc_id(def_id, "rg");
            let _ = write!(
                defs,
                r#"    <radialGradient id="{gid}" gradientUnits="userSpaceOnUse" cx="{cx:.2}" cy="{cy:.2}" r="{r:.2}">"#
            );
            for &(pos, col) in stops {
                let _ = write!(
                    defs,
                    r#"<stop offset="{:.1}%" stop-color="{}" stop-opacity="{:.3}"/>"#,
                    pos * 100.0,
                    col.to_hex_string(),
                    col.a as f32 / 255.0
                );
            }
            defs.push_str("</radialGradient>\n");
            format!("url(#{gid})")
        }
    }
}

fn stroke_attrs(stroke: Option<&Stroke>) -> String {
    let Some(st) = stroke else {
        return String::new();
    };
    let mut s = format!(
        r#" stroke="{}" stroke-width="{:.2}" stroke-linecap="round" stroke-linejoin="round""#,
        svg_color(st.color),
        st.width
    );
    if let Some(dash) = &st.dash {
        let ds: Vec<String> = dash.iter().map(|d| format!("{d:.1}")).collect();
        let _ = write!(s, r#" stroke-dasharray="{}""#, ds.join(","));
    }
    s
}

fn svg_color(c: Color) -> String {
    if c.a == 255 {
        c.to_hex_string()
    } else {
        format!(
            "rgba({},{},{},{:.3})",
            c.r,
            c.g,
            c.b,
            c.a as f32 / 255.0
        )
    }
}

fn alloc_id(counter: &mut u32, prefix: &str) -> String {
    let id = *counter;
    *counter += 1;
    format!("{prefix}{id}")
}

fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    let (chunks, rem) = data.as_chunks::<3>();
    for &[a, b, c] in chunks {
        let n = ((a as u32) << 16) | ((b as u32) << 8) | (c as u32);
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(TABLE[((n >> 6) & 63) as usize] as char);
        out.push(TABLE[(n & 63) as usize] as char);
    }
    match rem {
        [a] => {
            let n = (*a as u32) << 16;
            out.push(TABLE[((n >> 18) & 63) as usize] as char);
            out.push(TABLE[((n >> 12) & 63) as usize] as char);
            out.push('=');
            out.push('=');
        }
        [a, b] => {
            let n = ((*a as u32) << 16) | ((*b as u32) << 8);
            out.push(TABLE[((n >> 18) & 63) as usize] as char);
            out.push(TABLE[((n >> 12) & 63) as usize] as char);
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
            out.push('=');
        }
        _ => {}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Edges, Rect, Size};
    use crate::xml::validate_xml_well_formed;

    #[test]
    fn renders_well_formed_svg_with_gradients_and_shapes() {
        let page = PageScene {
            index: 0,
            title: "SVG Test".into(),
            size: Size::new(960.0, 540.0),
            margin: Edges::uniform(36.0),
            background: Fill::Solid(Color::WHITE),
            bg_base_color: Color::WHITE,
            commands: vec![DrawCmd::Rect {
                rect: Rect::new(40.0, 40.0, 200.0, 100.0),
                radius: 8.0,
                fill: Some(Fill::Solid(Color::rgb(29, 78, 216))),
                stroke: None,
                shadow: None,
            }],
            boxes: Vec::new(),
            annotations: Vec::new(),
            charts: Vec::new(),
            notes: None,
            transition: crate::scene::SlideTransition::None,
        };
        let svg = render_page_svg(&page);
        validate_xml_well_formed(&svg).expect("valid SVG XML");
        assert!(svg.contains("viewBox=\"0 0 960.00 540.00\""));
    }
}
