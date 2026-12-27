//! Commercial widget layout & rendering: Bullets, KPI Cards (with sparklines), Tables & Matrices,
//! Timelines, Architecture Flow Diagrams, Syntax-Highlighted Code Blocks, Callouts, and Badges.

use crate::engine::LayoutCtx;
use kerndeck_core::{
    Color, DocKind, DrawCmd, Fill, FontFamily, FontWeight, ImageCmd, LinkAction, Point, Rect,
    SemanticKind, Stroke, TableCellRender, TableCmd, TextAlign, TextBoxCmd, TextStyle,
    inspect_image_bytes,
};
use kerndeck_dsl::*;
use kerndeck_font::{layout_text, measure_single_line};

// ─────────────────────────────────────────────────────────────────────────────
// Bullets
// ─────────────────────────────────────────────────────────────────────────────

pub fn measure_bullets_height(ctx: &LayoutCtx<'_>, b: &BulletsNode, avail_w: f32) -> f32 {
    if b.items.is_empty() {
        return 0.0;
    }
    let base_pt = b
        .size
        .unwrap_or(if ctx.doc_kind == DocKind::Report { 10.2 } else { 12.2 });
    let style = TextStyle {
        family: ctx.theme.body_family,
        weight: FontWeight::Regular,
        italic: false,
        size_pt: ctx.scaled(base_pt),
        line_height: 1.42,
        letter_spacing: 0.0,
        color: ctx.theme.ink,
    };
    let indent = if b.ordered { 20.0 } else { 14.0 };
    let text_w = (avail_w - indent).max(40.0);
    let gap = b.gap.unwrap_or(if ctx.doc_kind == DocKind::Report { 5.0 } else { 6.5 });
    let mut h = 0.0_f32;
    for (i, item) in b.items.iter().enumerate() {
        if i > 0 {
            h += gap;
        }
        let m = layout_text(ctx.fonts, item, style, text_w, TextAlign::Left, Point::default(), true);
        h += m.height;
    }
    h
}

