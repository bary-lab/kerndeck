//! Pure-Rust zero-dependency SVG vector importer (`<rect>`, `<circle>`, `<line>`, `<polygon>`,
//! `<polyline>`, `<path d="M/L/H/V/Q/C/Z">`) emitting lossless unified `Scene` `DrawCmd` vectors
//! across PPTX, PDF, PNG, and SVG backends.

use kerndeck_core::{Color, DrawCmd, Fill, PathOp, Point, Rect, Stroke};

/// Parse an SVG XML document and emit scaled, aspect-preserving vector `DrawCmd`s into `commands`.
pub fn emit_svg_vector(commands: &mut Vec<DrawCmd>, svg_xml: &str, dest: Rect) -> bool {
    let (vb_x, vb_y, vb_w, vb_h) = parse_svg_viewbox(svg_xml);
    if vb_w <= 0.0 || vb_h <= 0.0 || dest.w <= 1.0 || dest.h <= 1.0 {
        return false;
    }

    let scale = (dest.w / vb_w).min(dest.h / vb_h);
    let rw = vb_w * scale;
    let rh = vb_h * scale;
    let ox = dest.x + (dest.w - rw) * 0.5 - vb_x * scale;
    let oy = dest.y + (dest.h - rh) * 0.5 - vb_y * scale;

    let tx = |x: f32| ox + x * scale;
    let ty = |y: f32| oy + y * scale;

    let mut emitted = false;
    let mut rest = svg_xml;
    while let Some(lt) = rest.find('<') {
        rest = &rest[lt + 1..];
        let Some(gt) = rest.find('>') else {
            break;
        };
        let tag_body = rest[..gt].trim();
        rest = &rest[gt + 1..];

        if tag_body.is_empty()
            || tag_body.starts_with('/')
            || tag_body.starts_with('!')
            || tag_body.starts_with('?')
        {
            continue;
        }
        let mut parts = tag_body.splitn(2, |c: char| c.is_ascii_whitespace() || c == '/');
        let tag_name = parts.next().unwrap_or("").to_ascii_lowercase();
        let attrs = parts.next().unwrap_or("");

        let opacity = parse_f32_attr(attrs, "opacity").unwrap_or(1.0).clamp(0.0, 1.0);
        let fill = parse_paint_attr(attrs, "fill", true, opacity);
        let stroke = parse_stroke(attrs, scale, opacity);

        match tag_name.as_str() {
            "rect" => {
                let x = parse_f32_attr(attrs, "x").unwrap_or(0.0);
                let y = parse_f32_attr(attrs, "y").unwrap_or(0.0);
                let w = parse_f32_attr(attrs, "width").unwrap_or(0.0);
                let h = parse_f32_attr(attrs, "height").unwrap_or(0.0);
                let rx = parse_f32_attr(attrs, "rx")
                    .or_else(|| parse_f32_attr(attrs, "ry"))
                    .unwrap_or(0.0);
                if w > 0.0 && h > 0.0 {
                    commands.push(DrawCmd::Rect {
                        rect: Rect::new(tx(x), ty(y), w * scale, h * scale),
                        radius: rx * scale,
                        fill,
                        stroke,
                        shadow: None,
                    });
                    emitted = true;
                }
            }
            "circle" => {
                let cx = parse_f32_attr(attrs, "cx").unwrap_or(0.0);
                let cy = parse_f32_attr(attrs, "cy").unwrap_or(0.0);
                let r = parse_f32_attr(attrs, "r").unwrap_or(0.0);
                if r > 0.0 {
                    commands.push(DrawCmd::Circle {
                        cx: tx(cx),
                        cy: ty(cy),
                        r: r * scale,
                        fill,
                        stroke,
                        shadow: None,
                    });
                    emitted = true;
                }
            }
            "line" => {
                let x1 = parse_f32_attr(attrs, "x1").unwrap_or(0.0);
                let y1 = parse_f32_attr(attrs, "y1").unwrap_or(0.0);
                let x2 = parse_f32_attr(attrs, "x2").unwrap_or(0.0);
                let y2 = parse_f32_attr(attrs, "y2").unwrap_or(0.0);
                if let Some(st) = stroke {
                    commands.push(DrawCmd::Line {
                        x1: tx(x1),
                        y1: ty(y1),
                        x2: tx(x2),
                        y2: ty(y2),
                        stroke: st,
                    });
                    emitted = true;
                }
            }
            "polygon" | "polyline" => {
                if let Some(pts_str) = get_attr(attrs, "points") {
                    let nums = parse_num_list(&pts_str);
                    let pts: Vec<Point> = nums
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|&[x, y]| Point::new(tx(x), ty(y)))
                        .collect();
                    if pts.len() >= 2 {
                        let closed = tag_name == "polygon";
                        commands.push(DrawCmd::Polyline {
                            points: pts,
                            stroke,
                            fill: if closed { fill } else { None },
                            closed,
                        });
                        emitted = true;
                    }
                }
            }
            "path" => {
                if let Some(d) = get_attr(attrs, "d") {
                    let ops = parse_svg_path_d(&d, tx, ty);
                    if !ops.is_empty() {
                        commands.push(DrawCmd::Path { ops, fill, stroke });
                        emitted = true;
                    }
                }
            }
            _ => {}
        }
    }
    emitted
}

