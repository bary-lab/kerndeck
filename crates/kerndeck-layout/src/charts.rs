//! Commercial-grade vector data visualization compiler:
//! Bar, Horizontal Bar, Stacked Bar, Line, Area, Pie, and Donut charts emitted directly to the unified `Scene`.

use crate::engine::LayoutCtx;
use kerndeck_core::{
    Color, DocKind, DrawCmd, Fill, FontWeight, Point, Rect, SemanticKind, Stroke, TextAlign,
    TextStyle,
};
use kerndeck_dsl::{ChartKind, ChartNode};
use kerndeck_font::measure_single_line;
use std::f32::consts::PI;

pub fn measure_chart_height(ctx: &LayoutCtx<'_>, c: &ChartNode, _avail_w: f32) -> f32 {
    if let Some(h) = c.height {
        return h;
    }
    if ctx.doc_kind == DocKind::Report { 195.0 } else { 215.0 }
}

pub fn render_chart(ctx: &mut LayoutCtx<'_>, c: &ChartNode, rect: Rect, overlap_group: u32) {
    let t = ctx.theme;
    let group = ctx.alloc_group();
    let bg = t.surface;

    // Chart card container
    let grp_id = ctx.alloc_id("chart");
    ctx.commands.push(DrawCmd::GroupStart {
        id: grp_id,
        label: format!("Chart: {}", c.title),
    });
    ctx.commands.push(DrawCmd::Rect {
        rect,
        radius: t.card_radius,
        fill: Some(Fill::Solid(bg)),
        stroke: Some(Stroke::solid(t.border, 1.0)),
        shadow: t.card_shadow,
    });

    let pad_x = 14.0;
    let pad_top = 12.0;
    let pad_bottom = 12.0;
    let mut plot_top = rect.y + pad_top;

    // Header: Title + inline legend on top-right
    if !c.title.is_empty() {
        let tst = TextStyle {
            family: t.heading_family,
            weight: FontWeight::Bold,
            italic: false,
            size_pt: ctx.scaled(if ctx.doc_kind == DocKind::Report { 11.5 } else { 12.5 }),
            line_height: 1.2,
            letter_spacing: -0.1,
            color: t.ink,
        };
        let th = ctx.emit_text(
            &c.title,
            tst,
            Rect::new(rect.x + pad_x, plot_top, rect.w - pad_x * 2.0, 20.0),
            TextAlign::Left,
            bg,
            false,
            SemanticKind::Heading,
            format!("chart_title:{}", c.title),
            group,
            false,
            true,
        );
        plot_top += th + 3.0;
    }

    if !c.subtitle.is_empty() {
        let sst = TextStyle {
            family: t.body_family,
            weight: FontWeight::Regular,
            italic: false,
            size_pt: ctx.scaled(if ctx.doc_kind == DocKind::Report { 9.0 } else { 10.2 }),
            line_height: 1.25,
            letter_spacing: 0.0,
            color: t.ink_muted,
        };
        let sh = ctx.emit_text(
            &c.subtitle,
            sst,
            Rect::new(rect.x + pad_x, plot_top, rect.w - pad_x * 2.0, 16.0),
            TextAlign::Left,
            bg,
            false,
            SemanticKind::Subtitle,
            "chart_subtitle",
            group,
            false,
            true,
        );
        plot_top += sh + 4.0;
    }

    let series_colors: Vec<Color> = c
        .series
        .iter()
        .enumerate()
        .map(|(i, s)| {
            s.color
                .as_deref()
                .and_then(Color::parse)
                .unwrap_or_else(|| t.chart_palette[i % t.chart_palette.len()])
        })
        .collect();

    // Horizontal legend strip for multi-series cartesian charts
    let show_top_legend = c.legend
        && !matches!(c.kind, ChartKind::Pie | ChartKind::Donut)
        && c.series.len() > 1;
    if show_top_legend {
        let leg_st = TextStyle {
            family: t.body_family,
            weight: FontWeight::Medium,
            italic: false,
            size_pt: ctx.scaled(9.0),
            line_height: 1.2,
            letter_spacing: 0.0,
            color: t.ink_secondary,
        };
        let mut lx = rect.x + pad_x;
        for (i, s) in c.series.iter().enumerate() {
            let sw = measure_single_line(ctx.fonts, &s.name, &leg_st);
            if lx + 14.0 + sw > rect.right() - pad_x {
                break;
            }
            ctx.commands.push(DrawCmd::Rect {
                rect: Rect::new(lx, plot_top + 2.5, 8.0, 8.0),
                radius: 2.0,
                fill: Some(Fill::Solid(series_colors[i])),
                stroke: None,
                shadow: None,
            });
            ctx.emit_text(
                &s.name,
                leg_st,
                Rect::new(lx + 12.0, plot_top, sw + 4.0, 13.0),
                TextAlign::Left,
                bg,
                false,
                SemanticKind::Chart,
                "chart_legend",
                group,
                false,
                true,
            );
            lx += 12.0 + sw + 14.0;
        }
        plot_top += 17.0;
    }

    let plot_area = Rect::new(
        rect.x + pad_x,
        plot_top + 4.0,
        (rect.w - pad_x * 2.0).max(60.0),
        (rect.bottom() - pad_bottom - plot_top - 4.0).max(50.0),
    );

    match c.kind {
        ChartKind::Bar => render_bar_chart(ctx, c, plot_area, &series_colors, bg, group, false),
        ChartKind::StackedBar => render_bar_chart(ctx, c, plot_area, &series_colors, bg, group, true),
        ChartKind::HBar => render_hbar_chart(ctx, c, plot_area, &series_colors, bg, group),
        ChartKind::Line => render_line_chart(ctx, c, plot_area, &series_colors, bg, group, false),
        ChartKind::Area => render_line_chart(ctx, c, plot_area, &series_colors, bg, group, true),
        ChartKind::Pie => render_pie_chart(ctx, c, plot_area, bg, group, false),
        ChartKind::Donut => render_pie_chart(ctx, c, plot_area, bg, group, true),
    }

    ctx.commands.push(DrawCmd::GroupEnd);
    ctx.push_box(
        SemanticKind::Chart,
        rect,
        rect,
        format!("chart:{}", c.title),
        overlap_group,
        true,
        true,
    );
}

