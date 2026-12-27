//! Commercial-grade vector data visualization compiler:
//! Bar, Horizontal Bar, Stacked Bar, Line, Area, Pie, and Donut charts emitted directly to the unified `Scene`.

use crate::engine::LayoutCtx;
use kerndeck_core::{
    Color, DocKind, DrawCmd, Fill, FontWeight, NativeChart, NativeChartKind, NativeChartSeries,
    Point, Rect, SemanticKind, Stroke, TextAlign, TextStyle,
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

    let native_kind = match c.kind {
        ChartKind::Bar => Some(NativeChartKind::Bar),
        ChartKind::HBar => Some(NativeChartKind::HBar),
        ChartKind::StackedBar => Some(NativeChartKind::StackedBar),
        ChartKind::Line => Some(NativeChartKind::Line),
        ChartKind::Area => Some(NativeChartKind::Area),
        ChartKind::Pie => Some(NativeChartKind::Pie),
        ChartKind::Donut => Some(NativeChartKind::Donut),
        ChartKind::Waterfall | ChartKind::Scatter | ChartKind::Funnel | ChartKind::Radar => None,
    };
    let native_plot_rect = Rect::new(
        rect.x + pad_x,
        plot_top + 2.0,
        (rect.w - pad_x * 2.0).max(60.0),
        (rect.bottom() - pad_bottom - plot_top - 2.0).max(50.0),
    );
    let plot_grp_id = if let Some(nk) = native_kind
        && !c.series.is_empty()
        && !c.labels.is_empty()
    {
        let pid = ctx.alloc_id("chart_plot");
        ctx.charts.push(NativeChart {
            group_id: pid.clone(),
            rect: native_plot_rect,
            kind: nk,
            title: c.title.clone(),
            unit: c.unit.clone(),
            labels: c.labels.clone(),
            series: c
                .series
                .iter()
                .enumerate()
                .map(|(i, s)| NativeChartSeries {
                    name: s.name.clone(),
                    color: series_colors[i],
                    values: s.values.clone(),
                })
                .collect(),
            palette: t.chart_palette.to_vec(),
            show_legend: c.legend,
            show_values: true,
            bg_color: bg,
            ink_color: t.ink,
            muted_color: t.ink_muted,
            grid_color: t.border,
        });
        ctx.commands.push(DrawCmd::GroupStart {
            id: pid.clone(),
            label: format!("Plot: {}", c.title),
        });
        Some(pid)
    } else {
        None
    };

    // Horizontal legend strip for multi-series cartesian charts (excluding Pie/Donut/Waterfall/Scatter which manage own legends)
    let show_top_legend = c.legend
        && !matches!(
            c.kind,
            ChartKind::Pie
                | ChartKind::Donut
                | ChartKind::Waterfall
                | ChartKind::Scatter
                | ChartKind::Funnel
        )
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
        ChartKind::Waterfall => render_waterfall_chart(ctx, c, plot_area, bg, group),
        ChartKind::Scatter => render_scatter_chart(ctx, c, plot_area, &series_colors, bg, group),
        ChartKind::Funnel => render_funnel_chart(ctx, c, plot_area, bg, group),
        ChartKind::Radar => render_radar_chart(ctx, c, plot_area, &series_colors, bg, group),
    }

    if plot_grp_id.is_some() {
        ctx.commands.push(DrawCmd::GroupEnd);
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
        // Subtle architectural track background (crisp 4.5pt corners rather than bloated pill circles)
        let bar_r = (bar_h * 0.22).clamp(2.0, 4.5);
        ctx.commands.push(DrawCmd::Rect {
            rect: Rect::new(bar_x, by, bar_max_w, bar_h),
            radius: bar_r,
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
            radius: bar_r,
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
    let mut slice_labels: Vec<(f32, f32, String, Color)> = Vec::new();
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
        if frac >= 0.12 && r_outer >= 44.0 {
            let mid = angle + sweep * 0.5;
            let r_lbl = if donut {
                (r_inner + r_outer) * 0.5
            } else {
                r_outer * 0.64
            };
            let lx = cx + r_lbl * mid.cos();
            let ly = cy + r_lbl * mid.sin();
            slice_labels.push((lx, ly, format!("{:.0}%", frac * 100.0), col));
        }
        angle += sweep;
    }

    // Inline WCAG-verified percentage labels on prominent slices (>= 12%)
    let slice_st = TextStyle {
        family: t.body_family,
        weight: FontWeight::Bold,
        italic: false,
        size_pt: ctx.scaled(8.8),
        line_height: 1.15,
        letter_spacing: 0.0,
        color: Color::WHITE,
    };
    for (lx, ly, txt, slice_col) in slice_labels {
        let ink = if Color::contrast_ratio(Color::WHITE, slice_col) >= 4.5 {
            Color::WHITE
        } else {
            Color::ensure_wcag_contrast(Color::rgb(12, 16, 28), slice_col, 4.5)
        };
        ctx.emit_text(
            &txt,
            TextStyle { color: ink, ..slice_st },
            Rect::new(lx - 18.0, ly - 6.0, 36.0, 12.0),
            TextAlign::Center,
            slice_col,
            false,
            SemanticKind::Chart,
            "pie_slice_pct",
            group,
            false,
            true,
        );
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

/// McKinsey-style Financial Bridge / Waterfall Chart.
/// First bar anchors at 0 (starting total); middle bars step cumulatively (+/-);
/// last bar renders as an ending total anchored at 0 when its value matches the cumulative total.
fn render_waterfall_chart(
    ctx: &mut LayoutCtx<'_>,
    c: &ChartNode,
    area: Rect,
    bg: Color,
    group: u32,
) {
    let t = ctx.theme;
    let Some(series) = c.series.first() else {
        return;
    };
    let n = series.values.len();
    if n == 0 {
        return;
    }

    // Ensure Total/Base bars never visually clash with Crimson Decrease(-) bars on red/burgundy themes (`swiss`, `financial`)!
    let accent_is_reddish = t.accent.r > 125 && t.accent.r > t.accent.g.saturating_add(45);
    let total_col = if accent_is_reddish {
        t.accent_secondary
    } else {
        t.accent
    };
    let base_col = if accent_is_reddish {
        t.accent_secondary.lerp(t.ink, 0.25)
    } else {
        t.chart_palette[0].lerp(t.ink, 0.25)
    };

    // Compact legend strip at top of plot area
    let mut plot_top = area.y;
    if c.legend {
        let leg_st = TextStyle {
            family: t.body_family,
            weight: FontWeight::Medium,
            italic: false,
            size_pt: ctx.scaled(8.6),
            line_height: 1.2,
            letter_spacing: 0.0,
            color: t.ink_secondary,
        };
        let items = [
            ("Total / Base", total_col),
            ("Increase (+)", t.positive),
            ("Decrease (-)", t.danger),
        ];
        let mut lx = area.x;
        for (lbl, col) in items {
            let sw = measure_single_line(ctx.fonts, lbl, &leg_st);
            if lx + 14.0 + sw > area.right() {
                break;
            }
            ctx.commands.push(DrawCmd::Rect {
                rect: Rect::new(lx, plot_top + 2.0, 8.0, 8.0),
                radius: 2.0,
                fill: Some(Fill::Solid(col)),
                stroke: None,
                shadow: None,
            });
            ctx.emit_text(
                lbl,
                leg_st,
                Rect::new(lx + 11.0, plot_top, sw + 4.0, 13.0),
                TextAlign::Left,
                bg,
                false,
                SemanticKind::Chart,
                "wf_legend",
                group,
                false,
                true,
            );
            lx += 11.0 + sw + 14.0;
        }
        plot_top += 17.0;
    }

    // Build waterfall segments: (start_val, end_val, raw_val, is_total)
    let mut segs: Vec<(f64, f64, f64, bool)> = Vec::with_capacity(n);
    let mut running = 0.0_f64;
    let mut min_v = 0.0_f64;
    let mut max_v = 0.0_f64;

    for (i, &v) in series.values.iter().enumerate() {
        let lbl_low = c.labels.get(i).map(|s| s.to_ascii_lowercase()).unwrap_or_default();
        let is_last_total = i == n - 1
            && n >= 3
            && ((v - running).abs() <= running.abs().max(1.0) * 0.08
                || lbl_low.contains("total")
                || lbl_low.contains("ending")
                || lbl_low.contains("fy")
                || lbl_low.contains("net")
                || lbl_low.contains("ebitda")
                || lbl_low.contains("arr"));
        if i == 0 {
            running = v;
            segs.push((0.0, v, v, true));
        } else if is_last_total {
            segs.push((0.0, v, v, true));
            running = v;
        } else {
            let start = running;
            let end = running + v;
            running = end;
            segs.push((start, end, v, false));
        }
        let (a, b, _, _) = *segs.last().unwrap();
        min_v = min_v.min(a).min(b);
        max_v = max_v.max(a).max(b);
    }

    let axis_max = nice_max_value(max_v.max(1.0) * 1.14);
    let axis_min = if min_v < -0.01 {
        -nice_max_value((-min_v) * 1.15)
    } else {
        0.0
    };
    let span = (axis_max - axis_min).max(1e-6);

    let y_axis_w = 42.0;
    let x_axis_h = 24.0;
    let top_pad = 16.0;
    let plot = Rect::new(
        area.x + y_axis_w,
        plot_top + top_pad,
        (area.w - y_axis_w - 6.0).max(40.0),
        (area.bottom() - plot_top - top_pad - x_axis_h).max(40.0),
    );
    let val_to_y = |v: f64| -> f32 {
        let frac = ((v - axis_min) / span) as f32;
        plot.bottom() - frac * plot.h
    };

    // Gridlines + Y-axis labels
    let axis_st = TextStyle {
        family: t.body_family,
        weight: FontWeight::Regular,
        italic: false,
        size_pt: ctx.scaled(8.5),
        line_height: 1.15,
        letter_spacing: 0.0,
        color: t.ink_muted,
    };
    let ticks = 4usize;
    for k in 0..=ticks {
        let frac = k as f64 / ticks as f64;
        let tv = axis_min + span * frac;
        let gy = val_to_y(tv);
        let is_zero = tv.abs() < span * 0.01;
        ctx.commands.push(DrawCmd::Line {
            x1: plot.x,
            y1: gy,
            x2: plot.right(),
            y2: gy,
            stroke: if is_zero {
                Stroke::solid(t.border, 1.0)
            } else {
                Stroke::dashed(t.divider, 0.7, vec![3.0, 3.0])
            },
        });
        let txt = format_chart_num(tv, &c.unit);
        ctx.emit_text(
            &txt,
            axis_st,
            Rect::new(area.x, gy - 5.5, y_axis_w - 6.0, 12.0),
            TextAlign::Right,
            bg,
            false,
            SemanticKind::Chart,
            "wf_ytick",
            group,
            false,
            true,
        );
    }

    let step_w = plot.w / n as f32;
    let bar_w = (step_w * 0.56).clamp(16.0, 56.0);
    let val_st = TextStyle {
        family: t.body_family,
        weight: FontWeight::Bold,
        italic: false,
        size_pt: ctx.scaled(8.6),
        line_height: 1.15,
        letter_spacing: 0.0,
        color: t.ink,
    };

    for (i, &(start, end, raw, is_total)) in segs.iter().enumerate() {
        let bx = plot.x + i as f32 * step_w + (step_w - bar_w) * 0.5;
        let y_a = val_to_y(start);
        let y_b = val_to_y(end);
        let top_y = y_a.min(y_b);
        let bot_y = y_a.max(y_b);
        let bh = (bot_y - top_y).max(2.0);

        let col = if is_total {
            if i == 0 { base_col } else { total_col }
        } else if raw >= 0.0 {
            t.positive
        } else {
            t.danger
        };

        ctx.commands.push(DrawCmd::Rect {
            rect: Rect::new(bx, top_y, bar_w, bh),
            radius: 3.5,
            fill: Some(Fill::Solid(col)),
            stroke: None,
            shadow: None,
        });

        // Dashed bridge connector to next bar
        if i + 1 < n {
            let conn_y = val_to_y(end);
            let next_bx = plot.x + (i + 1) as f32 * step_w + (step_w - bar_w) * 0.5;
            ctx.commands.push(DrawCmd::Line {
                x1: bx + bar_w,
                y1: conn_y,
                x2: next_bx,
                y2: conn_y,
                stroke: Stroke::dashed(t.ink_muted.with_alpha(0.55), 0.85, vec![2.5, 2.5]),
            });
        }

        // Signed value label above bar
        let num_str = if is_total {
            format_chart_num(raw, &c.unit)
        } else if raw >= 0.0 {
            format!("+{}", format_chart_num(raw, &c.unit))
        } else {
            format!("-{}", format_chart_num(raw.abs(), &c.unit))
        };
        let lbl_col = if is_total {
            t.ink
        } else {
            Color::ensure_wcag_contrast(col, bg, 4.5)
        };
        let st = TextStyle { color: lbl_col, ..val_st };
        ctx.emit_text(
            &num_str,
            st,
            Rect::new(bx - 10.0, (top_y - 13.5).max(plot_top), bar_w + 20.0, 12.0),
            TextAlign::Center,
            bg,
            false,
            SemanticKind::Chart,
            "wf_val",
            group,
            false,
            true,
        );

        // X category label
        if let Some(cat) = c.labels.get(i) {
            ctx.emit_text(
                cat,
                axis_st,
                Rect::new(plot.x + i as f32 * step_w - 2.0, plot.bottom() + 6.0, step_w + 4.0, 16.0),
                TextAlign::Center,
                bg,
                false,
                SemanticKind::Chart,
                "wf_xlabel",
                group,
                false,
                true,
            );
        }
    }
}

/// Executive 2D Scatter / Bubble Frontier Chart.
/// `series[0]` = X coordinates, `series[1]` = Y coordinates, optional `series[2]` = bubble sizes,
/// `labels[i]` = point name.
fn render_scatter_chart(
    ctx: &mut LayoutCtx<'_>,
    c: &ChartNode,
    area: Rect,
    colors: &[Color],
    bg: Color,
    group: u32,
) {
    let t = ctx.theme;
    if c.series.len() < 2 {
        return;
    }
    let xs = &c.series[0].values;
    let ys = &c.series[1].values;
    let zs = c.series.get(2).map(|s| &s.values);
    let n = xs.len().min(ys.len());
    if n == 0 {
        return;
    }

    let x_min_raw = xs.iter().take(n).copied().fold(f64::INFINITY, f64::min);
    let x_max_raw = xs.iter().take(n).copied().fold(f64::NEG_INFINITY, f64::max);
    let y_min_raw = ys.iter().take(n).copied().fold(f64::INFINITY, f64::min);
    let y_max_raw = ys.iter().take(n).copied().fold(f64::NEG_INFINITY, f64::max);

    let x_lo = if x_min_raw >= 0.0 { 0.0 } else { x_min_raw * 1.15 };
    let x_hi = nice_max_value((x_max_raw * 1.16).max(1.0));
    let y_lo = if y_min_raw >= 0.0 { 0.0 } else { y_min_raw * 1.15 };
    let y_hi = nice_max_value((y_max_raw * 1.16).max(1.0));
    let x_span = (x_hi - x_lo).max(1e-6);
    let y_span = (y_hi - y_lo).max(1e-6);

    let y_axis_w = 42.0;
    let x_axis_h = 30.0;
    let plot = Rect::new(
        area.x + y_axis_w,
        area.y + 10.0,
        (area.w - y_axis_w - 14.0).max(50.0),
        (area.h - 10.0 - x_axis_h).max(50.0),
    );

    let map_x = |vx: f64| -> f32 { plot.x + ((vx - x_lo) / x_span) as f32 * plot.w };
    let map_y = |vy: f64| -> f32 { plot.bottom() - ((vy - y_lo) / y_span) as f32 * plot.h };

    let axis_st = TextStyle {
        family: t.body_family,
        weight: FontWeight::Regular,
        italic: false,
        size_pt: ctx.scaled(8.4),
        line_height: 1.15,
        letter_spacing: 0.0,
        color: t.ink_muted,
    };

    // Gridlines (4x4) + axes
    for k in 0..=4 {
        let f = k as f64 / 4.0;
        let gy = plot.bottom() - (f as f32) * plot.h;
        let gx = plot.x + (f as f32) * plot.w;
        ctx.commands.push(DrawCmd::Line {
            x1: plot.x,
            y1: gy,
            x2: plot.right(),
            y2: gy,
            stroke: if k == 0 {
                Stroke::solid(t.border, 1.0)
            } else {
                Stroke::dashed(t.divider, 0.7, vec![3.0, 3.0])
            },
        });
        ctx.commands.push(DrawCmd::Line {
            x1: gx,
            y1: plot.y,
            x2: gx,
            y2: plot.bottom(),
            stroke: if k == 0 {
                Stroke::solid(t.border, 1.0)
            } else {
                Stroke::dashed(t.divider, 0.65, vec![3.0, 3.0])
            },
        });
        let y_lbl = format_chart_num(y_lo + y_span * f, "");
        ctx.emit_text(
            &y_lbl,
            axis_st,
            Rect::new(area.x, gy - 5.5, y_axis_w - 6.0, 11.0),
            TextAlign::Right,
            bg,
            false,
            SemanticKind::Chart,
            "sc_ytick",
            group,
            false,
            true,
        );
        let x_lbl = format_chart_num(x_lo + x_span * f, "");
        ctx.emit_text(
            &x_lbl,
            axis_st,
            Rect::new(gx - 22.0, plot.bottom() + 4.0, 44.0, 11.0),
            TextAlign::Center,
            bg,
            false,
            SemanticKind::Chart,
            "sc_xtick",
            group,
            false,
            true,
        );
    }

    // X-axis title (series 0 name) & Y-axis indicator (series 1 name)
    let ax_title_st = TextStyle {
        weight: FontWeight::SemiBold,
        color: t.ink_secondary,
        ..axis_st
    };
    let axis_caption = format!("X: {}   ·   Y: {}", c.series[0].name, c.series[1].name);
    ctx.emit_text(
        &axis_caption,
        ax_title_st,
        Rect::new(plot.x, plot.bottom() + 17.0, plot.w, 12.0),
        TextAlign::Center,
        bg,
        false,
        SemanticKind::Chart,
        "sc_axis_caption",
        group,
        false,
        true,
    );

    let z_max = zs
        .map(|v| v.iter().copied().fold(1.0_f64, f64::max))
        .unwrap_or(1.0)
        .max(1e-6);

    let lbl_st = TextStyle {
        family: t.body_family,
        weight: FontWeight::Bold,
        italic: false,
        size_pt: ctx.scaled(8.6),
        line_height: 1.15,
        letter_spacing: 0.0,
        color: t.ink,
    };

    // Precompute bubble positions & radii so labels can avoid colliding with neighbor bubbles!
    let mut bubbles: Vec<(f32, f32, f32, Color)> = Vec::with_capacity(n);
    for i in 0..n {
        let px = map_x(xs[i]);
        let py = map_y(ys[i]);
        let r = if let Some(zv) = zs.and_then(|v| v.get(i)) {
            (((*zv / z_max).max(0.05).sqrt() as f32) * 14.0).clamp(5.5, 16.0)
        } else if i == 0 {
            7.5
        } else {
            6.0
        };
        let col = if i < colors.len() && colors.len() > 2 {
            colors[i]
        } else {
            t.chart_palette[i % t.chart_palette.len()]
        };
        bubbles.push((px, py, r, col));
    }

    for &(px, py, r, col) in &bubbles {
        // Soft translucent outer halo
        ctx.commands.push(DrawCmd::Circle {
            cx: px,
            cy: py,
            r: r + 3.5,
            fill: Some(Fill::Solid(col.with_alpha(0.18))),
            stroke: None,
            shadow: None,
        });
        ctx.commands.push(DrawCmd::Circle {
            cx: px,
            cy: py,
            r,
            fill: Some(Fill::Solid(col)),
            stroke: Some(Stroke::solid(bg, 1.4)),
            shadow: None,
        });
    }

    let mut placed_labels: Vec<Rect> = Vec::with_capacity(n);
    for (i, &(px, py, r, col)) in bubbles.iter().enumerate() {
        if let Some(name) = c.labels.get(i) {
            let tw = measure_single_line(ctx.fonts, name, &lbl_st) + 6.0;
            let lh = 12.0;
            // Candidate slots: Right, Above, Left, Below — choose first collision-free slot inside plot!
            let candidates = [
                (Rect::new(px + r + 5.0, py - 6.0, tw, lh), TextAlign::Left),
                (Rect::new(px - tw * 0.5, py - r - lh - 4.0, tw, lh), TextAlign::Center),
                (Rect::new(px - r - 5.0 - tw, py - 6.0, tw, lh), TextAlign::Right),
                (Rect::new(px - tw * 0.5, py + r + 4.0, tw, lh), TextAlign::Center),
            ];
            let mut chosen = (
                Rect::new(
                    (px + r + 5.0).min(plot.right() - tw).max(plot.x),
                    (py - 6.0).clamp(plot.y, plot.bottom() - lh),
                    tw,
                    lh,
                ),
                TextAlign::Left,
            );
            for (cand, align) in candidates {
                let in_bounds = cand.x >= plot.x - 2.0
                    && cand.right() <= plot.right() + 2.0
                    && cand.y >= plot.y - 2.0
                    && cand.bottom() <= plot.bottom() + 2.0;
                if !in_bounds {
                    continue;
                }
                let hits_bubble = bubbles.iter().enumerate().any(|(j, &(bx, by, br, _))| {
                    j != i
                        && cand
                            .intersection(Rect::new(
                                bx - br - 3.5,
                                by - br - 3.5,
                                (br + 3.5) * 2.0,
                                (br + 3.5) * 2.0,
                            ))
                            .is_some()
                });
                let hits_label = placed_labels
                    .iter()
                    .any(|prev| cand.intersection(*prev).is_some());
                if !hits_bubble && !hits_label {
                    chosen = (cand, align);
                    break;
                }
            }
            placed_labels.push(chosen.0);
            ctx.emit_text(
                name,
                TextStyle {
                    color: Color::ensure_wcag_contrast(col, bg, 4.5),
                    ..lbl_st
                },
                chosen.0,
                chosen.1,
                bg,
                false,
                SemanticKind::Chart,
                "sc_label",
                group,
                false,
                true,
            );
        }
    }
}

/// Consulting Conversion / Sales Pipeline Funnel (`chart funnel`).
fn render_funnel_chart(
    ctx: &mut LayoutCtx<'_>,
    c: &ChartNode,
    area: Rect,
    bg: Color,
    group: u32,
) {
    let Some(ser) = c.series.first() else {
        return;
    };
    let n = ser.values.len().min(c.labels.len());
    if n == 0 {
        return;
    }
    let t = ctx.theme;
    let max_val = ser
        .values
        .iter()
        .take(n)
        .copied()
        .fold(0.0_f64, f64::max)
        .max(1e-6);
    let first_val = ser.values[0].max(1e-6);

    let gap = 5.0_f32;
    let stage_h = ((area.h - gap * (n.saturating_sub(1) as f32)) / n as f32).clamp(18.0, 44.0);
    let total_h = stage_h * n as f32 + gap * (n.saturating_sub(1) as f32);
    let start_y = area.y + ((area.h - total_h) * 0.5).max(0.0);

    let label_col_w = (area.w * 0.28).clamp(84.0, 150.0);
    let pct_col_w = 54.0_f32;
    let funnel_w = (area.w - label_col_w - pct_col_w - 16.0).max(80.0);
    let funnel_cx = area.x + label_col_w + 8.0 + funnel_w * 0.5;

    let lbl_st = TextStyle {
        family: t.body_family,
        weight: FontWeight::Medium,
        italic: false,
        size_pt: ctx.scaled(9.4),
        line_height: 1.2,
        letter_spacing: 0.0,
        color: t.ink,
    };
    let val_st = TextStyle {
        family: t.body_family,
        weight: FontWeight::Bold,
        italic: false,
        size_pt: ctx.scaled(9.5),
        line_height: 1.15,
        letter_spacing: 0.0,
        color: Color::WHITE,
    };
    let pct_st = TextStyle {
        family: t.body_family,
        weight: FontWeight::Bold,
        italic: false,
        size_pt: ctx.scaled(9.0),
        line_height: 1.15,
        letter_spacing: 0.0,
        color: t.ink_muted,
    };

    for i in 0..n {
        let v = ser.values[i].max(0.0);
        let next_v = if i + 1 < n { ser.values[i + 1].max(0.0) } else { v * 0.86 };
        let top_w = (0.38 + 0.62 * ((v / max_val) as f32).clamp(0.0, 1.0)) * funnel_w;
        let bot_w = (0.34 + 0.66 * ((next_v / max_val) as f32).clamp(0.0, 1.0)) * funnel_w;
        let sy = start_y + i as f32 * (stage_h + gap);

        let raw_col = t.chart_palette[i % t.chart_palette.len()];
        let col = Color::ensure_wcag_contrast(raw_col, Color::WHITE, 4.7);
        let pts = vec![
            Point::new(funnel_cx - top_w * 0.5, sy),
            Point::new(funnel_cx + top_w * 0.5, sy),
            Point::new(funnel_cx + bot_w * 0.5, sy + stage_h),
            Point::new(funnel_cx - bot_w * 0.5, sy + stage_h),
        ];
        ctx.commands.push(DrawCmd::Polyline {
            points: pts,
            stroke: Some(Stroke::solid(bg, 1.0)),
            fill: Some(Fill::Solid(col)),
            closed: true,
        });

        // Left stage label
        ctx.emit_text(
            &c.labels[i],
            lbl_st,
            Rect::new(area.x, sy + (stage_h - 13.0) * 0.5, label_col_w - 4.0, 14.0),
            TextAlign::Right,
            bg,
            false,
            SemanticKind::Chart,
            "funnel_lbl",
            group,
            false,
            true,
        );

        // Centered stage value inside trapezoid
        let v_txt = format_chart_num(v, &c.unit);
        let fg = Color::WHITE;
        ctx.emit_text(
            &v_txt,
            TextStyle { color: fg, ..val_st },
            Rect::new(
                funnel_cx - top_w * 0.45,
                sy + (stage_h - 13.0) * 0.5,
                top_w * 0.9,
                14.0,
            ),
            TextAlign::Center,
            col,
            false,
            SemanticKind::Chart,
            "funnel_val",
            group,
            false,
            true,
        );

        // Right conversion % relative to Stage 1
        let pct = (v / first_val * 100.0).round() as i64;
        ctx.emit_text(
            &format!("{pct}%"),
            pct_st,
            Rect::new(
                area.right() - pct_col_w,
                sy + (stage_h - 13.0) * 0.5,
                pct_col_w,
                14.0,
            ),
            TextAlign::Right,
            bg,
            false,
            SemanticKind::Chart,
            "funnel_pct",
            group,
            false,
            true,
        );
    }
}

/// Multi-Axis Capability / Competitive Benchmark Spider Chart (`chart radar`).
fn render_radar_chart(
    ctx: &mut LayoutCtx<'_>,
    c: &ChartNode,
    area: Rect,
    colors: &[Color],
    bg: Color,
    group: u32,
) {
    let n = c.labels.len();
    if n < 3 || c.series.is_empty() {
        return;
    }
    let t = ctx.theme;
    let cx = area.x + area.w * 0.5;
    let cy = area.y + area.h * 0.52;
    let r = (area.w.min(area.h) * 0.37).clamp(32.0, 118.0);

    let max_val = c
        .series
        .iter()
        .flat_map(|s| s.values.iter().copied())
        .fold(0.0_f64, f64::max)
        .max(1.0);
    let nice_max = nice_max_value(max_val);

    let angle_for = |idx: usize| -> f32 { -PI * 0.5 + (idx as f32 / n as f32) * 2.0 * PI };

    // Concentric polygon grid rings (25%, 50%, 75%, 100%)
    for ring in 1..=4 {
        let rr = r * (ring as f32 / 4.0);
        let pts: Vec<Point> = (0..n)
            .map(|i| {
                let a = angle_for(i);
                Point::new(cx + rr * a.cos(), cy + rr * a.sin())
            })
            .collect();
        ctx.commands.push(DrawCmd::Polyline {
            points: pts,
            stroke: Some(Stroke::solid(
                if ring == 4 { t.divider } else { t.border },
                if ring == 4 { 1.0 } else { 0.7 },
            )),
            fill: None,
            closed: true,
        });
    }

    // Radial spokes + perimeter axis labels
    let lbl_st = TextStyle {
        family: t.body_family,
        weight: FontWeight::Medium,
        italic: false,
        size_pt: ctx.scaled(8.8),
        line_height: 1.15,
        letter_spacing: 0.0,
        color: t.ink_secondary,
    };
    for (i, label) in c.labels.iter().enumerate().take(n) {
        let a = angle_for(i);
        let px = cx + r * a.cos();
        let py = cy + r * a.sin();
        ctx.commands.push(DrawCmd::Line {
            x1: cx,
            y1: cy,
            x2: px,
            y2: py,
            stroke: Stroke::solid(t.border, 0.7),
        });

        let lr = r + 14.0;
        let lx = cx + lr * a.cos();
        let ly = cy + lr * a.sin();
        let (rx, align) = if a.cos() > 0.25 {
            (lx, TextAlign::Left)
        } else if a.cos() < -0.25 {
            (lx - 76.0, TextAlign::Right)
        } else {
            (lx - 42.0, TextAlign::Center)
        };
        let box_w = if align == TextAlign::Center { 84.0 } else { 76.0 };
        ctx.emit_text(
            label,
            lbl_st,
            Rect::new(
                rx.clamp(area.x, (area.right() - box_w).max(area.x)),
                (ly - 6.5).clamp(area.y, (area.bottom() - 14.0).max(area.y)),
                box_w,
                14.0,
            ),
            align,
            bg,
            false,
            SemanticKind::Chart,
            "radar_axis",
            group,
            false,
            true,
        );
    }

    // Multi-series translucent polygons + bold outlines + vertex dots
    for (si, ser) in c.series.iter().enumerate() {
        let col = colors[si % colors.len()];
        let pts: Vec<Point> = (0..n)
            .map(|i| {
                let v = ser.values.get(i).copied().unwrap_or(0.0).max(0.0);
                let frac = (v / nice_max).clamp(0.0, 1.0) as f32;
                let a = angle_for(i);
                Point::new(cx + r * frac * a.cos(), cy + r * frac * a.sin())
            })
            .collect();
        ctx.commands.push(DrawCmd::Polyline {
            points: pts.clone(),
            stroke: Some(Stroke::solid(col, 2.0)),
            fill: Some(Fill::Solid(col.with_alpha(0.18))),
            closed: true,
        });
        for p in pts {
            ctx.commands.push(DrawCmd::Circle {
                cx: p.x,
                cy: p.y,
                r: 3.0,
                fill: Some(Fill::Solid(col)),
                stroke: Some(Stroke::solid(bg, 1.0)),
                shadow: None,
            });
        }
    }
}