fn parse_svg_viewbox(xml: &str) -> (f32, f32, f32, f32) {
    if let Some(pos) = xml.find("<svg") {
        let tail = &xml[pos..];
        if let Some(end) = tail.find('>') {
            let hdr = &tail[..end];
            if let Some(vb) = get_attr(hdr, "viewBox") {
                let nums = parse_num_list(&vb);
                if nums.len() >= 4 {
                    return (nums[0], nums[1], nums[2], nums[3]);
                }
            }
            let w = parse_f32_attr(hdr, "width").unwrap_or(100.0);
            let h = parse_f32_attr(hdr, "height").unwrap_or(100.0);
            return (0.0, 0.0, w, h);
        }
    }
    (0.0, 0.0, 100.0, 100.0)
}

fn get_attr(attrs: &str, name: &str) -> Option<String> {
    for quote in ['"', '\''] {
        let pat = format!("{name}={quote}");
        if let Some(pos) = attrs.find(&pat) {
            // Guard against matching `stroke-width` when searching for `width`
            if pos > 0 {
                let prev = attrs.as_bytes()[pos - 1];
                if prev.is_ascii_alphanumeric() || prev == b'-' || prev == b'_' {
                    continue;
                }
            }
            let rest = &attrs[pos + pat.len()..];
            if let Some(end) = rest.find(quote) {
                return Some(rest[..end].to_string());
            }
        }
    }
    None
}

fn parse_f32_attr(attrs: &str, name: &str) -> Option<f32> {
    let raw = get_attr(attrs, name)?;
    let cleaned: String = raw
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+'))
        .collect();
    cleaned.parse::<f32>().ok()
}

fn parse_paint_attr(attrs: &str, name: &str, default_black: bool, opacity: f32) -> Option<Fill> {
    let raw = get_attr(attrs, name);
    let val = match raw {
        Some(v) => v.trim().to_string(),
        None => {
            return if default_black {
                Some(Fill::Solid(Color::rgb(15, 23, 42).with_alpha(opacity)))
            } else {
                None
            };
        }
    };
    if val.eq_ignore_ascii_case("none") || val.eq_ignore_ascii_case("transparent") {
        return None;
    }
    let fill_op = parse_f32_attr(attrs, "fill-opacity").unwrap_or(1.0);
    Color::parse(&val).map(|c| Fill::Solid(c.with_alpha((opacity * fill_op).clamp(0.0, 1.0))))
}

fn parse_stroke(attrs: &str, scale: f32, opacity: f32) -> Option<Stroke> {
    let val = get_attr(attrs, "stroke")?;
    if val.trim().eq_ignore_ascii_case("none") {
        return None;
    }
    let col = Color::parse(val.trim())?;
    let sw = (parse_f32_attr(attrs, "stroke-width").unwrap_or(1.0) * scale).clamp(0.5, 16.0);
    let st_op = parse_f32_attr(attrs, "stroke-opacity").unwrap_or(1.0);
    Some(Stroke::solid(
        col.with_alpha((opacity * st_op).clamp(0.0, 1.0)),
        sw,
    ))
}

fn parse_num_list(s: &str) -> Vec<f32> {
    let mut out = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b',') {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let start = i;
        if matches!(bytes[i], b'+' | b'-') {
            i += 1;
        }
        let mut dot_seen = false;
        while i < bytes.len() {
            if bytes[i].is_ascii_digit() {
                i += 1;
            } else if bytes[i] == b'.' && !dot_seen {
                dot_seen = true;
                i += 1;
            } else {
                break;
            }
        }
        if i > start
            && let Ok(v) = s[start..i].parse::<f32>()
        {
            out.push(v);
        } else {
            i += 1;
        }
    }
    out
}