fn nice_max_value(raw_max: f64) -> f64 {
    if raw_max <= 0.0 {
        return 10.0;
    }
    let exp = 10_f64.powf(raw_max.log10().floor());
    let frac = raw_max / exp;
    let nice = if frac <= 1.0 {
        1.0
    } else if frac <= 1.25 {
        1.25
    } else if frac <= 1.5 {
        1.5
    } else if frac <= 2.0 {
        2.0
    } else if frac <= 2.5 {
        2.5
    } else if frac <= 3.0 {
        3.0
    } else if frac <= 4.0 {
        4.0
    } else if frac <= 5.0 {
        5.0
    } else if frac <= 6.0 {
        6.0
    } else if frac <= 8.0 {
        8.0
    } else {
        10.0
    };
    nice * exp
}

fn format_chart_num(v: f64, unit: &str) -> String {
    let base = if (v - v.round()).abs() < 0.005 {
        format!("{}", v.round() as i64)
    } else if v.abs() < 10.0 && ((v * 10.0) - (v * 10.0).round()).abs() > 0.04 {
        format!("{v:.2}")
    } else {
        format!("{v:.1}")
    };
    if unit.is_empty() {
        base
    } else if unit.starts_with('$') || unit.starts_with('¥') || unit.starts_with('€') {
        format!("{unit}{base}")
    } else {
        format!("{base}{unit}")
    }
}

