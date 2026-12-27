//! Built-in 18-icon geometric vector icon pack rendered via unified `Scene` primitives
//! (100% lossless vector output across OOXML `.pptx`, vector `.pdf`, `.png`, and `.svg`).

use kerndeck_core::{Color, DrawCmd, Fill, Point, Rect, Stroke};

pub const BUILTIN_ICONS: &[&str] = &[
    "cpu", "shield", "bolt", "chart", "globe", "lock", "check", "spark", "layers", "database",
    "cloud", "target", "rocket", "users", "clock", "trending", "code", "award",
];

/// Emit a crisp 24x24-normalized geometric vector icon inside `rect` using `color`.
pub fn emit_vector_icon(commands: &mut Vec<DrawCmd>, name: &str, rect: Rect, color: Color) {
    let s = rect.w.min(rect.h);
    let ox = rect.x + (rect.w - s) * 0.5;
    let oy = rect.y + (rect.h - s) * 0.5;
    let pt = |nx: f32, ny: f32| Point::new(ox + (nx / 24.0) * s, oy + (ny / 24.0) * s);
    let sw = (s * 0.085).clamp(1.2, 2.4);
    let st = Stroke::solid(color, sw);

    let line = |cmds: &mut Vec<DrawCmd>, x1: f32, y1: f32, x2: f32, y2: f32| {
        let a = pt(x1, y1);
        let b = pt(x2, y2);
        cmds.push(DrawCmd::Line {
            x1: a.x,
            y1: a.y,
            x2: b.x,
            y2: b.y,
            stroke: st.clone(),
        });
    };

    match name.trim().to_ascii_lowercase().as_str() {
        "cpu" | "chip" => {
            let p0 = pt(6.0, 6.0);
            commands.push(DrawCmd::Rect {
                rect: Rect::new(p0.x, p0.y, (12.0 / 24.0) * s, (12.0 / 24.0) * s),
                radius: s * 0.10,
                fill: Some(Fill::Solid(color.with_alpha(0.14))),
                stroke: Some(st.clone()),
                shadow: None,
            });
            let c0 = pt(9.5, 9.5);
            commands.push(DrawCmd::Rect {
                rect: Rect::new(c0.x, c0.y, (5.0 / 24.0) * s, (5.0 / 24.0) * s),
                radius: s * 0.04,
                fill: Some(Fill::Solid(color)),
                stroke: None,
                shadow: None,
            });
            for v in [9.0, 15.0] {
                line(commands, v, 2.5, v, 6.0);
                line(commands, v, 18.0, v, 21.5);
                line(commands, 2.5, v, 6.0, v);
                line(commands, 18.0, v, 21.5, v);
            }
        }
        "shield" | "security" => {
            commands.push(DrawCmd::Polyline {
                points: vec![
                    pt(12.0, 2.5),
                    pt(20.0, 5.8),
                    pt(19.2, 13.5),
                    pt(12.0, 21.5),
                    pt(4.8, 13.5),
                    pt(4.0, 5.8),
                ],
                stroke: Some(st.clone()),
                fill: Some(Fill::Solid(color.with_alpha(0.14))),
                closed: true,
            });
            commands.push(DrawCmd::Polyline {
                points: vec![pt(8.5, 12.0), pt(11.0, 14.6), pt(16.0, 9.2)],
                stroke: Some(st),
                fill: None,
                closed: false,
            });
        }
        "bolt" | "zap" | "speed" => {
            commands.push(DrawCmd::Polyline {
                points: vec![
                    pt(13.5, 2.0),
                    pt(4.5, 13.5),
                    pt(11.5, 13.5),
                    pt(10.5, 22.0),
                    pt(19.5, 10.5),
                    pt(12.5, 10.5),
                ],
                stroke: Some(st),
                fill: Some(Fill::Solid(color.with_alpha(0.20))),
                closed: true,
            });
        }
        "chart" | "bar" | "analytics" => {
            line(commands, 3.0, 20.5, 21.0, 20.5);
            for (x, h) in [(5.0, 7.0), (10.5, 13.0), (16.0, 10.0)] {
                let p = pt(x, 20.5 - h);
                commands.push(DrawCmd::Rect {
                    rect: Rect::new(p.x, p.y, (3.4 / 24.0) * s, (h / 24.0) * s),
                    radius: s * 0.04,
                    fill: Some(Fill::Solid(color)),
                    stroke: None,
                    shadow: None,
                });
            }
        }
        "globe" | "world" | "network" => {
            let c = pt(12.0, 12.0);
            commands.push(DrawCmd::Circle {
                cx: c.x,
                cy: c.y,
                r: (9.0 / 24.0) * s,
                fill: Some(Fill::Solid(color.with_alpha(0.10))),
                stroke: Some(st.clone()),
                shadow: None,
            });
            line(commands, 3.0, 12.0, 21.0, 12.0);
            line(commands, 12.0, 3.0, 12.0, 21.0);
            line(commands, 5.2, 7.5, 18.8, 7.5);
            line(commands, 5.2, 16.5, 18.8, 16.5);
        }
        "lock" | "privacy" => {
            let b = pt(5.0, 11.0);
            commands.push(DrawCmd::Rect {
                rect: Rect::new(b.x, b.y, (14.0 / 24.0) * s, (10.0 / 24.0) * s),
                radius: s * 0.10,
                fill: Some(Fill::Solid(color.with_alpha(0.16))),
                stroke: Some(st.clone()),
                shadow: None,
            });
            commands.push(DrawCmd::Polyline {
                points: vec![
                    pt(8.0, 11.0),
                    pt(8.0, 7.0),
                    pt(9.5, 4.8),
                    pt(14.5, 4.8),
                    pt(16.0, 7.0),
                    pt(16.0, 11.0),
                ],
                stroke: Some(st),
                fill: None,
                closed: false,
            });
            let k = pt(12.0, 16.0);
            commands.push(DrawCmd::Circle {
                cx: k.x,
                cy: k.y,
                r: (1.5 / 24.0) * s,
                fill: Some(Fill::Solid(color)),
                stroke: None,
                shadow: None,
            });
        }
        "check" | "verified" => {
            let c = pt(12.0, 12.0);
            commands.push(DrawCmd::Circle {
                cx: c.x,
                cy: c.y,
                r: (9.0 / 24.0) * s,
                fill: Some(Fill::Solid(color.with_alpha(0.14))),
                stroke: Some(st.clone()),
                shadow: None,
            });
            commands.push(DrawCmd::Polyline {
                points: vec![pt(7.8, 12.2), pt(10.8, 15.2), pt(16.5, 9.0)],
                stroke: Some(st),
                fill: None,
                closed: false,
            });
        }
        "layers" | "stack" => {
            commands.push(DrawCmd::Polyline {
                points: vec![pt(12.0, 3.0), pt(21.0, 8.0), pt(12.0, 13.0), pt(3.0, 8.0)],
                stroke: Some(st.clone()),
                fill: Some(Fill::Solid(color.with_alpha(0.18))),
                closed: true,
            });
            commands.push(DrawCmd::Polyline {
                points: vec![pt(3.0, 12.8), pt(12.0, 17.6), pt(21.0, 12.8)],
                stroke: Some(st.clone()),
                fill: None,
                closed: false,
            });
            commands.push(DrawCmd::Polyline {
                points: vec![pt(3.0, 16.8), pt(12.0, 21.4), pt(21.0, 16.8)],
                stroke: Some(st),
                fill: None,
                closed: false,
            });
        }
        "database" | "db" => {
            let r = pt(5.0, 5.0);
            commands.push(DrawCmd::Rect {
                rect: Rect::new(r.x, r.y, (14.0 / 24.0) * s, (14.0 / 24.0) * s),
                radius: s * 0.14,
                fill: Some(Fill::Solid(color.with_alpha(0.14))),
                stroke: Some(st.clone()),
                shadow: None,
            });
            line(commands, 5.0, 9.8, 19.0, 9.8);
            line(commands, 5.0, 14.5, 19.0, 14.5);
        }
        "cloud" => {
            commands.push(DrawCmd::Polyline {
                points: vec![
                    pt(6.0, 18.0),
                    pt(18.5, 18.0),
                    pt(20.5, 15.8),
                    pt(20.0, 12.5),
                    pt(17.2, 11.2),
                    pt(15.5, 7.2),
                    pt(11.0, 6.5),
                    pt(8.0, 9.2),
                    pt(4.5, 11.2),
                    pt(3.8, 15.2),
                ],
                stroke: Some(st),
                fill: Some(Fill::Solid(color.with_alpha(0.16))),
                closed: true,
            });
        }
        "target" | "goal" => {
            let c = pt(12.0, 12.0);
            for (r, alpha) in [(9.0, 0.08), (5.5, 0.14), (2.2, 1.0)] {
                commands.push(DrawCmd::Circle {
                    cx: c.x,
                    cy: c.y,
                    r: (r / 24.0) * s,
                    fill: Some(Fill::Solid(color.with_alpha(alpha))),
                    stroke: if alpha < 0.9 { Some(st.clone()) } else { None },
                    shadow: None,
                });
            }
        }
        "rocket" | "launch" => {
            commands.push(DrawCmd::Polyline {
                points: vec![
                    pt(12.0, 2.5),
                    pt(16.0, 7.5),
                    pt(16.0, 15.5),
                    pt(12.0, 19.0),
                    pt(8.0, 15.5),
                    pt(8.0, 7.5),
                ],
                stroke: Some(st.clone()),
                fill: Some(Fill::Solid(color.with_alpha(0.18))),
                closed: true,
            });
            let win = pt(12.0, 10.0);
            commands.push(DrawCmd::Circle {
                cx: win.x,
                cy: win.y,
                r: (1.8 / 24.0) * s,
                fill: Some(Fill::Solid(color)),
                stroke: None,
                shadow: None,
            });
            line(commands, 8.0, 14.0, 4.5, 18.0);
            line(commands, 16.0, 14.0, 19.5, 18.0);
        }
        "users" | "team" => {
            let c1 = pt(9.0, 8.2);
            let c2 = pt(16.0, 9.2);
            commands.push(DrawCmd::Circle {
                cx: c1.x,
                cy: c1.y,
                r: (3.2 / 24.0) * s,
                fill: Some(Fill::Solid(color.with_alpha(0.18))),
                stroke: Some(st.clone()),
                shadow: None,
            });
            commands.push(DrawCmd::Circle {
                cx: c2.x,
                cy: c2.y,
                r: (2.5 / 24.0) * s,
                fill: Some(Fill::Solid(color.with_alpha(0.12))),
                stroke: Some(st.clone()),
                shadow: None,
            });
            commands.push(DrawCmd::Polyline {
                points: vec![pt(3.5, 19.5), pt(4.8, 15.0), pt(13.2, 15.0), pt(14.5, 19.5)],
                stroke: Some(st.clone()),
                fill: Some(Fill::Solid(color.with_alpha(0.14))),
                closed: false,
            });
            commands.push(DrawCmd::Polyline {
                points: vec![pt(14.8, 15.5), pt(19.5, 15.5), pt(20.6, 19.5)],
                stroke: Some(st),
                fill: None,
                closed: false,
            });
        }
        "clock" | "time" => {
            let c = pt(12.0, 12.0);
            commands.push(DrawCmd::Circle {
                cx: c.x,
                cy: c.y,
                r: (9.0 / 24.0) * s,
                fill: Some(Fill::Solid(color.with_alpha(0.12))),
                stroke: Some(st.clone()),
                shadow: None,
            });
            line(commands, 12.0, 12.0, 12.0, 6.8);
            line(commands, 12.0, 12.0, 16.0, 14.0);
        }
        "trending" | "growth" => {
            commands.push(DrawCmd::Polyline {
                points: vec![pt(3.0, 17.5), pt(9.0, 11.5), pt(13.5, 14.5), pt(20.5, 6.5)],
                stroke: Some(st.clone()),
                fill: None,
                closed: false,
            });
            commands.push(DrawCmd::Polyline {
                points: vec![pt(15.5, 6.5), pt(20.5, 6.5), pt(20.5, 11.5)],
                stroke: Some(st),
                fill: None,
                closed: false,
            });
        }
        "code" | "terminal" => {
            commands.push(DrawCmd::Polyline {
                points: vec![pt(8.5, 7.0), pt(3.5, 12.0), pt(8.5, 17.0)],
                stroke: Some(st.clone()),
                fill: None,
                closed: false,
            });
            commands.push(DrawCmd::Polyline {
                points: vec![pt(15.5, 7.0), pt(20.5, 12.0), pt(15.5, 17.0)],
                stroke: Some(st.clone()),
                fill: None,
                closed: false,
            });
            line(commands, 13.5, 5.5, 10.5, 18.5);
        }
        "award" | "trophy" => {
            let c = pt(12.0, 9.0);
            commands.push(DrawCmd::Circle {
                cx: c.x,
                cy: c.y,
                r: (5.8 / 24.0) * s,
                fill: Some(Fill::Solid(color.with_alpha(0.18))),
                stroke: Some(st.clone()),
                shadow: None,
            });
            commands.push(DrawCmd::Polyline {
                points: vec![pt(8.5, 14.0), pt(7.2, 21.5), pt(12.0, 19.0), pt(16.8, 21.5), pt(15.5, 14.0)],
                stroke: Some(st),
                fill: Some(Fill::Solid(color.with_alpha(0.14))),
                closed: false,
            });
        }
        // Default: "spark" / AI star
        _ => {
            commands.push(DrawCmd::Polyline {
                points: vec![
                    pt(12.0, 2.5),
                    pt(14.5, 9.5),
                    pt(21.5, 12.0),
                    pt(14.5, 14.5),
                    pt(12.0, 21.5),
                    pt(9.5, 14.5),
                    pt(2.5, 12.0),
                    pt(9.5, 9.5),
                ],
                stroke: Some(st),
                fill: Some(Fill::Solid(color.with_alpha(0.22))),
                closed: true,
            });
        }
    }
}