fn parse_svg_path_d(d: &str, tx: impl Fn(f32) -> f32, ty: impl Fn(f32) -> f32) -> Vec<PathOp> {
    let mut ops = Vec::new();
    let bytes = d.as_bytes();
    let mut i = 0;
    let mut cx = 0.0_f32;
    let mut cy = 0.0_f32;
    let mut sx = 0.0_f32;
    let mut sy = 0.0_f32;
    let mut cmd = b' ';

    let next_num = |idx: &mut usize| -> Option<f32> {
        while *idx < bytes.len() && (bytes[*idx].is_ascii_whitespace() || bytes[*idx] == b',') {
            *idx += 1;
        }
        if *idx >= bytes.len() {
            return None;
        }
        let start = *idx;
        if matches!(bytes[*idx], b'+' | b'-') {
            *idx += 1;
        }
        let mut dot = false;
        while *idx < bytes.len() {
            if bytes[*idx].is_ascii_digit() {
                *idx += 1;
            } else if bytes[*idx] == b'.' && !dot {
                dot = true;
                *idx += 1;
            } else {
                break;
            }
        }
        if *idx > start {
            d[start..*idx].parse::<f32>().ok()
        } else {
            None
        }
    };

    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b',') {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        if bytes[i].is_ascii_alphabetic() {
            cmd = bytes[i];
            i += 1;
        }
        match cmd {
            b'M' | b'm' => {
                let (Some(x), Some(y)) = (next_num(&mut i), next_num(&mut i)) else {
                    break;
                };
                if cmd == b'm' {
                    cx += x;
                    cy += y;
                } else {
                    cx = x;
                    cy = y;
                }
                sx = cx;
                sy = cy;
                ops.push(PathOp::MoveTo(Point::new(tx(cx), ty(cy))));
                cmd = if cmd == b'm' { b'l' } else { b'L' };
            }
            b'L' | b'l' => {
                let (Some(x), Some(y)) = (next_num(&mut i), next_num(&mut i)) else {
                    break;
                };
                if cmd == b'l' {
                    cx += x;
                    cy += y;
                } else {
                    cx = x;
                    cy = y;
                }
                ops.push(PathOp::LineTo(Point::new(tx(cx), ty(cy))));
            }
            b'H' | b'h' => {
                let Some(x) = next_num(&mut i) else { break };
                cx = if cmd == b'h' { cx + x } else { x };
                ops.push(PathOp::LineTo(Point::new(tx(cx), ty(cy))));
            }
            b'V' | b'v' => {
                let Some(y) = next_num(&mut i) else { break };
                cy = if cmd == b'v' { cy + y } else { y };
                ops.push(PathOp::LineTo(Point::new(tx(cx), ty(cy))));
            }
            b'Q' | b'q' => {
                let (Some(x1), Some(y1), Some(x), Some(y)) = (
                    next_num(&mut i),
                    next_num(&mut i),
                    next_num(&mut i),
                    next_num(&mut i),
                ) else {
                    break;
                };
                let (ax1, ay1, ax, ay) = if cmd == b'q' {
                    (cx + x1, cy + y1, cx + x, cy + y)
                } else {
                    (x1, y1, x, y)
                };
                cx = ax;
                cy = ay;
                ops.push(PathOp::QuadTo(
                    Point::new(tx(ax1), ty(ay1)),
                    Point::new(tx(ax), ty(ay)),
                ));
            }
            b'C' | b'c' => {
                let (Some(x1), Some(y1), Some(x2), Some(y2), Some(x), Some(y)) = (
                    next_num(&mut i),
                    next_num(&mut i),
                    next_num(&mut i),
                    next_num(&mut i),
                    next_num(&mut i),
                    next_num(&mut i),
                ) else {
                    break;
                };
                let (ax1, ay1, ax2, ay2, ax, ay) = if cmd == b'c' {
                    (cx + x1, cy + y1, cx + x2, cy + y2, cx + x, cy + y)
                } else {
                    (x1, y1, x2, y2, x, y)
                };
                cx = ax;
                cy = ay;
                ops.push(PathOp::CubicTo(
                    Point::new(tx(ax1), ty(ay1)),
                    Point::new(tx(ax2), ty(ay2)),
                    Point::new(tx(ax), ty(ay)),
                ));
            }
            b'Z' | b'z' => {
                cx = sx;
                cy = sy;
                ops.push(PathOp::Close);
                cmd = b' ';
            }
            _ => {
                i += 1;
            }
        }
    }
    ops
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_basic_svg_shapes_and_paths_into_draw_cmds() {
        let svg = r##"<svg viewBox="0 0 100 60">
            <rect x="4" y="4" width="92" height="52" rx="8" fill="#1D4ED8"/>
            <circle cx="30" cy="30" r="12" fill="#FFFFFF"/>
            <path d="M50 15 L85 30 L50 45 Z" fill="#38BDF8"/>
        </svg>"##;
        let mut cmds = Vec::new();
        assert!(emit_svg_vector(&mut cmds, svg, Rect::new(0.0, 0.0, 200.0, 120.0)));
        assert_eq!(cmds.len(), 3);
    }
}