fn render_bar_chart(
    ctx: &mut LayoutCtx<'_>,
    c: &ChartNode,
    area: Rect,
    colors: &[Color],
    bg: Color,
    group: u32,
    stacked: bool,
) {
    let t = ctx.theme;
    let n_cats = c
        .labels
        .len()
        .max(c.series.iter().map(|s| s.values.len()).max().unwrap_or(0));
    if n_cats == 0 || c.series.is_empty() {
        return;
    }

    let raw_max = if stacked {
        (0..n_cats)
            .map(|i| {
                c.series
                    .iter()
                    .map(|s| s.values.get(i).copied().unwrap_or(0.0).max(0.0))
                    .sum::<f64>()
            })
            .fold(0.0_f64, f64::max)
    } else {
        c.series
            .iter()
            .flat_map(|s| s.values.iter().copied())
            .fold(0.0_f64, f64::max)
    };
    let y_max = nice_max_value(raw_max * 1.12);

    let y_axis_w = 38.0;
    let x_axis_h = 20.0;
    let top_pad = 14.0;
    let chart = Rect::new(
        area.x + y_axis_w,
        area.y + top_pad,
        (area.w - y_axis_w - 6.0).max(40.0),
        (area.h - x_axis_h - top_pad).max(30.0),
    );

    let tick_st = TextStyle {
        family: t.body_family,
        weight: FontWeight::Regular,
        italic: false,
        size_pt: ctx.scaled(8.5),
        line_height: 1.15,
        letter_spacing: 0.0,
        color: t.ink_muted,
    };

    // Horizontal dashed gridlines & Y-axis labels (4 steps)
    let ticks = 4usize;
    for i in 0..=ticks {
        let frac = i as f32 / ticks as f32;
        let gy = chart.bottom() - frac * chart.h;
        ctx.commands.push(DrawCmd::Line {
            x1: chart.x,
            y1: gy,
            x2: chart.right(),
            y2: gy,
            stroke: if i == 0 {
                Stroke::solid(t.divider, 1.0)
            } else {
                Stroke::dashed(t.divider.with_alpha(0.65), 0.7, vec![3.0, 3.0])
            },
        });
        let val = y_max * frac as f64;
        ctx.emit_text(
            &format_chart_num(val, &c.unit),
            tick_st,
            Rect::new(area.x, gy - 5.5, y_axis_w - 5.0, 12.0),
            TextAlign::Right,
            bg,
            false,
            SemanticKind::Chart,
            "y_tick",
            group,
            false,
            true,
        );
    }

    let slot_w = chart.w / n_cats as f32;
    let val_st = TextStyle {
        family: t.body_family,
        weight: FontWeight::Bold,
        italic: false,
        size_pt: ctx.scaled(8.2),
        line_height: 1.1,
        letter_spacing: 0.0,
        color: t.ink_secondary,
    };

    for cat in 0..n_cats {
        let slot_x = chart.x + cat as f32 * slot_w;
        if stacked {
            let bar_w = (slot_w * 0.56).clamp(8.0, 44.0);
            let bx = slot_x + (slot_w - bar_w) * 0.5;
            let mut acc_h = 0.0_f32;
            let mut sum_val = 0.0_f64;
            for (si, s) in c.series.iter().enumerate() {
                let v = s.values.get(cat).copied().unwrap_or(0.0).max(0.0);
                sum_val += v;
                let bh = ((v / y_max) as f32 * chart.h).max(0.0);
                if bh > 0.5 {
                    let by = chart.bottom() - acc_h - bh;
                    let is_top = si + 1 == c.series.len();
                    ctx.commands.push(DrawCmd::Rect {
                        rect: Rect::new(bx, by, bar_w, bh),
                        radius: if is_top { 3.5 } else { 0.0 },
                        fill: Some(Fill::Solid(colors[si])),
                        stroke: None,
                        shadow: None,
                    });
                }
                acc_h += bh;
            }
            if n_cats <= 10 && sum_val > 0.0 {
                ctx.emit_text(
                    &format_chart_num(sum_val, &c.unit),
                    val_st,
                    Rect::new(slot_x, (chart.bottom() - acc_h - 13.0).max(area.y), slot_w, 12.0),
                    TextAlign::Center,
                    bg,
                    false,
                    SemanticKind::Chart,
                    "bar_val",
                    group,
                    false,
                    true,
                );
            }
        } else {
            let n_s = c.series.len();
            let group_w = slot_w * 0.72;
            let inner_gap = if n_s > 1 { 3.0 } else { 0.0 };
            let bar_w = ((group_w - inner_gap * (n_s.saturating_sub(1) as f32)) / n_s as f32)
                .clamp(5.0, 38.0);
            let actual_gw = bar_w * n_s as f32 + inner_gap * (n_s.saturating_sub(1) as f32);
            let start_x = slot_x + (slot_w - actual_gw) * 0.5;

            for (si, s) in c.series.iter().enumerate() {
                let v = s.values.get(cat).copied().unwrap_or(0.0).max(0.0);
                let bh = ((v / y_max) as f32 * chart.h).max(1.0);
                let bx = start_x + si as f32 * (bar_w + inner_gap);
                let by = chart.bottom() - bh;
                ctx.commands.push(DrawCmd::Rect {
                    rect: Rect::new(bx, by, bar_w, bh),
                    radius: 3.5,
                    fill: Some(Fill::Solid(colors[si])),
                    stroke: None,
                    shadow: None,
                });
                if n_cats * n_s <= 12 && bar_w >= 13.0 && v > 0.0 {
                    // Omit bulky multi-char units above narrow grouped bars (axis already shows unit).
                    let label_unit = if n_s >= 3 || c.unit.len() > 2 { "" } else { c.unit.as_str() };
                    ctx.emit_text(
                        &format_chart_num(v, label_unit),
                        val_st,
                        Rect::new(bx - 6.0, (by - 12.5).max(area.y), bar_w + 12.0, 12.0),
                        TextAlign::Center,
                        bg,
                        false,
                        SemanticKind::Chart,
                        "bar_val",
                        group,
                        false,
                        true,
                    );
                }
            }
        }

        if let Some(lbl) = c.labels.get(cat) {
            ctx.emit_text(
                lbl,
                tick_st,
                Rect::new(slot_x - 2.0, chart.bottom() + 4.0, slot_w + 4.0, 15.0),
                TextAlign::Center,
                bg,
                false,
                SemanticKind::Chart,
                "x_tick",
                group,
                false,
                true,
            );
        }
    }
}