pub fn render_bullets(
    ctx: &mut LayoutCtx<'_>,
    b: &BulletsNode,
    rect: Rect,
    parent_bg: Color,
    overlap_group: u32,
) {
    let t = ctx.theme;
    let base_pt = b
        .size
        .unwrap_or(if ctx.doc_kind == DocKind::Report { 10.2 } else { 12.2 });
    let fg = if let Some(hex) = &b.color
        && let Some(c) = Color::parse(hex)
    {
        c
    } else if parent_bg.relative_luminance() < 0.12 {
        Color::rgb(240, 245, 255)
    } else {
        t.ink
    };
    let style = TextStyle {
        family: t.body_family,
        weight: FontWeight::Regular,
        italic: false,
        size_pt: ctx.scaled(base_pt),
        line_height: 1.42,
        letter_spacing: 0.0,
        color: fg,
    };
    let indent = if b.ordered { 20.0 } else { 14.0 };
    let text_w = (rect.w - indent).max(40.0);
    let gap = b.gap.unwrap_or(if ctx.doc_kind == DocKind::Report { 5.0 } else { 6.5 });
    let marker_color = Color::ensure_wcag_contrast(t.accent, parent_bg, 3.2);
    let list_group = ctx.alloc_group();

    let mut y = rect.y;
    for (i, item) in b.items.iter().enumerate() {
        if b.ordered {
            let num_st = TextStyle {
                weight: FontWeight::Bold,
                color: marker_color,
                ..style
            };
            ctx.emit_text(
                &format!("{}.", i + 1),
                num_st,
                Rect::new(rect.x, y, indent - 3.0, style.size_pt * 1.5),
                TextAlign::Left,
                parent_bg,
                false,
                SemanticKind::BulletList,
                "bullet_num",
                list_group,
                false,
                true,
            );
        } else {
            let cy = y + style.size_pt * style.line_height * 0.48;
            ctx.commands.push(DrawCmd::Circle {
                cx: rect.x + 4.0,
                cy,
                r: (style.size_pt * 0.17).clamp(2.0, 3.0),
                fill: Some(Fill::Solid(marker_color)),
                stroke: None,
                shadow: None,
            });
        }
        let h = ctx.emit_text(
            item,
            style,
            Rect::new(rect.x + indent, y, text_w, (rect.bottom() - y).max(16.0)),
            TextAlign::Left,
            parent_bg,
            true,
            SemanticKind::BulletList,
            format!("bullet_{}", i + 1),
            list_group,
            true,
            true,
        );
        y += h + gap;
    }
    let used_h = (y - rect.y - if b.items.is_empty() { 0.0 } else { gap }).max(0.0);
    ctx.push_box(
        SemanticKind::BulletList,
        rect,
        Rect::new(rect.x, rect.y, rect.w, used_h),
        "bullets",
        overlap_group,
        true,
        true,
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// KPI Cards (with trend badges and vector sparklines)
// ─────────────────────────────────────────────────────────────────────────────

pub fn measure_kpi_height(ctx: &LayoutCtx<'_>, k: &KpiNode, avail_w: f32) -> f32 {
    let inner_w = (avail_w - 28.0).max(40.0);
    let label_st = TextStyle {
        family: ctx.theme.body_family,
        weight: FontWeight::Medium,
        italic: false,
        size_pt: ctx.scaled(if ctx.doc_kind == DocKind::Report { 9.0 } else { 10.2 }),
        line_height: 1.2,
        letter_spacing: 0.15,
        color: ctx.theme.ink_muted,
    };
    let lh = layout_text(ctx.fonts, &k.label, label_st, inner_w, TextAlign::Left, Point::default(), false)
        .height
        .max(12.0);
    let val_h = if ctx.doc_kind == DocKind::Report { 26.0 } else { 31.0 };
    let delta_h = if k.delta.is_empty() { 0.0 } else { 22.0 };
    let extra_spark = if k.spark.len() >= 2 { 10.0 } else { 0.0 };
    let extra_sub = if !k.sub.is_empty() { 13.0 } else { 0.0 };
    22.0 + lh + 5.0 + val_h + delta_h + extra_spark + extra_sub
}

pub fn render_kpi(ctx: &mut LayoutCtx<'_>, k: &KpiNode, rect: Rect, overlap_group: u32) {
    let t = ctx.theme;
    let (_, accent_fg, _) = t.tone_colors(k.tone);
    let bg = t.surface;

    ctx.commands.push(DrawCmd::Rect {
        rect,
        radius: t.card_radius,
        fill: Some(Fill::Solid(bg)),
        stroke: Some(Stroke::solid(t.border, 1.0)),
        shadow: t.card_shadow,
    });

    // Crisp left vertical accent stripe
    ctx.commands.push(DrawCmd::Rect {
        rect: Rect::new(rect.x, rect.y + 8.0, 3.5, (rect.h - 16.0).max(8.0)),
        radius: 1.75,
        fill: Some(Fill::Solid(accent_fg)),
        stroke: None,
        shadow: None,
    });

    let pad_x = 14.0;
    let pad_y = 11.0;
    let inner_x = rect.x + pad_x;
    let inner_w = (rect.w - pad_x * 2.0).max(40.0);
    let kgroup = ctx.alloc_group();

    // Label row (top — auto-sized height so narrow portrait KPI cards never overflow)
    let label_style = TextStyle {
        family: t.body_family,
        weight: FontWeight::Medium,
        italic: false,
        size_pt: ctx.scaled(if ctx.doc_kind == DocKind::Report { 9.0 } else { 10.2 }),
        line_height: 1.2,
        letter_spacing: 0.15,
        color: t.ink_muted,
    };
    let lh = ctx.emit_text(
        &k.label,
        label_style,
        Rect::new(inner_x, rect.y + pad_y, inner_w, 30.0),
        TextAlign::Left,
        bg,
        false,
        SemanticKind::Kpi,
        format!("kpi_label:{}", k.label),
        kgroup,
        false,
        true,
    );

    // Big hero KPI figure (auto-fit font size if narrow card!)
    let mut val_pt = ctx.scaled(if ctx.doc_kind == DocKind::Report { 22.0 } else { 26.0 });
    let mut val_style = TextStyle {
        family: t.heading_family,
        weight: FontWeight::Bold,
        italic: false,
        size_pt: val_pt,
        line_height: 1.12,
        letter_spacing: -0.4,
        color: t.ink,
    };
    let max_val_w = if !k.spark.is_empty() { inner_w * 0.66 } else { inner_w };
    while val_pt > 14.0 && measure_single_line(ctx.fonts, &k.value, &val_style) > max_val_w {
        val_pt -= 1.5;
        val_style.size_pt = val_pt;
    }
    let val_y = rect.y + pad_y + lh + 5.0;
    let vh = ctx.emit_text(
        &k.value,
        val_style,
        Rect::new(inner_x, val_y, max_val_w, 34.0),
        TextAlign::Left,
        bg,
        false,
        SemanticKind::Kpi,
        format!("kpi_val:{}", k.value),
        kgroup,
        false,
        true,
    );

    // Optional mini vector sparkline on right side
    if k.spark.len() >= 2 {
        let sp_w = (inner_w * 0.30).clamp(32.0, 74.0);
        let sp_h = 26.0;
        let sp_x = inner_x + inner_w - sp_w;
        let sp_y = val_y + 3.0;
        let min_v = k.spark.iter().copied().fold(f64::INFINITY, f64::min);
        let max_v = k.spark.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let span = (max_v - min_v).max(1e-6);
        let mut pts = Vec::with_capacity(k.spark.len());
        for (i, &v) in k.spark.iter().enumerate() {
            let px = sp_x + (i as f32 / (k.spark.len() - 1) as f32) * sp_w;
            let norm = ((v - min_v) / span) as f32;
            let py = sp_y + sp_h - norm * (sp_h - 4.0) - 2.0;
            pts.push(Point::new(px, py));
        }
        // Subtle area fill under sparkline
        let mut poly = pts.clone();
        poly.push(Point::new(sp_x + sp_w, sp_y + sp_h));
        poly.push(Point::new(sp_x, sp_y + sp_h));
        ctx.commands.push(DrawCmd::Polyline {
            points: poly,
            stroke: None,
            fill: Some(Fill::Solid(accent_fg.with_alpha(0.14))),
            closed: true,
        });
        ctx.commands.push(DrawCmd::Polyline {
            points: pts.clone(),
            stroke: Some(Stroke::solid(accent_fg, 1.8)),
            fill: None,
            closed: false,
        });
        if let Some(&last) = pts.last() {
            ctx.commands.push(DrawCmd::Circle {
                cx: last.x,
                cy: last.y,
                r: 2.6,
                fill: Some(Fill::Solid(accent_fg)),
                stroke: None,
                shadow: None,
            });
        }
    }

    // Bottom delta pill + optional sub caption
    let mut bottom_y = val_y + vh + 6.0;
    if !k.delta.is_empty() {
        let (pill_bg, pill_raw_fg, _) = t.tone_colors(k.tone);
        let pill_fg = Color::ensure_wcag_contrast(pill_raw_fg, pill_bg, 4.5);
        let dst = TextStyle {
            family: t.body_family,
            weight: FontWeight::Bold,
            italic: false,
            size_pt: ctx.scaled(9.2),
            line_height: 1.15,
            letter_spacing: 0.1,
            color: pill_fg,
        };
        let dw = measure_single_line(ctx.fonts, &k.delta, &dst);
        let pw = (dw + 12.0).min(inner_w);
        let pill = Rect::new(inner_x, bottom_y, pw, 17.0);
        ctx.commands.push(DrawCmd::Rect {
            rect: pill,
            radius: 8.5,
            fill: Some(Fill::Solid(pill_bg)),
            stroke: None,
            shadow: None,
        });
        ctx.emit_text(
            &k.delta,
            dst,
            Rect::new(pill.x + 6.0, pill.y + 3.0, pill.w - 12.0, 12.0),
            TextAlign::Center,
            pill_bg,
            false,
            SemanticKind::Badge,
            "kpi_delta",
            kgroup,
            false,
            true,
        );
        bottom_y += 20.0;
    }

    if !k.sub.is_empty() {
        let sst = TextStyle {
            family: t.body_family,
            weight: FontWeight::Regular,
            italic: false,
            size_pt: ctx.scaled(9.2),
            line_height: 1.25,
            letter_spacing: 0.0,
            color: t.ink_muted,
        };
        ctx.emit_text(
            &k.sub,
            sst,
            Rect::new(inner_x, bottom_y, inner_w, 15.0),
            TextAlign::Left,
            bg,
            false,
            SemanticKind::Kpi,
            "kpi_sub",
            kgroup,
            false,
            true,
        );
    }

    ctx.push_box(
        SemanticKind::Kpi,
        rect,
        rect,
        format!("kpi:{}", k.label),
        overlap_group,
        true,
        true,
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Data Tables & Comparison Matrices
// ─────────────────────────────────────────────────────────────────────────────

fn compute_table_geometry(
    ctx: &LayoutCtx<'_>,
    tbl: &TableNode,
    avail_w: f32,
) -> (Vec<f32>, Vec<f32>, f32, f32) {
    let ncols = tbl
        .headers
        .len()
        .max(tbl.rows.iter().map(Vec::len).max().unwrap_or(1))
        .max(1);
    let cell_pt = ctx.scaled(if tbl.compact || ctx.doc_kind == DocKind::Report {
        9.4
    } else {
        10.8
    });
    let pad_x = if tbl.compact { 7.0 } else { 10.0 };
    let pad_y = if tbl.compact { 5.0 } else { 7.0 };

    // Smart proportional column widths based on real content measurement!
    let measure_st = TextStyle {
        family: ctx.theme.body_family,
        weight: FontWeight::Medium,
        italic: false,
        size_pt: cell_pt,
        line_height: 1.3,
        letter_spacing: 0.0,
        color: ctx.theme.ink,
    };
    let mut raw_weights = vec![48.0_f32; ncols];
    for (c, h) in tbl.headers.iter().enumerate() {
        if c < ncols {
            let w = measure_single_line(ctx.fonts, h, &measure_st) + pad_x * 2.0 + 4.0;
            raw_weights[c] = raw_weights[c].max(w.min(avail_w * 0.42));
        }
    }
    for row in &tbl.rows {
        for (c, cell) in row.iter().enumerate() {
            if c < ncols {
                let w = measure_single_line(ctx.fonts, cell, &measure_st) + pad_x * 2.0 + 4.0;
                raw_weights[c] = raw_weights[c].max(w.min(avail_w * 0.45));
            }
        }
    }
    // Give the first column slight breathing room for feature/metric labels.
    if ncols >= 3 {
        raw_weights[0] *= 1.15;
    }
    let sum_w: f32 = raw_weights.iter().sum();
    let col_widths: Vec<f32> = raw_weights.into_iter().map(|w| avail_w * (w / sum_w)).collect();

    let mut row_heights = Vec::new();
    if !tbl.headers.is_empty() {
        let h_st = TextStyle {
            weight: FontWeight::Bold,
            ..measure_st
        };
        let mut max_h = cell_pt * 1.3;
        for (c, h) in tbl.headers.iter().enumerate() {
            let m = layout_text(
                ctx.fonts,
                h,
                h_st,
                (col_widths[c] - pad_x * 2.0).max(20.0),
                TextAlign::Left,
                Point::default(),
                false,
            );
            max_h = max_h.max(m.height);
        }
        row_heights.push(max_h + pad_y * 2.0 + 2.0);
    }
    for row in &tbl.rows {
        let mut max_h = cell_pt * 1.3;
        for (c, cell) in row.iter().enumerate() {
            if c < ncols {
                let m = layout_text(
                    ctx.fonts,
                    cell,
                    measure_st,
                    (col_widths[c] - pad_x * 2.0).max(20.0),
                    TextAlign::Left,
                    Point::default(),
                    true,
                );
                max_h = max_h.max(m.height);
            }
        }
        row_heights.push(max_h + pad_y * 2.0);
    }

    let title_h = if tbl.title.is_empty() {
        0.0
    } else {
        let tst = TextStyle {
            family: ctx.theme.heading_family,
            weight: FontWeight::Bold,
            italic: false,
            size_pt: ctx.scaled(if ctx.doc_kind == DocKind::Report { 11.2 } else { 12.5 }),
            line_height: 1.25,
            letter_spacing: -0.1,
            color: ctx.theme.ink,
        };
        let tm = layout_text(ctx.fonts, &tbl.title, tst, avail_w, TextAlign::Left, Point::default(), false);
        tm.height + 6.0
    };
    (col_widths, row_heights, title_h, cell_pt)
}

pub fn measure_table_height(ctx: &LayoutCtx<'_>, tbl: &TableNode, avail_w: f32) -> f32 {
    let (_, row_heights, title_h, _) = compute_table_geometry(ctx, tbl, avail_w);
    title_h + row_heights.iter().sum::<f32>() + 2.0
}

pub fn render_table(ctx: &mut LayoutCtx<'_>, tbl: &TableNode, rect: Rect, overlap_group: u32) {
    let t = ctx.theme;
    let (col_widths, mut row_heights, title_h, cell_pt) = compute_table_geometry(ctx, tbl, rect.w);
    // Gently breathe table row heights when extra vertical space is allocated (e.g. beside taller sibling column).
    let raw_table_h: f32 = row_heights.iter().sum();
    let avail_table_h = (rect.h - title_h).max(raw_table_h);
    if avail_table_h > raw_table_h + 4.0 && !row_heights.is_empty() {
        let extra_per_row = ((avail_table_h - raw_table_h) / row_heights.len() as f32).min(7.5);
        for rh in &mut row_heights {
            *rh += extra_per_row;
        }
    }
    let pad_x = if tbl.compact { 7.0 } else { 10.0 };
    let pad_y = if tbl.compact { 5.0 } else { 7.0 };
    let tgroup = ctx.alloc_group();

    let mut table_y = rect.y;
    if !tbl.title.is_empty() {
        let tst = TextStyle {
            family: t.heading_family,
            weight: FontWeight::Bold,
            italic: false,
            size_pt: ctx.scaled(if ctx.doc_kind == DocKind::Report { 11.2 } else { 12.5 }),
            line_height: 1.25,
            letter_spacing: -0.1,
            color: t.ink,
        };
        ctx.emit_text(
            &tbl.title,
            tst,
            Rect::new(rect.x, rect.y, rect.w, title_h),
            TextAlign::Left,
            t.bg,
            false,
            SemanticKind::Heading,
            format!("table_title:{}", tbl.title),
            tgroup,
            false,
            true,
        );
        table_y += title_h;
    }

    let total_table_h: f32 = row_heights.iter().sum();
    let table_rect = Rect::new(rect.x, table_y, rect.w, total_table_h);

    let header_bg = if t.is_dark { t.surface_soft } else { t.surface_dark };
    let header_fg = Color::WHITE;
    let hl_col = tbl.highlight_col;

    let mut rendered_rows: Vec<Vec<TableCellRender>> = Vec::new();
    let mut cur_y = table_y;
    let mut row_idx_cursor = 0usize;

    // Header row
    if !tbl.headers.is_empty() {
        let rh = row_heights[row_idx_cursor];
        let mut cells = Vec::with_capacity(col_widths.len());
        let mut cx = rect.x;
        for (c, &cw) in col_widths.iter().enumerate() {
            let txt = tbl.headers.get(c).cloned().unwrap_or_default();
            let is_hl = hl_col == Some(c);
            let bg = if is_hl { t.accent } else { header_bg };
            let fg = Color::ensure_wcag_contrast(header_fg, bg, 4.5);
            let align = if c == 0 {
                TextAlign::Left
            } else if tbl.is_matrix {
                TextAlign::Center
            } else {
                TextAlign::Left
            };
            let st = TextStyle {
                family: t.body_family,
                weight: FontWeight::Bold,
                italic: false,
                size_pt: cell_pt,
                line_height: 1.25,
                letter_spacing: 0.1,
                color: fg,
            };
            let text_w = (cw - pad_x * 2.0).max(16.0);
            let m0 = layout_text(ctx.fonts, &txt, st, text_w, align, Point::default(), false);
            let v_off = ((rh - m0.height) * 0.5).max(pad_y * 0.6);
            let m = layout_text(
                ctx.fonts,
                &txt,
                st,
                text_w,
                align,
                Point::new(cx + pad_x, cur_y + v_off),
                false,
            );
            cells.push(TableCellRender {
                text: txt.clone(),
                text_box: TextBoxCmd {
                    rect: Rect::new(cx + pad_x, cur_y + pad_y, cw - pad_x * 2.0, rh - pad_y * 2.0),
                    align,
                    lines: m.lines,
                    paragraphs: vec![txt],
                    style: st,
                    bg_color: bg,
                    link_uri: None,
                },
                fill: Some(bg),
                align,
                is_header: true,
            });
            cx += cw;
        }
        rendered_rows.push(cells);
        cur_y += rh;
        row_idx_cursor += 1;
    }

    // Column-consistent numeric alignment: right-align a column only if >= 75% of its rows
    // are pure numeric metrics (prevents jagged alignment in mixed-datatype comparison tables).
    let is_numeric_cell = |raw: &str| -> bool {
        let trimmed = raw.trim().trim_end_matches('*');
        if trimmed.is_empty() {
            return false;
        }
        let core = trimmed
            .strip_suffix("ms")
            .or_else(|| trimmed.strip_suffix("MB"))
            .or_else(|| trimmed.strip_suffix("KB"))
            .or_else(|| trimmed.strip_suffix("GB"))
            .or_else(|| trimmed.strip_suffix("TB"))
            .unwrap_or(trimmed)
            .trim();
        !core.is_empty()
            && core.chars().all(|ch| {
                ch.is_ascii_digit()
                    || matches!(ch, '.' | ',' | '%' | '$' | '€' | '¥' | '+' | '-' | '×' | 'x' | 'M' | 'B' | 'K' | ' ')
            })
            && core.chars().any(|ch| ch.is_ascii_digit())
    };
    let col_is_numeric: Vec<bool> = (0..col_widths.len())
        .map(|c| {
            if c == 0 || tbl.is_matrix || tbl.rows.is_empty() {
                return false;
            }
            let num_hits = tbl
                .rows
                .iter()
                .filter(|r| r.get(c).is_some_and(|s| is_numeric_cell(s)))
                .count();
            num_hits * 4 >= tbl.rows.len() * 3
        })
        .collect();

    // Data rows with zebra striping & comparison matrix semantic styling!
    for (r_i, row) in tbl.rows.iter().enumerate() {
        let rh = row_heights[row_idx_cursor];
        let mut cells = Vec::with_capacity(col_widths.len());
        let mut cx = rect.x;
        let zebra_bg = if r_i % 2 == 1 { t.surface_soft } else { t.surface };

        for (c, &cw) in col_widths.iter().enumerate() {
            let txt = row.get(c).cloned().unwrap_or_default();
            let is_hl = hl_col == Some(c);
            let bg = if is_hl { t.accent_soft } else { zebra_bg };

            let trimmed = txt.trim();
            let align = if c == 0 {
                TextAlign::Left
            } else if tbl.is_matrix || matches!(trimmed, "✓" | "✕" | "✗" | "◐" | "—" | "-") {
                TextAlign::Center
            } else if col_is_numeric[c] && is_numeric_cell(trimmed) {
                TextAlign::Right
            } else {
                TextAlign::Left
            };

            let (fg, weight) = if tbl.is_matrix && trimmed.starts_with('✓') {
                (Color::ensure_wcag_contrast(t.positive, bg, 4.5), FontWeight::Bold)
            } else if tbl.is_matrix && (trimmed.starts_with('✕') || trimmed.starts_with('✗')) {
                (Color::ensure_wcag_contrast(t.danger, bg, 4.5), FontWeight::Bold)
            } else if tbl.is_matrix && trimmed.starts_with('◐') {
                (Color::ensure_wcag_contrast(t.warning, bg, 4.5), FontWeight::Bold)
            } else if is_hl {
                (Color::ensure_wcag_contrast(t.accent, bg, 4.5), FontWeight::Bold)
            } else if c == 0 {
                (t.ink, FontWeight::SemiBold)
            } else {
                (t.ink_secondary, FontWeight::Regular)
            };

            let st = TextStyle {
                family: t.body_family,
                weight,
                italic: false,
                size_pt: cell_pt,
                line_height: 1.3,
                letter_spacing: 0.0,
                color: fg,
            };
            let text_w = (cw - pad_x * 2.0).max(16.0);
            let m0 = layout_text(ctx.fonts, &txt, st, text_w, align, Point::default(), true);
            let v_off = ((rh - m0.height) * 0.5).max(pad_y * 0.7);
            let m = layout_text(
                ctx.fonts,
                &txt,
                st,
                text_w,
                align,
                Point::new(cx + pad_x, cur_y + v_off),
                true,
            );
            cells.push(TableCellRender {
                text: txt.clone(),
                text_box: TextBoxCmd {
                    rect: Rect::new(cx + pad_x, cur_y + v_off, text_w, rh - pad_y),
                    align,
                    lines: m.lines,
                    paragraphs: vec![txt],
                    style: st,
                    bg_color: bg,
                    link_uri: None,
                },
                fill: Some(bg),
                align,
                is_header: false,
            });
            cx += cw;
        }
        rendered_rows.push(cells);
        cur_y += rh;
        row_idx_cursor += 1;
    }

    ctx.commands.push(DrawCmd::Table(TableCmd {
        rect: table_rect,
        col_widths,
        row_heights,
        rows: rendered_rows,
        border_color: t.border,
        border_width: 0.75,
        header_rows: usize::from(!tbl.headers.is_empty()),
        radius: 6.0,
    }));

    ctx.push_box(
        SemanticKind::Table,
        rect,
        Rect::new(rect.x, rect.y, rect.w, title_h + total_table_h),
        format!("table:{}", tbl.title),
        overlap_group,
        true,
        true,
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Timeline / Roadmap
// ─────────────────────────────────────────────────────────────────────────────

pub fn measure_timeline_height(ctx: &LayoutCtx<'_>, tl: &TimelineNode, avail_w: f32) -> f32 {
    if tl.items.is_empty() {
        return 40.0;
    }
    let title_h = if tl.title.is_empty() { 0.0 } else { 24.0 };
    if tl.vertical {
        let mut h = title_h;
        let desc_st = TextStyle {
            family: ctx.theme.body_family,
            size_pt: ctx.scaled(10.5),
            line_height: 1.35,
            ..TextStyle::default()
        };
        for item in &tl.items {
            let m = layout_text(
                ctx.fonts,
                &item.desc,
                desc_st,
                (avail_w - 110.0).max(80.0),
                TextAlign::Left,
                Point::default(),
                true,
            );
            h += 24.0 + m.height + 12.0;
        }
        h
    } else {
        let col_w = (avail_w / tl.items.len() as f32 - 12.0).max(70.0);
        let desc_st = TextStyle {
            family: ctx.theme.body_family,
            size_pt: ctx.scaled(10.2),
            line_height: 1.35,
            ..TextStyle::default()
        };
        let mut max_card = 66.0_f32;
        for item in &tl.items {
            let m = layout_text(ctx.fonts, &item.desc, desc_st, col_w - 16.0, TextAlign::Left, Point::default(), true);
            max_card = max_card.max(46.0 + m.height);
        }
        title_h + 44.0 + max_card
    }
}

pub fn render_timeline(
    ctx: &mut LayoutCtx<'_>,
    tl: &TimelineNode,
    rect: Rect,
    parent_bg: Color,
    overlap_group: u32,
) {
    if tl.items.is_empty() {
        return;
    }
    let t = ctx.theme;
    let group = ctx.alloc_group();
    let mut y = rect.y;

    if !tl.title.is_empty() {
        let tst = TextStyle {
            family: t.heading_family,
            weight: FontWeight::Bold,
            italic: false,
            size_pt: ctx.scaled(13.0),
            line_height: 1.2,
            letter_spacing: 0.0,
            color: t.ink,
        };
        ctx.emit_text(
            &tl.title,
            tst,
            Rect::new(rect.x, y, rect.w, 20.0),
            TextAlign::Left,
            parent_bg,
            false,
            SemanticKind::Heading,
            "timeline_title",
            group,
            false,
            true,
        );
        y += 24.0;
    }

    let grp_id = ctx.alloc_id("timeline");
    ctx.commands.push(DrawCmd::GroupStart {
        id: grp_id,
        label: "Timeline".to_string(),
    });

    if tl.vertical {
        let rail_x = rect.x + 84.0;
        let mut cur_y = y;
        let last_idx = tl.items.len().saturating_sub(1);
        for (i, item) in tl.items.iter().enumerate() {
            let dot_color = match item.status {
                MilestoneStatus::Done => t.positive,
                MilestoneStatus::Active => t.accent,
                MilestoneStatus::Next => t.ink_muted,
            };
            let desc_st = TextStyle {
                family: t.body_family,
                weight: FontWeight::Regular,
                italic: false,
                size_pt: ctx.scaled(10.5),
                line_height: 1.38,
                letter_spacing: 0.0,
                color: t.ink_secondary,
            };
            let text_w = (rect.right() - (rail_x + 20.0)).max(80.0);
            let dm = layout_text(ctx.fonts, &item.desc, desc_st, text_w, TextAlign::Left, Point::default(), true);
            let row_h = (22.0 + dm.height + 12.0).max(40.0);

            if i < last_idx {
                ctx.commands.push(DrawCmd::Line {
                    x1: rail_x,
                    y1: cur_y + 10.0,
                    x2: rail_x,
                    y2: cur_y + row_h + 6.0,
                    stroke: Stroke::solid(t.divider, 1.5),
                });
            }
            ctx.commands.push(DrawCmd::Circle {
                cx: rail_x,
                cy: cur_y + 8.0,
                r: 5.5,
                fill: Some(Fill::Solid(dot_color)),
                stroke: Some(Stroke::solid(t.surface, 2.0)),
                shadow: None,
            });

            // Period left of rail
            let per_st = TextStyle {
                family: t.body_family,
                weight: FontWeight::Bold,
                italic: false,
                size_pt: ctx.scaled(10.0),
                line_height: 1.2,
                letter_spacing: 0.2,
                color: Color::ensure_wcag_contrast(dot_color, parent_bg, 4.5),
            };
            ctx.emit_text(
                &item.period,
                per_st,
                Rect::new(rect.x, cur_y + 1.0, 72.0, 16.0),
                TextAlign::Right,
                parent_bg,
                false,
                SemanticKind::Timeline,
                "tl_period",
                group,
                false,
                true,
            );

            // Title + description right of rail
            let tit_st = TextStyle {
                family: t.heading_family,
                weight: FontWeight::Bold,
                italic: false,
                size_pt: ctx.scaled(11.8),
                line_height: 1.25,
                letter_spacing: 0.0,
                color: t.ink,
            };
            ctx.emit_text(
                &item.title,
                tit_st,
                Rect::new(rail_x + 18.0, cur_y, text_w, 18.0),
                TextAlign::Left,
                parent_bg,
                false,
                SemanticKind::Timeline,
                "tl_title",
                group,
                false,
                true,
            );
            ctx.emit_text(
                &item.desc,
                desc_st,
                Rect::new(rail_x + 18.0, cur_y + 18.0, text_w, dm.height + 4.0),
                TextAlign::Left,
                parent_bg,
                true,
                SemanticKind::Timeline,
                "tl_desc",
                group,
                false,
                true,
            );
            cur_y += row_h;
        }
    } else {
        let n = tl.items.len();
        let gap = 12.0;
        let card_w = (rect.w - gap * (n.saturating_sub(1) as f32)) / n as f32;
        let rail_y = y + 26.0;

        // Horizontal connector rail
        if n > 1 {
            ctx.commands.push(DrawCmd::Line {
                x1: rect.x + card_w * 0.5,
                y1: rail_y,
                x2: rect.right() - card_w * 0.5,
                y2: rail_y,
                stroke: Stroke::solid(t.divider, 2.0),
            });
        }

        let card_y = rail_y + 18.0;
        let card_h = (rect.bottom() - card_y).max(68.0);

        for (i, item) in tl.items.iter().enumerate() {
            let cx = rect.x + i as f32 * (card_w + gap);
            let mid_x = cx + card_w * 0.5;
            let dot_color = match item.status {
                MilestoneStatus::Done => t.positive,
                MilestoneStatus::Active => t.accent,
                MilestoneStatus::Next => t.ink_muted,
            };

            // Period badge above rail
            let per_st = TextStyle {
                family: t.body_family,
                weight: FontWeight::Bold,
                italic: false,
                size_pt: ctx.scaled(10.0),
                line_height: 1.2,
                letter_spacing: 0.4,
                color: Color::ensure_wcag_contrast(dot_color, parent_bg, 4.5),
            };
            ctx.emit_text(
                &item.period,
                per_st,
                Rect::new(cx, y, card_w, 16.0),
                TextAlign::Center,
                parent_bg,
                false,
                SemanticKind::Timeline,
                "tl_period",
                group,
                false,
                true,
            );

            // Node circle on rail
            if item.status == MilestoneStatus::Active {
                ctx.commands.push(DrawCmd::Circle {
                    cx: mid_x,
                    cy: rail_y,
                    r: 9.5,
                    fill: Some(Fill::Solid(dot_color.with_alpha(0.22))),
                    stroke: None,
                    shadow: None,
                });
            }
            ctx.commands.push(DrawCmd::Circle {
                cx: mid_x,
                cy: rail_y,
                r: 5.5,
                fill: Some(Fill::Solid(dot_color)),
                stroke: Some(Stroke::solid(t.surface, 2.0)),
                shadow: None,
            });

            // Milestone card below rail
            let card_rect = Rect::new(cx, card_y, card_w, card_h);
            let border = if item.status == MilestoneStatus::Active {
                t.accent
            } else {
                t.border
            };
            ctx.commands.push(DrawCmd::Rect {
                rect: card_rect,
                radius: t.card_radius * 0.8,
                fill: Some(Fill::Solid(t.surface)),
                stroke: Some(Stroke::solid(border, if item.status == MilestoneStatus::Active { 1.4 } else { 1.0 })),
                shadow: t.card_shadow,
            });

            let pad = 10.0;
            let tit_st = TextStyle {
                family: t.heading_family,
                weight: FontWeight::Bold,
                italic: false,
                size_pt: ctx.scaled(11.5),
                line_height: 1.25,
                letter_spacing: 0.0,
                color: t.ink,
            };
            let th = ctx.emit_text(
                &item.title,
                tit_st,
                Rect::new(cx + pad, card_y + pad, card_w - pad * 2.0, 28.0),
                TextAlign::Left,
                t.surface,
                false,
                SemanticKind::Timeline,
                "tl_card_title",
                group,
                false,
                true,
            );
            let desc_st = TextStyle {
                family: t.body_family,
                weight: FontWeight::Regular,
                italic: false,
                size_pt: ctx.scaled(10.0),
                line_height: 1.38,
                letter_spacing: 0.0,
                color: t.ink_secondary,
            };
            ctx.emit_text(
                &item.desc,
                desc_st,
                Rect::new(
                    cx + pad,
                    card_y + pad + th + 4.0,
                    card_w - pad * 2.0,
                    (card_h - pad * 2.0 - th - 4.0).max(16.0),
                ),
                TextAlign::Left,
                t.surface,
                true,
                SemanticKind::Timeline,
                "tl_card_desc",
                group,
                false,
                true,
            );
        }
    }

    ctx.commands.push(DrawCmd::GroupEnd);
    ctx.push_box(
        SemanticKind::Timeline,
        rect,
        Rect::new(rect.x, rect.y, rect.w, measure_timeline_height(ctx, tl, rect.w)),
        "timeline",
        overlap_group,
        true,
        true,
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Architecture / Pipeline Flow Diagrams
// ─────────────────────────────────────────────────────────────────────────────

pub fn measure_flow_height(ctx: &LayoutCtx<'_>, f: &FlowNode, avail_w: f32) -> f32 {
    if f.steps.is_empty() {
        return 40.0;
    }
    let title_h = if f.title.is_empty() { 0.0 } else { 22.0 };
    if f.vertical {
        title_h + f.steps.len() as f32 * 56.0 + (f.steps.len().saturating_sub(1) as f32) * 16.0
    } else {
        let n = f.steps.len();
        let arrow_gap = if avail_w < 600.0 { 14.0 } else { 22.0 };
        let box_w = ((avail_w - arrow_gap * (n.saturating_sub(1) as f32)) / n as f32).max(60.0);
        let pad = if avail_w < 600.0 { 8.0 } else { 10.0 };
        let inner_w = (box_w - pad * 2.0).max(36.0);
        let title_st = TextStyle {
            family: ctx.theme.heading_family,
            weight: FontWeight::Bold,
            size_pt: ctx.scaled(if ctx.doc_kind == DocKind::Report { 10.2 } else { 11.5 }),
            line_height: 1.24,
            ..TextStyle::default()
        };
        let desc_st = TextStyle {
            family: ctx.theme.body_family,
            size_pt: ctx.scaled(if ctx.doc_kind == DocKind::Report { 8.8 } else { 9.8 }),
            line_height: 1.35,
            ..TextStyle::default()
        };
        let mut max_h = 84.0_f32;
        for step in &f.steps {
            let tm = layout_text(ctx.fonts, &step.title, title_st, inner_w, TextAlign::Left, Point::default(), false);
            let dm = layout_text(ctx.fonts, &step.desc, desc_st, inner_w, TextAlign::Left, Point::default(), true);
            let hdr_h = if !step.badge.is_empty() || !step.tag.is_empty() { 22.0 } else { 0.0 };
            max_h = max_h.max(pad * 2.0 + hdr_h + tm.height + 4.0 + dm.height + 4.0);
        }
        title_h + max_h
    }
}

pub fn render_flow(
    ctx: &mut LayoutCtx<'_>,
    f: &FlowNode,
    rect: Rect,
    parent_bg: Color,
    overlap_group: u32,
) {
    if f.steps.is_empty() {
        return;
    }
    let t = ctx.theme;
    let group = ctx.alloc_group();
    let mut y = rect.y;

    if !f.title.is_empty() {
        let tst = TextStyle {
            family: t.heading_family,
            weight: FontWeight::Bold,
            italic: false,
            size_pt: ctx.scaled(12.5),
            line_height: 1.2,
            letter_spacing: 0.0,
            color: t.ink,
        };
        ctx.emit_text(
            &f.title,
            tst,
            Rect::new(rect.x, y, rect.w, 18.0),
            TextAlign::Left,
            parent_bg,
            false,
            SemanticKind::Heading,
            "flow_title",
            group,
            false,
            true,
        );
        y += 22.0;
    }

    let grp_id = ctx.alloc_id("flow");
    ctx.commands.push(DrawCmd::GroupStart {
        id: grp_id,
        label: "FlowDiagram".to_string(),
    });

    let n = f.steps.len();
    if f.vertical {
        let gap = 16.0;
        let box_h = ((rect.bottom() - y - gap * (n.saturating_sub(1) as f32)) / n as f32).max(48.0);
        for (i, step) in f.steps.iter().enumerate() {
            let by = y + i as f32 * (box_h + gap);
            let brect = Rect::new(rect.x, by, rect.w, box_h);
            draw_flow_step_box(ctx, step, brect, group);
            if i + 1 < n {
                let ax = rect.x + rect.w * 0.5;
                draw_arrow(ctx, Point::new(ax, by + box_h + 2.0), Point::new(ax, by + box_h + gap - 2.0), t.accent);
            }
        }
    } else {
        let arrow_gap = if rect.w < 600.0 { 14.0 } else { 22.0 };
        let box_w = ((rect.w - arrow_gap * (n.saturating_sub(1) as f32)) / n as f32).max(60.0);
        let box_h = (rect.bottom() - y).max(76.0);
        for (i, step) in f.steps.iter().enumerate() {
            let bx = rect.x + i as f32 * (box_w + arrow_gap);
            let brect = Rect::new(bx, y, box_w, box_h);
            draw_flow_step_box(ctx, step, brect, group);
            if i + 1 < n {
                let ay = y + box_h * 0.5;
                draw_arrow(
                    ctx,
                    Point::new(bx + box_w + 2.0, ay),
                    Point::new(bx + box_w + arrow_gap - 2.0, ay),
                    t.accent,
                );
            }
        }
    }

    ctx.commands.push(DrawCmd::GroupEnd);
    ctx.push_box(
        SemanticKind::FlowDiagram,
        rect,
        Rect::new(rect.x, rect.y, rect.w, measure_flow_height(ctx, f, rect.w)),
        "flow",
        overlap_group,
        true,
        true,
    );
}

fn draw_flow_step_box(ctx: &mut LayoutCtx<'_>, step: &FlowStep, rect: Rect, group: u32) {
    let t = ctx.theme;
    let (bg, accent_fg, border) = t.tone_colors(step.tone);
    let box_bg = if step.tone == Tone::Default { t.surface } else { bg };
    ctx.commands.push(DrawCmd::Rect {
        rect,
        radius: t.card_radius * 0.85,
        fill: Some(Fill::Solid(box_bg)),
        stroke: Some(Stroke::solid(border, 1.1)),
        shadow: t.card_shadow,
    });

    let pad = if rect.w < 135.0 { 8.0 } else { 10.0 };
    let mut y = rect.y + pad;

    // Badge + Tag top row
    if !step.badge.is_empty() || !step.tag.is_empty() {
        let mut badge_w = 0.0_f32;
        if !step.badge.is_empty() {
            let bbg = accent_fg;
            let bfg = Color::ensure_wcag_contrast(Color::WHITE, bbg, 4.5);
            let bst = TextStyle {
                family: t.body_family,
                weight: FontWeight::Bold,
                italic: false,
                size_pt: ctx.scaled(8.4),
                line_height: 1.15,
                letter_spacing: 0.2,
                color: bfg,
            };
            let bw = (measure_single_line(ctx.fonts, &step.badge, &bst) + 10.0).max(20.0);
            badge_w = bw + 4.0;
            ctx.commands.push(DrawCmd::Rect {
                rect: Rect::new(rect.x + pad, y, bw, 16.0),
                radius: 8.0,
                fill: Some(Fill::Solid(bbg)),
                stroke: None,
                shadow: None,
            });
            ctx.emit_text(
                &step.badge,
                bst,
                Rect::new(rect.x + pad + 5.0, y + 2.8, bw - 10.0, 11.0),
                TextAlign::Center,
                bbg,
                false,
                SemanticKind::Badge,
                "flow_badge",
                group,
                false,
                true,
            );
        }
        if !step.tag.is_empty() {
            let mut tag_pt = ctx.scaled(if rect.w < 135.0 { 7.6 } else { 8.4 });
            let tag_avail = (rect.w - pad * 2.0 - badge_w).max(24.0);
            let mut tst = TextStyle {
                family: FontFamily::Mono,
                weight: FontWeight::Bold,
                italic: false,
                size_pt: tag_pt,
                line_height: 1.15,
                letter_spacing: 0.0,
                color: Color::ensure_wcag_contrast(accent_fg, box_bg, 4.5),
            };
            while tag_pt > 7.5 && measure_single_line(ctx.fonts, &step.tag, &tst) > tag_avail {
                tag_pt -= 0.4;
                tst.size_pt = tag_pt;
            }
            ctx.emit_text(
                &step.tag,
                tst,
                Rect::new(rect.x + pad + badge_w, y + 2.5, tag_avail, 14.0),
                TextAlign::Right,
                box_bg,
                false,
                SemanticKind::Badge,
                "flow_tag",
                group,
                false,
                true,
            );
        }
        y += 22.0;
    }

    let fg_main = if step.tone == Tone::Dark { Color::WHITE } else { t.ink };
    let fg_sub = if step.tone == Tone::Dark { Color::rgb(190, 204, 224) } else { t.ink_secondary };

    let title_st = TextStyle {
        family: t.heading_family,
        weight: FontWeight::Bold,
        italic: false,
        size_pt: ctx.scaled(if ctx.doc_kind == DocKind::Report { 10.2 } else { 11.5 }),
        line_height: 1.24,
        letter_spacing: 0.0,
        color: fg_main,
    };
    let th = ctx.emit_text(
        &step.title,
        title_st,
        Rect::new(rect.x + pad, y, rect.w - pad * 2.0, 40.0),
        TextAlign::Left,
        box_bg,
        false,
        SemanticKind::FlowDiagram,
        "flow_step_title",
        group,
        false,
        true,
    );
    y += th + 4.0;

    let desc_st = TextStyle {
        family: t.body_family,
        weight: FontWeight::Regular,
        italic: false,
        size_pt: ctx.scaled(if ctx.doc_kind == DocKind::Report { 8.8 } else { 9.8 }),
        line_height: 1.35,
        letter_spacing: 0.0,
        color: fg_sub,
    };
    ctx.emit_text(
        &step.desc,
        desc_st,
        Rect::new(rect.x + pad, y, rect.w - pad * 2.0, (rect.bottom() - pad - y).max(14.0)),
        TextAlign::Left,
        box_bg,
        true,
        SemanticKind::FlowDiagram,
        "flow_step_desc",
        group,
        false,
        true,
    );
}

fn draw_arrow(ctx: &mut LayoutCtx<'_>, from: Point, to: Point, color: Color) {
    ctx.commands.push(DrawCmd::Line {
        x1: from.x,
        y1: from.y,
        x2: to.x,
        y2: to.y,
        stroke: Stroke::solid(color, 1.8),
    });
    let dx = to.x - from.x;
    let dy = to.y - from.y;
    let len = (dx * dx + dy * dy).sqrt().max(1e-4);
    let ux = dx / len;
    let uy = dy / len;
    let head = 5.5_f32;
    let wing = 3.5_f32;
    let p1 = Point::new(to.x - ux * head - uy * wing, to.y - uy * head + ux * wing);
    let p2 = Point::new(to.x - ux * head + uy * wing, to.y - uy * head - ux * wing);
    ctx.commands.push(DrawCmd::Polyline {
        points: vec![to, p1, p2],
        stroke: None,
        fill: Some(Fill::Solid(color)),
        closed: true,
    });
}

// ─────────────────────────────────────────────────────────────────────────────
// Syntax-Highlighted Code Block
// ─────────────────────────────────────────────────────────────────────────────

pub fn measure_code_height(ctx: &LayoutCtx<'_>, c: &CodeNode, avail_w: f32) -> f32 {
    let pt = ctx.scaled(c.size.unwrap_or(if ctx.doc_kind == DocKind::Report { 8.8 } else { 9.8 }));
    let line_h = pt * 1.42;
    let base_st = TextStyle {
        family: FontFamily::Mono,
        weight: FontWeight::Regular,
        italic: false,
        size_pt: pt,
        line_height: 1.42,
        letter_spacing: 0.0,
        color: ctx.theme.code_ink,
    };
    let code_w = (avail_w - 48.0).max(60.0);
    let mut body_h = 0.0_f32;
    for line in c.code.lines() {
        let m = layout_text(ctx.fonts, line, base_st, code_w, TextAlign::Left, Point::default(), false);
        body_h += m.height.max(line_h);
    }
    24.0 + 18.0 + body_h.max(line_h)
}

pub fn render_code(ctx: &mut LayoutCtx<'_>, c: &CodeNode, rect: Rect, overlap_group: u32) {
    let t = ctx.theme;
    let pt = ctx.scaled(c.size.unwrap_or(if ctx.doc_kind == DocKind::Report { 8.8 } else { 9.8 }));
    let line_h = pt * 1.42;
    let group = ctx.alloc_group();

    // Dark editor frame
    ctx.commands.push(DrawCmd::Rect {
        rect,
        radius: 8.0,
        fill: Some(Fill::Solid(t.code_bg)),
        stroke: Some(Stroke::solid(t.code_header_bg.lighten(0.15), 1.0)),
        shadow: t.card_shadow,
    });

    // Top chrome bar with macOS-inspired subtle dots + title/lang
    let hdr_h = 24.0;
    ctx.commands.push(DrawCmd::Rect {
        rect: Rect::new(rect.x, rect.y, rect.w, hdr_h),
        radius: 8.0,
        fill: Some(Fill::Solid(t.code_header_bg)),
        stroke: None,
        shadow: None,
    });
    // Square off bottom corners of header strip
    ctx.commands.push(DrawCmd::Rect {
        rect: Rect::new(rect.x, rect.y + hdr_h - 6.0, rect.w, 6.0),
        radius: 0.0,
        fill: Some(Fill::Solid(t.code_header_bg)),
        stroke: None,
        shadow: None,
    });
    for (i, dot) in [
        Color::rgb(248, 113, 113),
        Color::rgb(251, 191, 36),
        Color::rgb(52, 211, 153),
    ]
    .iter()
    .enumerate()
    {
        ctx.commands.push(DrawCmd::Circle {
            cx: rect.x + 13.0 + i as f32 * 11.0,
            cy: rect.y + hdr_h * 0.5,
            r: 3.2,
            fill: Some(Fill::Solid(*dot)),
            stroke: None,
            shadow: None,
        });
    }

    let hdr_label = if !c.title.is_empty() {
        format!("{} · {}", c.title, c.lang.to_uppercase())
    } else {
        c.lang.to_uppercase()
    };
    let hst = TextStyle {
        family: FontFamily::Mono,
        weight: FontWeight::Medium,
        italic: false,
        size_pt: 8.5,
        line_height: 1.2,
        letter_spacing: 0.3,
        color: Color::rgb(180, 194, 214),
    };
    ctx.emit_text(
        &hdr_label,
        hst,
        Rect::new(rect.x + 52.0, rect.y + 6.5, rect.w - 64.0, 13.0),
        TextAlign::Right,
        t.code_header_bg,
        false,
        SemanticKind::Chrome,
        "code_header",
        group,
        false,
        true,
    );

    // Render syntax-highlighted code lines
    let base_st = TextStyle {
        family: FontFamily::Mono,
        weight: FontWeight::Regular,
        italic: false,
        size_pt: pt,
        line_height: 1.42,
        letter_spacing: 0.0,
        color: t.code_ink,
    };
    let gutter_w = 24.0;
    let code_x = rect.x + 12.0 + gutter_w;
    let code_w = (rect.w - 24.0 - gutter_w).max(60.0);
    let line_count = c.code.lines().count();
    let est_body_h = line_count as f32 * line_h;
    let avail_body_h = (rect.h - hdr_h - 18.0).max(est_body_h);
    // Gentle optical vertical centering inside stretched code cards (avoids hollow bottom void)
    let top_cushion = ((avail_body_h - est_body_h) * 0.28).clamp(0.0, 22.0);
    let mut y = rect.y + hdr_h + 9.0 + top_cushion;

    for (idx, line) in c.code.lines().enumerate() {
        let ln_st = TextStyle {
            color: Color::ensure_wcag_contrast(Color::rgb(138, 156, 182), t.code_bg, 4.8),
            ..base_st
        };
        ctx.emit_text(
            &format!("{:>2}", idx + 1),
            ln_st,
            Rect::new(rect.x + 8.0, y, gutter_w - 4.0, line_h),
            TextAlign::Right,
            t.code_bg,
            false,
            SemanticKind::CodeBlock,
            "code_ln",
            group,
            false,
            true,
        );

        let segs = highlight_code_line(line, base_st, t);
        let measured = kerndeck_font::layout_rich_text(
            ctx.fonts,
            &segs,
            base_st,
            code_w,
            TextAlign::Left,
            Point::new(code_x, y),
        );
        ctx.commands.push(DrawCmd::TextBox(TextBoxCmd {
            rect: Rect::new(code_x, y, code_w, measured.height),
            align: TextAlign::Left,
            lines: measured.lines,
            paragraphs: vec![line.to_string()],
            style: base_st,
            bg_color: t.code_bg,
            link_uri: None,
        }));
        y += measured.height.max(line_h);
    }

    // Subtle terminal/editor footer bar when card has extra breathing room
    if rect.bottom() - y >= 22.0 {
        let status_y = rect.bottom() - 16.0;
        ctx.commands.push(DrawCmd::Line {
            x1: rect.x + 12.0,
            y1: status_y - 4.0,
            x2: rect.right() - 12.0,
            y2: status_y - 4.0,
            stroke: Stroke::solid(t.code_header_bg, 0.8),
        });
        let st_meta = TextStyle {
            family: FontFamily::Mono,
            weight: FontWeight::Regular,
            italic: false,
            size_pt: 7.8,
            line_height: 1.15,
            letter_spacing: 0.2,
            color: Color::ensure_wcag_contrast(Color::rgb(138, 156, 182), t.code_bg, 4.6),
        };
        let lang_tag = if c.lang.is_empty() { "TEXT" } else { c.lang.as_str() };
        ctx.emit_text(
            &format!("{} lines · {} · UTF-8", line_count, lang_tag.to_ascii_uppercase()),
            st_meta,
            Rect::new(rect.x + 14.0, status_y, rect.w - 28.0, 11.0),
            TextAlign::Right,
            t.code_bg,
            false,
            SemanticKind::Chrome,
            "code_footer",
            group,
            false,
            true,
        );
    }

    let used_h = (y - rect.y) + 9.0;
    ctx.push_box(
        SemanticKind::CodeBlock,
        rect,
        Rect::new(rect.x, rect.y, rect.w, used_h),
        format!("code:{}", c.title),
        overlap_group,
        true,
        true,
    );
}

fn highlight_code_line(
    line: &str,
    base: TextStyle,
    t: &crate::theme::Theme,
) -> Vec<kerndeck_font::RichSegment> {
    let mut out = Vec::new();
    let trimmed = line.trim_start();
    if trimmed.starts_with("//") || trimmed.starts_with('#') || trimmed.starts_with("--") {
        out.push(kerndeck_font::RichSegment {
            text: line.to_string(),
            style: TextStyle {
                color: t.code_comment,
                italic: true,
                ..base
            },
        });
        return out;
    }

    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    let mut plain = String::new();
    let flush = |plain: &mut String, out: &mut Vec<kerndeck_font::RichSegment>| {
        if !plain.is_empty() {
            out.push(kerndeck_font::RichSegment {
                text: std::mem::take(plain),
                style: base,
            });
        }
    };

    while i < chars.len() {
        // Inline comment `//` or `--` (SQL)
        if (chars[i] == '/' && i + 1 < chars.len() && chars[i + 1] == '/')
            || (chars[i] == '-' && i + 1 < chars.len() && chars[i + 1] == '-')
        {
            flush(&mut plain, &mut out);
            let rest: String = chars[i..].iter().collect();
            out.push(kerndeck_font::RichSegment {
                text: rest,
                style: TextStyle {
                    color: t.code_comment,
                    italic: true,
                    ..base
                },
            });
            return out;
        }
        // Quoted string (`"..."` or `'...'` when not a Rust lifetime like `'a`)
        if chars[i] == '"'
            || (chars[i] == '\''
                && chars[i + 1..].iter().position(|&c| c == '\'').is_some_and(|d| d >= 1))
        {
            let delim = chars[i];
            flush(&mut plain, &mut out);
            let start = i;
            i += 1;
            while i < chars.len() {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    i += 2;
                    continue;
                }
                if chars[i] == delim {
                    i += 1;
                    break;
                }
                i += 1;
            }
            out.push(kerndeck_font::RichSegment {
                text: chars[start..i].iter().collect(),
                style: TextStyle {
                    color: t.code_str,
                    ..base
                },
            });
            continue;
        }
        // Identifier / keyword / type
        if chars[i].is_ascii_alphabetic() || chars[i] == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let is_kw = matches!(
                word.as_str(),
                "fn" | "pub"
                    | "let"
                    | "mut"
                    | "struct"
                    | "enum"
                    | "impl"
                    | "trait"
                    | "where"
                    | "return"
                    | "for"
                    | "in"
                    | "if"
                    | "else"
                    | "match"
                    | "async"
                    | "await"
                    | "use"
                    | "mod"
                    | "def"
                    | "class"
                    | "import"
                    | "from"
                    | "const"
                    | "function"
                    | "export"
                    | "type"
                    | "interface"
                    | "func"
                    | "package"
                    | "defer"
                    | "SELECT"
                    | "FROM"
                    | "WHERE"
                    | "JOIN"
                    | "GROUP"
                    | "ORDER"
                    | "BY"
                    | "LIMIT"
                    | "AS"
                    | "AND"
                    | "OR"
                    | "true"
                    | "false"
                    | "None"
                    | "Some"
                    | "Ok"
                    | "Err"
                    | "slide"
                    | "doc"
                    | "grid"
                    | "row"
                    | "col"
                    | "chart"
                    | "kpi"
                    | "card"
            );
            let is_type = word.chars().next().is_some_and(|c| c.is_ascii_uppercase())
                || matches!(
                    word.as_str(),
                    "u8" | "u16" | "u32" | "u64" | "usize" | "i32" | "i64" | "f32" | "f64" | "bool" | "str"
                );
            if is_kw {
                flush(&mut plain, &mut out);
                out.push(kerndeck_font::RichSegment {
                    text: word,
                    style: TextStyle {
                        color: t.code_kw,
                        weight: FontWeight::Bold,
                        ..base
                    },
                });
            } else if is_type {
                flush(&mut plain, &mut out);
                out.push(kerndeck_font::RichSegment {
                    text: word,
                    style: TextStyle {
                        color: t.code_type,
                        ..base
                    },
                });
            } else {
                plain.push_str(&word);
            }
            continue;
        }
        // Numeric literal
        if chars[i].is_ascii_digit() {
            flush(&mut plain, &mut out);
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.' || chars[i] == '_') {
                i += 1;
            }
            out.push(kerndeck_font::RichSegment {
                text: chars[start..i].iter().collect(),
                style: TextStyle {
                    color: t.code_num,
                    ..base
                },
            });
            continue;
        }
        plain.push(chars[i]);
        i += 1;
    }
    flush(&mut plain, &mut out);
    if out.is_empty() {
        out.push(kerndeck_font::RichSegment {
            text: String::new(),
            style: base,
        });
    }
    out
}

// ─────────────────────────────────────────────────────────────────────────────
// Callout & Badge
// ─────────────────────────────────────────────────────────────────────────────

pub fn measure_callout_height(ctx: &LayoutCtx<'_>, c: &CalloutNode, avail_w: f32) -> f32 {
    let inner_w = (avail_w - 30.0).max(60.0);
    let body_st = TextStyle {
        family: ctx.theme.body_family,
        size_pt: ctx.scaled(if ctx.doc_kind == DocKind::Report { 10.0 } else { 11.8 }),
        line_height: 1.42,
        ..TextStyle::default()
    };
    let m = layout_text(ctx.fonts, &c.text, body_st, inner_w, TextAlign::Left, Point::default(), true);
    let title_h = if c.title.is_empty() { 0.0 } else { 18.0 };
    20.0 + title_h + m.height
}

pub fn render_callout(ctx: &mut LayoutCtx<'_>, c: &CalloutNode, rect: Rect, overlap_group: u32) {
    let t = ctx.theme;
    let (bg, accent_fg, border) = t.tone_colors(if c.tone == Tone::Default { Tone::Accent } else { c.tone });
    let group = ctx.alloc_group();

    ctx.commands.push(DrawCmd::Rect {
        rect,
        radius: 8.0,
        fill: Some(Fill::Solid(bg)),
        stroke: Some(Stroke::solid(border, 0.8)),
        shadow: None,
    });
    // Inset left vertical accent bar cleanly inside rounded callout frame
    ctx.commands.push(DrawCmd::Rect {
        rect: Rect::new(rect.x + 1.0, rect.y + 5.0, 3.8, (rect.h - 10.0).max(8.0)),
        radius: 1.9,
        fill: Some(Fill::Solid(accent_fg)),
        stroke: None,
        shadow: None,
    });

    let inner_x = rect.x + 15.0;
    let inner_w = (rect.w - 27.0).max(50.0);
    let mut y = rect.y + 10.0;

    if !c.title.is_empty() {
        let tst = TextStyle {
            family: t.heading_family,
            weight: FontWeight::Bold,
            italic: false,
            size_pt: ctx.scaled(11.0),
            line_height: 1.2,
            letter_spacing: 0.2,
            color: Color::ensure_wcag_contrast(accent_fg, bg, 4.5),
        };
        let th = ctx.emit_text(
            &c.title,
            tst,
            Rect::new(inner_x, y, inner_w, 16.0),
            TextAlign::Left,
            bg,
            false,
            SemanticKind::Callout,
            "callout_title",
            group,
            false,
            true,
        );
        y += th + 3.0;
    }

    let body_st = TextStyle {
        family: t.body_family,
        weight: FontWeight::Regular,
        italic: false,
        size_pt: ctx.scaled(if ctx.doc_kind == DocKind::Report { 10.0 } else { 11.8 }),
        line_height: 1.42,
        letter_spacing: 0.0,
        color: Color::ensure_wcag_contrast(t.ink, bg, 4.5),
    };
    let bh = ctx.emit_text(
        &c.text,
        body_st,
        Rect::new(inner_x, y, inner_w, (rect.bottom() - 8.0 - y).max(16.0)),
        TextAlign::Left,
        bg,
        true,
        SemanticKind::Callout,
        "callout_body",
        group,
        false,
        true,
    );

    ctx.push_box(
        SemanticKind::Callout,
        rect,
        Rect::new(rect.x, rect.y, rect.w, (y - rect.y) + bh + 10.0),
        "callout",
        overlap_group,
        true,
        true,
    );
}

pub fn render_badge(ctx: &mut LayoutCtx<'_>, b: &BadgeNode, rect: Rect, overlap_group: u32) {
    let t = ctx.theme;
    let (bg, raw_fg, border) = t.tone_colors(b.tone);
    let fg = Color::ensure_wcag_contrast(raw_fg, bg, 4.5);
    let st = TextStyle {
        family: t.body_family,
        weight: FontWeight::Bold,
        italic: false,
        size_pt: ctx.scaled(9.5),
        line_height: 1.15,
        letter_spacing: 0.5,
        color: fg,
    };
    let tw = measure_single_line(ctx.fonts, &b.text, &st);
    let pill = Rect::new(rect.x, rect.y, (tw + 18.0).min(rect.w), 21.0);
    ctx.commands.push(DrawCmd::Rect {
        rect: pill,
        radius: 10.5,
        fill: Some(Fill::Solid(bg)),
        stroke: Some(Stroke::solid(border, 0.8)),
        shadow: None,
    });
    ctx.emit_text(
        &b.text,
        st,
        Rect::new(pill.x + 9.0, pill.y + 4.5, pill.w - 18.0, 12.0),
        TextAlign::Center,
        bg,
        false,
        SemanticKind::Badge,
        "badge",
        overlap_group,
        true,
        true,
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Native PNG / JPEG Image Widget
// ─────────────────────────────────────────────────────────────────────────────

fn resolve_image_path(base_dir: Option<&str>, raw_path: &str) -> std::path::PathBuf {
    let p = std::path::Path::new(raw_path);
    if p.is_absolute() || p.exists() {
        return p.to_path_buf();
    }
    if let Some(dir) = base_dir {
        let joined = std::path::Path::new(dir).join(p);
        if joined.exists() {
            return joined;
        }
    }
    p.to_path_buf()
}

pub fn measure_image_height(ctx: &LayoutCtx<'_>, img: &ImageNode, avail_w: f32) -> f32 {
    let cap_h = if !img.caption.is_empty() { 18.0 } else { 0.0 };
    if let Some(h) = img.height {
        return h + cap_h;
    }
    let resolved = resolve_image_path(ctx.base_dir, &img.path);
    if let Ok(bytes) = std::fs::read(&resolved)
        && let Ok(info) = inspect_image_bytes(&bytes)
    {
        let ar = info.width as f32 / info.height.max(1) as f32;
        let ideal = (avail_w / ar).clamp(90.0, 260.0);
        return ideal + cap_h;
    }
    180.0 + cap_h
}

pub fn render_image(
    ctx: &mut LayoutCtx<'_>,
    img: &ImageNode,
    rect: Rect,
    parent_bg: Color,
    overlap_group: u32,
) {
    let t = ctx.theme;
    let cap_h = if !img.caption.is_empty() { 18.0 } else { 0.0 };
    let img_rect = Rect::new(rect.x, rect.y, rect.w, (rect.h - cap_h).max(40.0));
    let radius = img.radius.unwrap_or(t.card_radius);
    let resolved = resolve_image_path(ctx.base_dir, &img.path);

    let mut cap_anchor_y = img_rect.bottom() + 4.0;
    if let Ok(bytes) = std::fs::read(&resolved)
        && let Ok(info) = inspect_image_bytes(&bytes)
    {
        let (fitted_dest, _) =
            kerndeck_core::compute_image_fit(img_rect, info.width, info.height, img.fit);
        cap_anchor_y = (fitted_dest.bottom() + 6.0).min(img_rect.bottom() + 4.0);
        ctx.commands.push(DrawCmd::Image(ImageCmd {
            rect: img_rect,
            radius,
            fit: img.fit,
            format: info.format,
            pixel_w: info.width,
            pixel_h: info.height,
            bytes,
            border: Some(Stroke::solid(t.border, 0.9)),
            shadow: t.card_shadow,
            alt: if img.caption.is_empty() {
                img.path.clone()
            } else {
                img.caption.clone()
            },
        }));
    } else {
        // Graceful missing-image placeholder frame
        ctx.commands.push(DrawCmd::Rect {
            rect: img_rect,
            radius,
            fill: Some(Fill::Solid(t.surface_soft)),
            stroke: Some(Stroke::dashed(t.border, 1.2, vec![5.0, 4.0])),
            shadow: None,
        });
        let ph_style = TextStyle {
            family: t.body_family,
            weight: FontWeight::Medium,
            italic: false,
            size_pt: ctx.scaled(10.0),
            line_height: 1.3,
            letter_spacing: 0.0,
            color: t.ink_muted,
        };
        ctx.emit_text(
            &format!("[Image not found: {}]", img.path),
            ph_style,
            Rect::new(
                img_rect.x + 12.0,
                img_rect.y + img_rect.h * 0.5 - 8.0,
                (img_rect.w - 24.0).max(40.0),
                20.0,
            ),
            TextAlign::Center,
            t.surface_soft,
            false,
            SemanticKind::Image,
            "image_placeholder",
            overlap_group,
            false,
            true,
        );
    }

    if !img.caption.is_empty() {
        let cap_style = TextStyle {
            family: t.body_family,
            weight: FontWeight::Regular,
            italic: true,
            size_pt: ctx.scaled(9.2),
            line_height: 1.25,
            letter_spacing: 0.0,
            color: t.ink_muted,
        };
        ctx.emit_text(
            &img.caption,
            cap_style,
            Rect::new(rect.x, cap_anchor_y, rect.w, 14.0),
            TextAlign::Center,
            parent_bg,
            true,
            SemanticKind::Image,
            "image_caption",
            overlap_group,
            false,
            true,
        );
    }

    ctx.push_box(
        SemanticKind::Image,
        rect,
        rect,
        format!("image:{}", img.path),
        overlap_group,
        true,
        true,
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Executive Pull-Quote Widget
// ─────────────────────────────────────────────────────────────────────────────

pub fn measure_quote_height(ctx: &LayoutCtx<'_>, q: &QuoteNode, avail_w: f32) -> f32 {
    let inner_w = (avail_w - 44.0).max(80.0);
    let q_style = TextStyle {
        family: ctx.theme.heading_family,
        weight: FontWeight::Medium,
        italic: true,
        size_pt: ctx.scaled(if ctx.doc_kind == DocKind::Report { 11.5 } else { 13.5 }),
        line_height: 1.42,
        letter_spacing: 0.0,
        color: ctx.theme.ink,
    };
    let m = layout_text(ctx.fonts, &q.text, q_style, inner_w, TextAlign::Left, Point::default(), true);
    let attr_h = if !q.author.is_empty() || !q.role.is_empty() { 20.0 } else { 0.0 };
    26.0 + m.height + attr_h
}

pub fn render_quote(ctx: &mut LayoutCtx<'_>, q: &QuoteNode, rect: Rect, overlap_group: u32) {
    let t = ctx.theme;
    let (bg, raw_fg, border) = t.tone_colors(q.tone);
    let accent_fg = Color::ensure_wcag_contrast(raw_fg, bg, 4.5);
    let group = ctx.alloc_group();

    ctx.commands.push(DrawCmd::Rect {
        rect,
        radius: t.card_radius,
        fill: Some(Fill::Solid(bg)),
        stroke: Some(Stroke::solid(border, 0.9)),
        shadow: t.card_shadow,
    });
    // Crisp left editorial accent bar inset cleanly inside corner radii
    ctx.commands.push(DrawCmd::Rect {
        rect: Rect::new(rect.x + 1.5, rect.y + 8.0, 3.5, (rect.h - 16.0).max(12.0)),
        radius: 1.75,
        fill: Some(Fill::Solid(raw_fg)),
        stroke: None,
        shadow: None,
    });

    let inner_x = rect.x + 32.0;
    let inner_w = (rect.w - 46.0).max(60.0);
    let q_style = TextStyle {
        family: t.heading_family,
        weight: FontWeight::Medium,
        italic: true,
        size_pt: ctx.scaled(if ctx.doc_kind == DocKind::Report { 11.5 } else { 13.5 }),
        line_height: 1.42,
        letter_spacing: 0.0,
        color: t.ink,
    };
    let q_pre = layout_text(ctx.fonts, &q.text, q_style, inner_w, TextAlign::Left, Point::default(), true);
    let attr_block_h = if !q.author.is_empty() || !q.role.is_empty() { 23.0 } else { 0.0 };
    let content_h = q_pre.height + attr_block_h;
    let top_y = rect.y + ((rect.h - content_h) * 0.5).max(12.0);

    // Oversized decorative quotation mark
    let mark_st = TextStyle {
        family: FontFamily::Serif,
        weight: FontWeight::Bold,
        italic: false,
        size_pt: ctx.scaled(28.0),
        line_height: 1.05,
        letter_spacing: 0.0,
        color: accent_fg,
    };
    ctx.emit_text(
        "“",
        mark_st,
        Rect::new(rect.x + 13.0, (top_y - 7.0).max(rect.y + 4.0), 20.0, 34.0),
        TextAlign::Left,
        bg,
        false,
        SemanticKind::Chrome,
        "quote_mark",
        group,
        false,
        true,
    );

    let qh = ctx.emit_text(
        &q.text,
        q_style,
        Rect::new(inner_x, top_y, inner_w, (rect.bottom() - top_y - 10.0).max(18.0)),
        TextAlign::Left,
        bg,
        true,
        SemanticKind::Callout,
        "quote_body",
        group,
        false,
        true,
    );

    let mut total_h = (top_y - rect.y) + qh + 10.0;
    if !q.author.is_empty() || !q.role.is_empty() {
        let attr_txt = if !q.author.is_empty() && !q.role.is_empty() {
            format!("— **{}**, {}", q.author, q.role)
        } else if !q.author.is_empty() {
            format!("— **{}**", q.author)
        } else {
            format!("— {}", q.role)
        };
        let attr_st = TextStyle {
            family: t.body_family,
            weight: FontWeight::Regular,
            italic: false,
            size_pt: ctx.scaled(10.0),
            line_height: 1.25,
            letter_spacing: 0.0,
            color: accent_fg,
        };
        let ah = ctx.emit_text(
            &attr_txt,
            attr_st,
            Rect::new(inner_x, top_y + qh + 8.0, inner_w, 16.0),
            TextAlign::Left,
            bg,
            true,
            SemanticKind::Body,
            "quote_author",
            group,
            false,
            true,
        );
        total_h += ah + 8.0;
    }

    ctx.push_box(
        SemanticKind::Callout,
        rect,
        Rect::new(rect.x, rect.y, rect.w, total_h),
        "quote",
        overlap_group,
        true,
        true,
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Executive Metric Progress Bars Widget
// ─────────────────────────────────────────────────────────────────────────────

pub fn measure_progress_height(ctx: &LayoutCtx<'_>, p: &ProgressNode, _avail_w: f32) -> f32 {
    let title_h = if !p.title.is_empty() { 24.0 } else { 0.0 };
    let per_item = if ctx.doc_kind == DocKind::Report { 28.0 } else { 32.0 };
    24.0 + title_h + p.items.len() as f32 * per_item
}

pub fn render_progress(ctx: &mut LayoutCtx<'_>, p: &ProgressNode, rect: Rect, overlap_group: u32) {
    let t = ctx.theme;
    let bg = t.surface;
    let group = ctx.alloc_group();

    let grp_id = ctx.alloc_id("progress");
    ctx.commands.push(DrawCmd::GroupStart {
        id: grp_id,
        label: if p.title.is_empty() {
            "Progress".to_string()
        } else {
            format!("Progress: {}", p.title)
        },
    });
    ctx.commands.push(DrawCmd::Rect {
        rect,
        radius: t.card_radius,
        fill: Some(Fill::Solid(bg)),
        stroke: Some(Stroke::solid(t.border, 1.0)),
        shadow: t.card_shadow,
    });

    let pad_x = 14.0;
    let inner_w = (rect.w - pad_x * 2.0).max(60.0);
    let mut y = rect.y + 12.0;

    if !p.title.is_empty() {
        let tst = TextStyle {
            family: t.heading_family,
            weight: FontWeight::Bold,
            italic: false,
            size_pt: ctx.scaled(if ctx.doc_kind == DocKind::Report { 11.2 } else { 12.2 }),
            line_height: 1.2,
            letter_spacing: -0.1,
            color: t.ink,
        };
        let th = ctx.emit_text(
            &p.title,
            tst,
            Rect::new(rect.x + pad_x, y, inner_w, 18.0),
            TextAlign::Left,
            bg,
            false,
            SemanticKind::Heading,
            "progress_title",
            group,
            false,
            true,
        );
        y += th + 8.0;
    }

    let lbl_st = TextStyle {
        family: t.body_family,
        weight: FontWeight::Medium,
        italic: false,
        size_pt: ctx.scaled(if ctx.doc_kind == DocKind::Report { 9.5 } else { 10.2 }),
        line_height: 1.2,
        letter_spacing: 0.0,
        color: t.ink,
    };
    let val_st = TextStyle {
        weight: FontWeight::Bold,
        ..lbl_st
    };

    let n = p.items.len().max(1);
    let avail_h = (rect.bottom() - 12.0 - y).max(24.0);
    let row_step = (avail_h / n as f32).clamp(24.0, 38.0);
    let track_h = 7.5;

    for it in &p.items {
        let (_, tone_fg, _) = t.tone_colors(it.tone);
        let disp = if !it.display.is_empty() {
            it.display.clone()
        } else {
            format!("{:.0}%", (it.value / it.max.max(1e-6) * 100.0).clamp(0.0, 999.0))
        };
        let disp_w = measure_single_line(ctx.fonts, &disp, &val_st) + 8.0;

        ctx.emit_text(
            &it.label,
            lbl_st,
            Rect::new(rect.x + pad_x, y, (inner_w - disp_w).max(40.0), 14.0),
            TextAlign::Left,
            bg,
            false,
            SemanticKind::Chart,
            "progress_label",
            group,
            false,
            true,
        );
        ctx.emit_text(
            &disp,
            TextStyle {
                color: Color::ensure_wcag_contrast(tone_fg, bg, 4.5),
                ..val_st
            },
            Rect::new(rect.x + pad_x + inner_w - disp_w, y, disp_w, 14.0),
            TextAlign::Right,
            bg,
            false,
            SemanticKind::Chart,
            "progress_val",
            group,
            false,
            true,
        );

        let track_y = y + 15.0;
        ctx.commands.push(DrawCmd::Rect {
            rect: Rect::new(rect.x + pad_x, track_y, inner_w, track_h),
            radius: track_h * 0.5,
            fill: Some(Fill::Solid(t.surface_soft)),
            stroke: None,
            shadow: None,
        });
        let frac = (it.value / it.max.max(1e-6)).clamp(0.0, 1.0) as f32;
        let fill_w = (inner_w * frac).max(if frac > 0.0 { track_h } else { 0.0 });
        if fill_w > 0.5 {
            ctx.commands.push(DrawCmd::Rect {
                rect: Rect::new(rect.x + pad_x, track_y, fill_w, track_h),
                radius: track_h * 0.5,
                fill: Some(Fill::Solid(tone_fg)),
                stroke: None,
                shadow: None,
            });
        }
        y += row_step;
    }

    ctx.commands.push(DrawCmd::GroupEnd);
    ctx.push_box(
        SemanticKind::Chart,
        rect,
        Rect::new(rect.x, rect.y, rect.w, (y - rect.y + 6.0).min(rect.h)),
        "progress",
        overlap_group,
        true,
        true,
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Clickable Editorial Table of Contents (`toc`) & Source Footnote (`footnote`)
// ─────────────────────────────────────────────────────────────────────────────

pub fn measure_toc_height(ctx: &LayoutCtx<'_>, toc: &TocNode, _avail_w: f32) -> f32 {
    let title_h = if !toc.title.is_empty() { 26.0 } else { 0.0 };
    let count = ctx.toc_entries.len().max(1);
    let row_h = if ctx.doc_kind == DocKind::Report { 21.0 } else { 24.0 };
    24.0 + title_h + count as f32 * row_h
}

pub fn render_toc(ctx: &mut LayoutCtx<'_>, toc: &TocNode, rect: Rect, overlap_group: u32) {
    let t = ctx.theme;
    let bg = t.surface;
    let group = ctx.alloc_group();

    ctx.commands.push(DrawCmd::Rect {
        rect,
        radius: t.card_radius,
        fill: Some(Fill::Solid(bg)),
        stroke: Some(Stroke::solid(t.border, 1.0)),
        shadow: t.card_shadow,
    });

    let pad_x = 16.0;
    let inner_w = (rect.w - pad_x * 2.0).max(80.0);
    let mut y = rect.y + 13.0;

    if !toc.title.is_empty() {
        let tst = TextStyle {
            family: t.heading_family,
            weight: FontWeight::Bold,
            italic: false,
            size_pt: ctx.scaled(if ctx.doc_kind == DocKind::Report { 12.0 } else { 13.0 }),
            line_height: 1.2,
            letter_spacing: -0.1,
            color: t.ink,
        };
        let th = ctx.emit_text(
            &toc.title,
            tst,
            Rect::new(rect.x + pad_x, y, inner_w, 19.0),
            TextAlign::Left,
            bg,
            false,
            SemanticKind::Heading,
            "toc_title",
            group,
            false,
            true,
        );
        y += th + 8.0;
    }

    let entries: Vec<(usize, String, String)> = ctx
        .toc_entries
        .iter()
        .map(|e| (e.page_index, e.kicker.clone(), e.title.clone()))
        .collect();
    let row_st = TextStyle {
        family: t.body_family,
        weight: FontWeight::Medium,
        italic: false,
        size_pt: ctx.scaled(if ctx.doc_kind == DocKind::Report { 9.8 } else { 10.6 }),
        line_height: 1.25,
        letter_spacing: 0.0,
        color: t.ink,
    };
    let page_st = TextStyle {
        weight: FontWeight::Bold,
        color: Color::ensure_wcag_contrast(t.accent, bg, 4.5),
        ..row_st
    };
    let entry_count = entries.len().max(1) as f32;
    let avail_list_h = (rect.bottom() - 12.0 - y).max(24.0);
    let base_row_h = if ctx.doc_kind == DocKind::Report { 22.0 } else { 26.0 };
    let row_h = (avail_list_h / entry_count).clamp(base_row_h, 40.0);

    for (idx, (target_page, _kicker, title)) in entries.into_iter().enumerate() {
        if y + 14.0 > rect.bottom() - 8.0 {
            break;
        }
        let label = format!("{:02}   {}", idx + 1, title);
        let pg_str = format!("{}", target_page + 1);
        let title_w = measure_single_line(ctx.fonts, &label, &row_st).min(inner_w - 42.0);
        let pg_w = measure_single_line(ctx.fonts, &pg_str, &page_st) + 6.0;

        ctx.emit_text(
            &label,
            row_st,
            Rect::new(rect.x + pad_x, y, (inner_w - pg_w - 8.0).max(60.0), 15.0),
            TextAlign::Left,
            bg,
            false,
            SemanticKind::Body,
            "toc_item",
            group,
            false,
            true,
        );
        // Subtle dotted leader between title and page number
        let leader_x0 = rect.x + pad_x + title_w + 8.0;
        let leader_x1 = rect.x + pad_x + inner_w - pg_w - 6.0;
        if leader_x1 > leader_x0 + 10.0 {
            ctx.commands.push(DrawCmd::Line {
                x1: leader_x0,
                y1: y + 9.0,
                x2: leader_x1,
                y2: y + 9.0,
                stroke: Stroke::dashed(t.divider, 0.75, vec![1.5, 3.0]),
            });
        }
        ctx.emit_text(
            &pg_str,
            page_st,
            Rect::new(rect.x + pad_x + inner_w - pg_w, y, pg_w, 15.0),
            TextAlign::Right,
            bg,
            false,
            SemanticKind::Chrome,
            "toc_page",
            group,
            false,
            true,
        );
        // Register native clickable internal PDF jump!
        ctx.push_link(
            Rect::new(rect.x + pad_x, y - 1.0, inner_w, row_h - 3.0),
            LinkAction::GoToPage(target_page),
        );
        y += row_h;
    }

    ctx.push_box(
        SemanticKind::Card,
        rect,
        Rect::new(rect.x, rect.y, rect.w, (y - rect.y + 8.0).min(rect.h)),
        "toc",
        overlap_group,
        true,
        true,
    );
}

pub fn measure_footnote_height(ctx: &LayoutCtx<'_>, f: &FootnoteNode, avail_w: f32) -> f32 {
    let st = TextStyle {
        family: ctx.theme.body_family,
        weight: FontWeight::Regular,
        italic: true,
        size_pt: ctx.scaled(8.6),
        line_height: 1.32,
        letter_spacing: 0.0,
        color: ctx.theme.ink_muted,
    };
    let m = layout_text(ctx.fonts, &f.text, st, avail_w, TextAlign::Left, Point::default(), true);
    m.height + 10.0
}

pub fn render_footnote(
    ctx: &mut LayoutCtx<'_>,
    f: &FootnoteNode,
    rect: Rect,
    parent_bg: Color,
    overlap_group: u32,
) {
    let t = ctx.theme;
    ctx.commands.push(DrawCmd::Line {
        x1: rect.x,
        y1: rect.y + 1.0,
        x2: rect.x + (rect.w * 0.28).clamp(60.0, 140.0),
        y2: rect.y + 1.0,
        stroke: Stroke::solid(t.divider, 0.8),
    });
    let st = TextStyle {
        family: t.body_family,
        weight: FontWeight::Regular,
        italic: true,
        size_pt: ctx.scaled(8.6),
        line_height: 1.32,
        letter_spacing: 0.0,
        color: t.ink_muted,
    };
    ctx.emit_text(
        &f.text,
        st,
        Rect::new(rect.x, rect.y + 6.0, rect.w, (rect.h - 6.0).max(14.0)),
        TextAlign::Left,
        parent_bg,
        true,
        SemanticKind::Chrome,
        "footnote",
        overlap_group,
        true,
        true,
    );
}

pub fn measure_gantt_height(ctx: &LayoutCtx<'_>, g: &GanttNode, _avail_w: f32) -> f32 {
    let hdr = if g.title.is_empty() { 38.0 } else { 62.0 };
    let row_h = ctx.scaled(26.0);
    hdr + g.tasks.len().max(1) as f32 * row_h + 14.0
}

pub fn render_gantt(
    ctx: &mut LayoutCtx<'_>,
    g: &GanttNode,
    rect: Rect,
    overlap_group: u32,
) {
    let t = ctx.theme;
    let bg = t.surface;
    let group = ctx.alloc_group();
    let grp_id = ctx.alloc_id("gantt");
    ctx.commands.push(DrawCmd::GroupStart {
        id: grp_id,
        label: format!("Gantt: {}", g.title),
    });
    ctx.commands.push(DrawCmd::Rect {
        rect,
        radius: t.card_radius,
        fill: Some(Fill::Solid(bg)),
        stroke: Some(Stroke::solid(t.border, 1.0)),
        shadow: t.card_shadow,
    });

    let pad = 14.0;
    let mut y = rect.y + 12.0;
    if !g.title.is_empty() {
        let ts = TextStyle {
            family: t.heading_family,
            weight: FontWeight::Bold,
            italic: false,
            size_pt: ctx.scaled(12.0),
            line_height: 1.2,
            letter_spacing: -0.1,
            color: t.ink,
        };
        let th = ctx.emit_text(
            &g.title,
            ts,
            Rect::new(rect.x + pad, y, rect.w - pad * 2.0, 20.0),
            TextAlign::Left,
            bg,
            false,
            SemanticKind::Heading,
            "gantt_title",
            group,
            false,
            true,
        );
        y += th + 6.0;
    }

    let cols = g.columns.len().max(1);
    let name_w = ((rect.w - pad * 2.0) * 0.30).clamp(110.0, 200.0);
    let track_x = rect.x + pad + name_w + 8.0;
    let track_w = (rect.right() - pad - track_x).max(100.0);
    let col_w = track_w / cols as f32;

    // Header bar
    let col_hdr_h = 20.0;
    ctx.commands.push(DrawCmd::Rect {
        rect: Rect::new(rect.x + pad, y, rect.w - pad * 2.0, col_hdr_h),
        radius: 4.0,
        fill: Some(Fill::Solid(t.surface_soft)),
        stroke: None,
        shadow: None,
    });
    let ch_st = TextStyle {
        family: t.body_family,
        weight: FontWeight::Bold,
        italic: false,
        size_pt: ctx.scaled(9.2).max(8.5),
        line_height: 1.15,
        letter_spacing: 0.3,
        color: t.ink_secondary,
    };
    ctx.emit_text(
        "Workstream",
        ch_st,
        Rect::new(rect.x + pad + 6.0, y + 4.0, name_w - 8.0, 13.0),
        TextAlign::Left,
        t.surface_soft,
        false,
        SemanticKind::Timeline,
        "gantt_hdr_name",
        group,
        false,
        true,
    );
    for (ci, col_lbl) in g.columns.iter().enumerate() {
        let cx = track_x + ci as f32 * col_w;
        ctx.emit_text(
            col_lbl,
            ch_st,
            Rect::new(cx, y + 4.0, col_w, 13.0),
            TextAlign::Center,
            t.surface_soft,
            false,
            SemanticKind::Timeline,
            "gantt_hdr_col",
            group,
            false,
            true,
        );
    }
    y += col_hdr_h + 4.0;

    let n = g.tasks.len().max(1);
    let avail_rows_h = (rect.bottom() - 10.0 - y).max(24.0);
    let row_h = (avail_rows_h / n as f32).clamp(20.0, 34.0);
    let max_span = (cols as f32).max(1.0);

    // Vertical column guide lines
    for ci in 0..=cols {
        let gx = track_x + ci as f32 * col_w;
        ctx.commands.push(DrawCmd::Line {
            x1: gx,
            y1: y,
            x2: gx,
            y2: y + row_h * n as f32,
            stroke: Stroke::dashed(t.border, 0.7, vec![2.5, 2.5]),
        });
    }

    let name_st = TextStyle {
        family: t.body_family,
        weight: FontWeight::Medium,
        italic: false,
        size_pt: ctx.scaled(9.4),
        line_height: 1.15,
        letter_spacing: 0.0,
        color: t.ink,
    };
    let bar_lbl_st = TextStyle {
        family: t.body_family,
        weight: FontWeight::Bold,
        italic: false,
        size_pt: ctx.scaled(8.8).max(8.2),
        line_height: 1.15,
        letter_spacing: 0.0,
        color: Color::WHITE,
    };

    for (ti, task) in g.tasks.iter().enumerate() {
        let ry = y + ti as f32 * row_h;
        if ti % 2 == 1 {
            ctx.commands.push(DrawCmd::Rect {
                rect: Rect::new(rect.x + pad, ry, rect.w - pad * 2.0, row_h),
                radius: 3.0,
                fill: Some(Fill::Solid(t.surface_soft.with_alpha(0.55))),
                stroke: None,
                shadow: None,
            });
        }
        ctx.emit_text(
            &task.name,
            name_st,
            Rect::new(rect.x + pad + 6.0, ry + (row_h - 12.0) * 0.5, name_w - 8.0, 14.0),
            TextAlign::Left,
            bg,
            false,
            SemanticKind::Timeline,
            "gantt_task",
            group,
            false,
            true,
        );

        let s_frac = (task.start / max_span).clamp(0.0, 0.98);
        let e_frac = (task.end / max_span).clamp(s_frac + 0.04, 1.0);
        let bx = track_x + s_frac * track_w + 2.0;
        let bw = ((e_frac - s_frac) * track_w - 4.0).max(16.0);
        let bh = (row_h * 0.58).clamp(12.0, 20.0);
        let by = ry + (row_h - bh) * 0.5;
        let (_, bar_col, _) = t.tone_colors(task.tone);

        ctx.commands.push(DrawCmd::Rect {
            rect: Rect::new(bx, by, bw, bh),
            radius: (bh * 0.35).min(5.0),
            fill: Some(Fill::Solid(bar_col)),
            stroke: None,
            shadow: None,
        });

        if !task.label.is_empty() && bw >= 32.0 {
            let fg = Color::ensure_wcag_contrast(Color::WHITE, bar_col, 4.5);
            ctx.emit_text(
                &task.label,
                TextStyle { color: fg, ..bar_lbl_st },
                Rect::new(bx + 4.0, by + (bh - 10.5) * 0.5, bw - 8.0, 12.0),
                TextAlign::Center,
                bar_col,
                false,
                SemanticKind::Timeline,
                "gantt_bar_lbl",
                group,
                false,
                true,
            );
        }
    }

    ctx.commands.push(DrawCmd::GroupEnd);
    ctx.push_box(
        SemanticKind::Timeline,
        rect,
        rect,
        format!("gantt:{}", g.title),
        overlap_group,
        true,
        true,
    );
}

pub fn measure_svg_height(_ctx: &LayoutCtx<'_>, sv: &SvgNode, _avail_w: f32) -> f32 {
    sv.height.unwrap_or(185.0)
}

pub fn render_svg(
    ctx: &mut LayoutCtx<'_>,
    sv: &SvgNode,
    rect: Rect,
    overlap_group: u32,
) {
    let t = ctx.theme;
    let bg = t.surface;
    let group = ctx.alloc_group();
    let grp_id = ctx.alloc_id("svg");
    ctx.commands.push(DrawCmd::GroupStart {
        id: grp_id,
        label: "SVG Vector".to_string(),
    });
    ctx.commands.push(DrawCmd::Rect {
        rect,
        radius: t.card_radius,
        fill: Some(Fill::Solid(bg)),
        stroke: Some(Stroke::solid(t.border, 1.0)),
        shadow: t.card_shadow,
    });

    let cap_h = if sv.caption.is_empty() { 0.0 } else { 20.0 };
    let pad = 12.0;
    let canvas_rect = Rect::new(
        rect.x + pad,
        rect.y + pad,
        (rect.w - pad * 2.0).max(20.0),
        (rect.h - pad * 2.0 - cap_h).max(20.0),
    );

    let xml_opt = if sv.source.trim_start().starts_with("<svg") {
        Some(sv.source.clone())
    } else {
        let p = std::path::Path::new(&sv.source);
        let full = if p.is_absolute() {
            p.to_path_buf()
        } else if let Some(b) = ctx.base_dir {
            std::path::Path::new(b).join(p)
        } else {
            p.to_path_buf()
        };
        std::fs::read_to_string(full).ok()
    };

    if let Some(xml) = xml_opt {
        crate::svg_embed::emit_svg_vector(&mut ctx.commands, &xml, canvas_rect);
    }

    if !sv.caption.is_empty() {
        let cs = TextStyle {
            family: t.body_family,
            weight: FontWeight::Medium,
            italic: false,
            size_pt: ctx.scaled(9.2),
            line_height: 1.2,
            letter_spacing: 0.0,
            color: t.ink_muted,
        };
        ctx.emit_text(
            &sv.caption,
            cs,
            Rect::new(rect.x + pad, rect.bottom() - cap_h - 4.0, rect.w - pad * 2.0, 16.0),
            TextAlign::Center,
            bg,
            false,
            SemanticKind::Image,
            "svg_caption",
            group,
            false,
            true,
        );
    }

    ctx.commands.push(DrawCmd::GroupEnd);
    ctx.push_box(
        SemanticKind::Image,
        rect,
        rect,
        "svg_vector",
        overlap_group,
        true,
        true,
    );
}