fn render_hbar_chart(
    ctx: &mut LayoutCtx<'_>,
    c: &ChartNode,
    area: Rect,
    colors: &[Color],
    bg: Color,
    group: u32,
) {
    let t = ctx.theme;
    let Some(series) = c.series.first() else {
        return;
    };
    let n = c.labels.len().max(series.values.len());
    if n == 0 {
        return;
    }
    let raw_max = series.values.iter().copied().fold(0.0_f64, f64::max);
    let x_max = nice_max_value(raw_max * 1.15);

    let lbl_st = TextStyle {
        family: t.body_family,
        weight: FontWeight::Medium,
        italic: false,
        size_pt: ctx.scaled(9.5),
        line_height: 1.2,
        letter_spacing: 0.0,
        color: t.ink_secondary,
    };
    let max_lbl_w = c
        .labels
        .iter()
        .map(|l| measure_single_line(ctx.fonts, l, &lbl_st))
        .fold(48.0_f32, f32::max)
        .min(area.w * 0.36);

    let val_col_w = 46.0;
    let bar_x = area.x + max_lbl_w + 10.0;
    let bar_max_w = (area.w - max_lbl_w - val_col_w - 14.0).max(40.0);
    let row_h = area.h / n as f32;
    let bar_h = (row_h * 0.56).clamp(8.0, 22.0);

    for i in 0..n {
        let ry = area.y + i as f32 * row_h;
        let by = ry + (row_h - bar_h) * 0.5;
        let v = series.values.get(i).copied().unwrap_or(0.0).max(0.0);
        let bw = ((v / x_max) as f32 * bar_max_w).max(2.0);

        if let Some(lbl) = c.labels.get(i) {
            ctx.emit_text(
                lbl,
                lbl_st,
                Rect::new(area.x, by + (bar_h - 11.0) * 0.5, max_lbl_w, 14.0),
                TextAlign::Right,
                bg,
                false,
                SemanticKind::Chart,
                "hbar_lbl",
                group,
                false,
                true,
            );
        }
        // Subtle track background
        ctx.commands.push(DrawCmd::Rect {
            rect: Rect::new(bar_x, by, bar_max_w, bar_h),
            radius: bar_h * 0.35,
            fill: Some(Fill::Solid(t.surface_soft)),
            stroke: None,
            shadow: None,
        });
        let bar_color = if c.series.len() == 1 && i == 0 {
            colors[0]
        } else {
            t.chart_palette[i % t.chart_palette.len()]
        };
        ctx.commands.push(DrawCmd::Rect {
            rect: Rect::new(bar_x, by, bw, bar_h),
            radius: bar_h * 0.35,
            fill: Some(Fill::Solid(bar_color)),
            stroke: None,
            shadow: None,
        });
        let vst = TextStyle {
            weight: FontWeight::Bold,
            color: t.ink,
            ..lbl_st
        };
        ctx.emit_text(
            &format_chart_num(v, &c.unit),
            vst,
            Rect::new(bar_x + bar_max_w + 6.0, by + (bar_h - 11.0) * 0.5, val_col_w - 4.0, 14.0),
            TextAlign::Left,
            bg,
            false,
            SemanticKind::Chart,
            "hbar_val",
            group,
            false,
            true,
        );
    }
}

fn render_line_chart(
    ctx: &mut LayoutCtx<'_>,
    c: &ChartNode,
    area: Rect,
    colors: &[Color],
    bg: Color,
    group: u32,
    filled_area: bool,
) {
    let t = ctx.theme;
    let n_pts = c
        .labels
        .len()
        .max(c.series.iter().map(|s| s.values.len()).max().unwrap_or(0));
    if n_pts < 2 || c.series.is_empty() {
        return;
    }

    let raw_max = c
        .series
        .iter()
        .flat_map(|s| s.values.iter().copied())
        .fold(0.0_f64, f64::max);
    let y_max = nice_max_value(raw_max * 1.12);

    let y_axis_w = 40.0;
    let x_axis_h = 20.0;
    let top_pad = 14.0;
    let x_plot_inset = 16.0;
    let chart = Rect::new(
        area.x + y_axis_w,
        area.y + top_pad,
        (area.w - y_axis_w - 10.0).max(50.0),
        (area.h - x_axis_h - top_pad).max(30.0),
    );
    let data_x0 = chart.x + x_plot_inset;
    let data_w = (chart.w - x_plot_inset * 2.0).max(24.0);

    let tick_st = TextStyle {
        family: t.body_family,
        weight: FontWeight::Regular,
        italic: false,
        size_pt: ctx.scaled(8.5),
        line_height: 1.15,
        letter_spacing: 0.0,
        color: t.ink_muted,
    };

    for i in 0..=4 {
        let frac = i as f32 / 4.0;
        let gy = chart.bottom() - frac * chart.h;
        ctx.commands.push(DrawCmd::Line {
            x1: chart.x,
            y1: gy,
            x2: chart.right(),
            y2: gy,
            stroke: if i == 0 {
                Stroke::solid(t.divider, 1.0)
            } else {
                Stroke::dashed(t.divider.with_alpha(0.65), 0.7, vec![3.0, 3.0])
            },
        });
        ctx.emit_text(
            &format_chart_num(y_max * frac as f64, &c.unit),
            tick_st,
            Rect::new(area.x, gy - 5.5, y_axis_w - 5.0, 12.0),
            TextAlign::Right,
            bg,
            false,
            SemanticKind::Chart,
            "line_y_tick",
            group,
            false,
            true,
        );
    }

    // Collect final endpoint labels so multi-series close dots never collide visually!
    let mut end_labels: Vec<(Point, f64, Color)> = Vec::new();

    for (si, s) in c.series.iter().enumerate() {
        let col = colors[si];
        let mut pts = Vec::with_capacity(s.values.len());
        for (i, &v) in s.values.iter().enumerate() {
            let px = data_x0 + (i as f32 / (n_pts - 1) as f32) * data_w;
            let py = chart.bottom() - ((v.max(0.0) / y_max) as f32 * chart.h);
            pts.push(Point::new(px, py));
        }
        if filled_area && pts.len() >= 2 {
            let mut poly = pts.clone();
            poly.push(Point::new(pts[pts.len() - 1].x, chart.bottom()));
            poly.push(Point::new(pts[0].x, chart.bottom()));
            ctx.commands.push(DrawCmd::Polyline {
                points: poly,
                stroke: None,
                fill: Some(Fill::Solid(col.with_alpha(0.16))),
                closed: true,
            });
        }
        ctx.commands.push(DrawCmd::Polyline {
            points: pts.clone(),
            stroke: Some(Stroke::solid(col, 2.2)),
            fill: None,
            closed: false,
        });
        for &p in &pts {
            ctx.commands.push(DrawCmd::Circle {
                cx: p.x,
                cy: p.y,
                r: 3.3,
                fill: Some(Fill::Solid(bg)),
                stroke: Some(Stroke::solid(col, 2.0)),
                shadow: None,
            });
        }
        if let (Some(&last_p), Some(&last_v)) = (pts.last(), s.values.last()) {
            end_labels.push((last_p, last_v, col));
        }
    }

    // Sort endpoints top-to-bottom (smallest screen Y first) and de-collide vertically.
    end_labels.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
    let mut prev_label_bottom = area.y - 20.0;
    for (idx, (last_p, last_v, col)) in end_labels.iter().enumerate() {
        let vst = TextStyle {
            weight: FontWeight::Bold,
            color: Color::ensure_wcag_contrast(*col, bg, 4.6),
            ..tick_st
        };
        let mut ly = if idx == 0 {
            (last_p.y - 14.5).max(area.y)
        } else {
            // If placing above this dot would collide with the upper dot or upper label, place cleanly BELOW this dot!
            let above = last_p.y - 14.5;
            let upper_dot_y = end_labels[idx - 1].0.y;
            if above < upper_dot_y + 6.5 || above < prev_label_bottom + 2.0 {
                (last_p.y + 6.5).min(chart.bottom() - 12.0)
            } else {
                above
            }
        };
        if ly < prev_label_bottom + 1.5 {
            ly = (prev_label_bottom + 1.5).min(chart.bottom() - 12.0);
        }
        prev_label_bottom = ly + 11.5;
        ctx.emit_text(
            &format_chart_num(*last_v, &c.unit),
            vst,
            Rect::new((last_p.x - 26.0).max(chart.x), ly, 50.0, 12.0),
            TextAlign::Center,
            bg,
            false,
            SemanticKind::Chart,
            "line_end_val",
            group,
            false,
            true,
        );
    }

    let step = (n_pts / 7).max(1);
    for (i, lbl) in c.labels.iter().enumerate() {
        if i % step != 0 && i + 1 != n_pts {
            continue;
        }
        let px = data_x0 + (i as f32 / (n_pts - 1) as f32) * data_w;
        ctx.emit_text(
            lbl,
            tick_st,
            Rect::new(px - 22.0, chart.bottom() + 4.0, 44.0, 14.0),
            TextAlign::Center,
            bg,
            false,
            SemanticKind::Chart,
            "line_x_tick",
            group,
            false,
            true,
        );
    }
}

fn render_pie_chart(
    ctx: &mut LayoutCtx<'_>,
    c: &ChartNode,
    area: Rect,
    bg: Color,
    group: u32,
    donut: bool,
) {
    let t = ctx.theme;
    let Some(series) = c.series.first() else {
        return;
    };
    let total: f64 = series.values.iter().map(|v| v.max(0.0)).sum();
    if total <= 0.0 {
        return;
    }

    let legend_w = if c.legend { (area.w * 0.44).clamp(95.0, 180.0) } else { 0.0 };
    let pie_w = (area.w - legend_w - 8.0).max(60.0);
    let r_outer = (pie_w.min(area.h) * 0.44).max(24.0);
    let r_inner = if donut { r_outer * 0.56 } else { 0.0 };
    let cx = area.x + pie_w * 0.5;
    let cy = area.y + area.h * 0.5;

    let mut angle = -PI * 0.5;
    for (i, &v) in series.values.iter().enumerate() {
        let frac = (v.max(0.0) / total) as f32;
        if frac <= 1e-4 {
            continue;
        }
        let sweep = frac * 2.0 * PI;
        let col = t.chart_palette[i % t.chart_palette.len()];
        ctx.commands.push(DrawCmd::ArcWedge {
            cx,
            cy,
            r_outer,
            r_inner,
            start_rad: angle,
            end_rad: angle + sweep,
            fill: Fill::Solid(col),
            stroke: Some(Stroke::solid(bg, 1.5)),
        });
        angle += sweep;
    }

    // Donut center total callout
    if donut {
        let tot_st = TextStyle {
            family: t.heading_family,
            weight: FontWeight::Bold,
            italic: false,
            size_pt: ctx.scaled((r_inner * 0.44).clamp(11.0, 18.0)),
            line_height: 1.1,
            letter_spacing: -0.2,
            color: t.ink,
        };
        let label = format_chart_num(total, &c.unit);
        ctx.emit_text(
            &label,
            tot_st,
            Rect::new(cx - r_inner, cy - tot_st.size_pt * 0.56, r_inner * 2.0, tot_st.size_pt * 1.3),
            TextAlign::Center,
            bg,
            false,
            SemanticKind::Chart,
            "donut_center",
            group,
            false,
            true,
        );
    }

    // Right-hand structured legend with percentages
    if c.legend {
        let lx = area.x + pie_w + 10.0;
        let n = series.values.len();
        let row_h = (area.h / n.max(1) as f32).clamp(16.0, 26.0);
        let start_y = area.y + ((area.h - row_h * n as f32) * 0.5).max(0.0);
        let st = TextStyle {
            family: t.body_family,
            weight: FontWeight::Medium,
            italic: false,
            size_pt: ctx.scaled(9.2),
            line_height: 1.2,
            letter_spacing: 0.0,
            color: t.ink_secondary,
        };
        let pct_st = TextStyle {
            weight: FontWeight::Bold,
            color: t.ink,
            ..st
        };

        for (i, &v) in series.values.iter().enumerate() {
            let ry = start_y + i as f32 * row_h;
            let col = t.chart_palette[i % t.chart_palette.len()];
            ctx.commands.push(DrawCmd::Rect {
                rect: Rect::new(lx, ry + 3.0, 9.0, 9.0),
                radius: 2.5,
                fill: Some(Fill::Solid(col)),
                stroke: None,
                shadow: None,
            });
            let name = c.labels.get(i).map_or("Item", String::as_str);
            let pct = format!("{:.0}%", (v / total) * 100.0);
            ctx.emit_text(
                name,
                st,
                Rect::new(lx + 14.0, ry + 1.0, (legend_w - 52.0).max(40.0), 14.0),
                TextAlign::Left,
                bg,
                false,
                SemanticKind::Chart,
                "pie_legend_name",
                group,
                false,
                true,
            );
            ctx.emit_text(
                &pct,
                pct_st,
                Rect::new(lx + legend_w - 38.0, ry + 1.0, 36.0, 14.0),
                TextAlign::Right,
                bg,
                false,
                SemanticKind::Chart,
                "pie_legend_pct",
                group,
                false,
                true,
            );
        }
    }
}
