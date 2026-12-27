//! Multi-strategy iterative `--autofix` solver driving arbitrary decks/reports down to `0` defects.
//!
//! Repair hierarchy:
//! 1. WCAG 2.1 AA contrast remediation on explicit text/accent/background colors.
//! 2. Minimum readability font-size floor enforcement.
//! 3. Non-destructive spacing/padding/table compaction & conservative typographic scaling.
//! 4. Smart semantic slide splitting (`(1/2)` / `(2/2)`) for overflowing bodies, bullets, tables, cards, code, or long text.

use crate::checker::{DefectKind, EvalReport, evaluate_scene};
use kerndeck_core::{Color, DocKind};
use kerndeck_dsl::*;
use kerndeck_font::FontRegistry;
use kerndeck_layout::{Theme, layout_document};

#[derive(Debug, Clone)]
pub struct AutofixAction {
    pub iteration: usize,
    pub page: usize,
    pub description: String,
}

#[derive(Debug, Clone)]
pub struct AutofixOutcome {
    pub document: Document,
    pub initial_report: EvalReport,
    pub final_report: EvalReport,
    pub iterations: usize,
    pub actions: Vec<AutofixAction>,
}

/// Iteratively diagnose and repair a `Document` until `0` defects remain (or max iterations reached).
pub fn autofix_document(doc: &Document, fonts: &FontRegistry) -> AutofixOutcome {
    let mut working = doc.clone();
    let initial_scene = layout_document(&working, fonts);
    let initial_report = evaluate_scene(&initial_scene);

    if initial_report.is_clean() {
        return AutofixOutcome {
            document: working,
            final_report: initial_report.clone(),
            initial_report,
            iterations: 0,
            actions: Vec::new(),
        };
    }

    let mut actions = Vec::new();
    let max_iters = 24usize;
    let mut final_report = initial_report.clone();
    let mut iterations = 0usize;

    for iter in 1..=max_iters {
        iterations = iter;
        let scene = layout_document(&working, fonts);
        let report = evaluate_scene(&scene);
        if report.is_clean() {
            final_report = report;
            break;
        }

        let theme = Theme::by_name(&working.theme)
            .with_accent_override(working.accent_override.as_deref());
        let mut changed = false;

        // Pass A: Fix WCAG contrast failures directly in the AST.
        if report.count_by_kind(DefectKind::WcagContrast) > 0 {
            let fixed_count = fix_document_contrast(&mut working, &theme);
            if fixed_count > 0 {
                actions.push(AutofixAction {
                    iteration: iter,
                    page: 0,
                    description: format!("Remediated {fixed_count} low-contrast color(s) to WCAG AA"),
                });
                changed = true;
            }
        }

        // Pass B: Raise illegible font sizes to meet readability floor.
        if report.count_by_kind(DefectKind::FontTooSmall) > 0 {
            let min_pt = match working.kind {
                DocKind::Deck => 10.5,
                DocKind::Report => 9.0,
            };
            let raised = fix_min_font_sizes(&mut working, min_pt);
            if raised > 0 {
                actions.push(AutofixAction {
                    iteration: iter,
                    page: 0,
                    description: format!("Raised {raised} sub-floor font size(s) to >= {min_pt}pt"),
                });
                changed = true;
            }
        }

        // Pass C: Repair geometric overflow / margin / overlap page-by-page (reverse order so splits don't shift earlier indices).
        let mut page_repaired = false;
        for p_idx in (0..working.slides.len()).rev() {
            let p_num = p_idx + 1;
            let p_defects = report.defects_on_page(p_num);
            let has_geom_issue = p_defects.iter().any(|d| {
                matches!(
                    d.kind,
                    DefectKind::TextOverflow
                        | DefectKind::MarginViolation
                        | DefectKind::ElementOverlap
                )
            });
            if !has_geom_issue {
                continue;
            }
            let max_severity = p_defects
                .iter()
                .filter(|d| {
                    matches!(
                        d.kind,
                        DefectKind::TextOverflow
                            | DefectKind::MarginViolation
                            | DefectKind::ElementOverlap
                    )
                })
                .map(|d| d.severity_pts)
                .fold(0.0_f32, f32::max);

            // Mild overflow: try non-destructive compaction (gap / padding / compact table / modest scale).
            let can_compact_further = working.slides[p_idx].gap > 8.5
                || working.slides[p_idx].font_scale > 0.88
                || has_uncompacted_widgets(&working.slides[p_idx].body);

            if max_severity < 52.0 && can_compact_further {
                let desc = compact_slide(&mut working.slides[p_idx]);
                actions.push(AutofixAction {
                    iteration: iter,
                    page: p_num,
                    description: desc,
                });
                changed = true;
                page_repaired = true;
                continue;
            }

            // Severe overflow OR already compacted -> Smart semantic slide split!
            if let Some((first, second)) = smart_split_slide(&working.slides[p_idx]) {
                actions.push(AutofixAction {
                    iteration: iter,
                    page: p_num,
                    description: format!(
                        "Smart-split overflowing slide '{}' into continuation slides",
                        working.slides[p_idx].title
                    ),
                });
                working.slides[p_idx] = first;
                working.slides.insert(p_idx + 1, second);
                changed = true;
                page_repaired = true;
            } else if compact_slide_aggressive(&mut working.slides[p_idx]) {
                actions.push(AutofixAction {
                    iteration: iter,
                    page: p_num,
                    description: format!(
                        "Compacted single-element slide '{}' to fit safe bounds",
                        working.slides[p_idx].title
                    ),
                });
                changed = true;
                page_repaired = true;
            }
        }

        if !changed && !page_repaired {
            final_report = report;
            break;
        }
        let next_scene = layout_document(&working, fonts);
        final_report = evaluate_scene(&next_scene);
        if final_report.is_clean() {
            break;
        }
    }

    AutofixOutcome {
        document: working,
        initial_report,
        final_report,
        iterations,
        actions,
    }
}

fn fix_document_contrast(doc: &mut Document, theme: &Theme) -> usize {
    let mut fixed = 0usize;
    for slide in &mut doc.slides {
        let slide_bg = slide
            .bg_override
            .as_deref()
            .and_then(Color::parse)
            .unwrap_or(match slide.variant {
                SlideVariant::Cover | SlideVariant::Section | SlideVariant::Closing => {
                    theme.cover_bg_start.lerp(theme.cover_bg_end, 0.5)
                }
                _ => theme.bg,
            });
        // If custom slide bg makes default theme text fail WCAG, clear or adapt slide bg_override!
        if slide.bg_override.is_some()
            && Color::contrast_ratio(theme.ink, slide_bg) < 4.5
            && !matches!(
                slide.variant,
                SlideVariant::Cover | SlideVariant::Section | SlideVariant::Closing
            )
        {
            slide.bg_override = None;
            fixed += 1;
        }
        let effective_bg = slide
            .bg_override
            .as_deref()
            .and_then(Color::parse)
            .unwrap_or(theme.bg);
        for node in &mut slide.body {
            fixed += fix_node_contrast(node, effective_bg, theme);
        }
    }
    for node in &mut doc.flow_blocks {
        fixed += fix_node_contrast(node, theme.bg, theme);
    }
    fixed
}

fn fix_node_contrast(node: &mut Node, bg: Color, theme: &Theme) -> usize {
    let mut fixed = 0usize;
    match node {
        Node::Text(t) => {
            if let Some(hex) = &t.color
                && let Some(c) = Color::parse(hex)
            {
                let sz = t.size.unwrap_or(12.5);
                let req = if sz >= 18.0 || (sz >= 14.0 && t.bold) { 3.0 } else { 4.6 };
                if Color::contrast_ratio(c, bg) < req {
                    let safe = Color::ensure_wcag_contrast(c, bg, req + 0.3);
                    t.color = Some(safe.to_hex_string());
                    fixed += 1;
                }
            }
        }
        Node::Bullets(b) => {
            if let Some(hex) = &b.color
                && let Some(c) = Color::parse(hex)
                && Color::contrast_ratio(c, bg) < 4.6
            {
                let safe = Color::ensure_wcag_contrast(c, bg, 5.0);
                b.color = Some(safe.to_hex_string());
                fixed += 1;
            }
        }
        Node::Card(c) => {
            let (card_bg, _, _) = theme.tone_colors(c.tone);
            for ch in &mut c.children {
                fixed += fix_node_contrast(ch, card_bg, theme);
            }
        }
        Node::Row { children, .. }
        | Node::Col { children, .. }
        | Node::Grid { children, .. } => {
            for ch in children {
                fixed += fix_node_contrast(ch, bg, theme);
            }
        }
        _ => {}
    }
    fixed
}

fn fix_min_font_sizes(doc: &mut Document, min_pt: f32) -> usize {
    let mut count = 0usize;
    if doc.font_scale < 0.88 {
        doc.font_scale = 0.90;
        count += 1;
    }
    for slide in &mut doc.slides {
        if slide.font_scale < 0.88 {
            slide.font_scale = 0.90;
            count += 1;
        }
        let scale = (doc.font_scale * slide.font_scale).max(0.5);
        let raw_floor = (min_pt / scale).ceil();
        for n in &mut slide.body {
            count += raise_node_fonts(n, raw_floor);
        }
    }
    let scale = doc.font_scale.max(0.5);
    let raw_floor = (min_pt / scale).ceil();
    for n in &mut doc.flow_blocks {
        count += raise_node_fonts(n, raw_floor);
    }
    count
}

fn raise_node_fonts(node: &mut Node, min_pt: f32) -> usize {
    let mut c = 0usize;
    match node {
        Node::Text(t) => {
            if let Some(sz) = t.size
                && sz < min_pt
            {
                t.size = Some(min_pt);
                c += 1;
            }
        }
        Node::Bullets(b) => {
            if let Some(sz) = b.size
                && sz < min_pt
            {
                b.size = Some(min_pt);
                c += 1;
            }
        }
        Node::Code(code) => {
            if let Some(sz) = code.size
                && sz < 8.5
            {
                code.size = Some(8.5);
                c += 1;
            }
        }
        Node::Card(card) => {
            for ch in &mut card.children {
                c += raise_node_fonts(ch, min_pt);
            }
        }
        Node::Row { children, .. }
        | Node::Col { children, .. }
        | Node::Grid { children, .. } => {
            for ch in children {
                c += raise_node_fonts(ch, min_pt);
            }
        }
        _ => {}
    }
    c
}

fn has_uncompacted_widgets(nodes: &[Node]) -> bool {
    for n in nodes {
        match n {
            Node::Table(t) if !t.compact => return true,
            Node::Chart(c) if c.height.unwrap_or(215.0) > 155.0 => return true,
            Node::Card(c) if c.padding.unwrap_or(13.0) > 9.5 || has_uncompacted_widgets(&c.children) => {
                return true;
            }
            Node::Row { children, .. }
            | Node::Col { children, .. }
            | Node::Grid { children, .. }
                if has_uncompacted_widgets(children) =>
            {
                return true;
            }
            _ => {}
        }
    }
    false
}

fn compact_slide(slide: &mut SlideNode) -> String {
    let mut steps = Vec::new();
    if slide.gap > 8.0 {
        slide.gap = (slide.gap - 3.0).max(8.0);
        steps.push(format!("gap->{:.0}", slide.gap));
    }
    if slide.font_scale > 0.88 {
        slide.font_scale = (slide.font_scale - 0.05).max(0.88);
        steps.push(format!("font_scale->{:.2}", slide.font_scale));
    }
    compact_nodes(&mut slide.body, &mut steps);
    if steps.is_empty() {
        slide.font_scale = (slide.font_scale - 0.04).max(0.84);
        steps.push(format!("font_scale->{:.2}", slide.font_scale));
    }
    format!("Compacted slide '{}': {}", slide.title, steps.join(", "))
}

fn compact_nodes(nodes: &mut [Node], steps: &mut Vec<String>) {
    for n in nodes {
        match n {
            Node::Table(t) if !t.compact => {
                t.compact = true;
                steps.push("table.compact=true".to_string());
            }
            Node::Chart(c) => {
                let h = c.height.unwrap_or(215.0);
                if h > 155.0 {
                    let nh = (h - 28.0).max(150.0);
                    c.height = Some(nh);
                    steps.push(format!("chart.height->{nh:.0}"));
                }
            }
            Node::Card(c) => {
                let p = c.padding.unwrap_or(13.0);
                if p > 9.0 {
                    c.padding = Some((p - 2.5).max(9.0));
                }
                if c.gap > 5.0 {
                    c.gap = (c.gap - 2.0).max(5.0);
                }
                compact_nodes(&mut c.children, steps);
            }
            Node::Bullets(b) => {
                let g = b.gap.unwrap_or(6.5);
                if g > 3.5 {
                    b.gap = Some((g - 1.5).max(3.5));
                }
            }
            Node::Row { gap, children, .. }
            | Node::Col { gap, children, .. }
            | Node::Grid { gap, children, .. } => {
                if *gap > 8.0 {
                    *gap = (*gap - 2.5).max(8.0);
                }
                compact_nodes(children, steps);
            }
            _ => {}
        }
    }
}

fn compact_slide_aggressive(slide: &mut SlideNode) -> bool {
    let mut changed = false;
    if slide.font_scale > 0.85 {
        slide.font_scale = (slide.font_scale - 0.04).max(0.85);
        changed = true;
    }
    if slide.gap > 6.0 {
        slide.gap = 6.0;
        changed = true;
    }
    for n in &mut slide.body {
        if let Node::Chart(c) = n {
            let h = c.height.unwrap_or(200.0);
            if h > 130.0 {
                c.height = Some((h - 30.0).max(125.0));
                changed = true;
            }
        }
    }
    changed
}

fn estimate_node_weight(node: &Node) -> usize {
    match node {
        Node::Bullets(b) => (b.items.len() * 2).max(1),
        Node::Table(t) => (t.rows.len() + 2).max(2),
        Node::Card(c) => c.children.iter().map(estimate_node_weight).sum::<usize>().max(2),
        Node::Grid { children, .. } => children.iter().map(estimate_node_weight).sum::<usize>().max(2),
        Node::Col { children, .. } | Node::Row { children, .. } => {
            children.iter().map(estimate_node_weight).sum::<usize>().max(1)
        }
        Node::Timeline(tl) => (tl.items.len() * 2).max(2),
        Node::Flow(f) => (f.steps.len() * 2).max(2),
        Node::Diagram(_) => 8,
        Node::Progress(p) => (p.items.len() * 2).max(2),
        Node::Gantt(g) => (g.tasks.len() * 2).max(3),
        Node::Svg(_) => 4,
        Node::Code(c) => (c.code.lines().count() / 2).max(2),
        Node::Text(t) => (t.text.chars().count() / 120).max(1),
        Node::Chart(_) => 6,
        _ => 1,
    }
}

/// Smart semantic slide splitter: splits overflowing slide content into two balanced continuation slides.
fn smart_split_slide(slide: &SlideNode) -> Option<(SlideNode, SlideNode)> {
    if slide.body.is_empty() {
        return None;
    }

    let (title1, title2) = continuation_titles(&slide.title);
    let make_pair = |body1: Vec<Node>, body2: Vec<Node>| -> (SlideNode, SlideNode) {
        let mut s1 = slide.clone();
        let mut s2 = slide.clone();
        s1.title = title1.clone();
        s2.title = title2.clone();
        // Restore readable font scale after splitting!
        s1.font_scale = s1.font_scale.max(0.95);
        s2.font_scale = s2.font_scale.max(0.95);
        s1.body = body1;
        s2.body = body2;
        (s1, s2)
    };

    // Case A: Single oversized body node -> split semantically inside it!
    if slide.body.len() == 1 {
        if let Some((n1, n2)) = split_single_node(&slide.body[0]) {
            return Some(make_pair(vec![n1], vec![n2]));
        }
        return None;
    }

    // Case B: Multiple body nodes where one dominant splittable node (>= 65% weight)
    // causes the overflow (e.g. a 1-line intro/disclaimer followed by a 10-item bullet list or huge table).
    // Split THAT dominant node in-place so Part 1 keeps the lead-in + first half, and Part 2 gets the second half!
    let weights: Vec<usize> = slide.body.iter().map(estimate_node_weight).collect();
    let total_w: usize = weights.iter().sum();
    if let Some((dom_idx, &dom_w)) = weights.iter().enumerate().max_by_key(|(_, w)| *w)
        && dom_w * 100 >= total_w * 65
        && let Some((n1, n2)) = split_single_node(&slide.body[dom_idx])
    {
        let mut body1 = slide.body[..dom_idx].to_vec();
        body1.push(n1);
        let mut body2 = vec![n2];
        body2.extend_from_slice(&slide.body[dom_idx + 1..]);
        return Some(make_pair(body1, body2));
    }

    // Case C: Balanced multi-node body -> split at weight-balanced midpoint.
    let half = total_w.div_ceil(2);
    let mut acc = 0usize;
    let mut split_at = 1usize;
    for (i, &w) in weights.iter().enumerate() {
        acc += w;
        if acc >= half {
            split_at = (i + 1).min(slide.body.len() - 1);
            break;
        }
    }
    Some(make_pair(
        slide.body[..split_at].to_vec(),
        slide.body[split_at..].to_vec(),
    ))
}

fn split_single_node(node: &Node) -> Option<(Node, Node)> {
    match node {
        Node::Bullets(b) if b.items.len() >= 2 => {
            let mid = b.items.len().div_ceil(2);
            let mut b1 = b.clone();
            let mut b2 = b.clone();
            b1.items = b.items[..mid].to_vec();
            b2.items = b.items[mid..].to_vec();
            Some((Node::Bullets(b1), Node::Bullets(b2)))
        }
        Node::Table(t) if t.rows.len() >= 2 => {
            let mid = t.rows.len().div_ceil(2);
            let mut t1 = t.clone();
            let mut t2 = t.clone();
            t1.rows = t.rows[..mid].to_vec();
            t2.rows = t.rows[mid..].to_vec();
            Some((Node::Table(t1), Node::Table(t2)))
        }
        Node::Card(c) => {
            if c.children.len() >= 2 {
                let mid = c.children.len().div_ceil(2);
                let mut c1 = c.clone();
                let mut c2 = c.clone();
                c1.children = c.children[..mid].to_vec();
                c2.children = c.children[mid..].to_vec();
                return Some((Node::Card(c1), Node::Card(c2)));
            }
            if let Some(only) = c.children.first()
                && let Some((ch1, ch2)) = split_single_node(only)
            {
                let mut c1 = c.clone();
                let mut c2 = c.clone();
                c1.children = vec![ch1];
                c2.children = vec![ch2];
                return Some((Node::Card(c1), Node::Card(c2)));
            }
            None
        }
        Node::Grid { cols, weights, gap, grow, children } if children.len() >= 2 => {
            // Split on row boundary when possible; else half children.
            let mid = if children.len() > *cols {
                let rows = children.len().div_ceil(*cols);
                (rows.div_ceil(2) * *cols).min(children.len() - 1)
            } else {
                children.len().div_ceil(2)
            };
            let g1 = Node::Grid {
                cols: (*cols).min(mid).max(1),
                weights: weights.clone(),
                gap: *gap,
                grow: *grow,
                children: children[..mid].to_vec(),
            };
            let rem = children.len() - mid;
            let g2 = Node::Grid {
                cols: (*cols).min(rem).max(1),
                weights: weights.clone(),
                gap: *gap,
                grow: *grow,
                children: children[mid..].to_vec(),
            };
            Some((g1, g2))
        }
        Node::Col { gap, align, grow, children } if children.len() >= 2 => {
            let mid = children.len().div_ceil(2);
            Some((
                Node::Col {
                    gap: *gap,
                    align: *align,
                    grow: *grow,
                    children: children[..mid].to_vec(),
                },
                Node::Col {
                    gap: *gap,
                    align: *align,
                    grow: *grow,
                    children: children[mid..].to_vec(),
                },
            ))
        }
        Node::Row { gap, align, grow, children } => {
            if children.len() == 1
                && let Some((a, b)) = split_single_node(&children[0])
            {
                return Some((a, b));
            }
            // If any child inside a Row is itself splittable (e.g. a huge bullet card next to a chart), split the Row into two slides cleanly.
            if children.len() >= 2 {
                let mid = children.len().div_ceil(2);
                return Some((
                    Node::Row {
                        gap: *gap,
                        align: *align,
                        grow: *grow,
                        children: children[..mid].to_vec(),
                    },
                    Node::Row {
                        gap: *gap,
                        align: *align,
                        grow: *grow,
                        children: children[mid..].to_vec(),
                    },
                ));
            }
            None
        }
        Node::Timeline(tl) if tl.items.len() >= 2 => {
            let mid = tl.items.len().div_ceil(2);
            let mut a = tl.clone();
            let mut b = tl.clone();
            a.items = tl.items[..mid].to_vec();
            b.items = tl.items[mid..].to_vec();
            Some((Node::Timeline(a), Node::Timeline(b)))
        }
        Node::Flow(f) if f.steps.len() >= 2 => {
            let mid = f.steps.len().div_ceil(2);
            let mut a = f.clone();
            let mut b = f.clone();
            a.steps = f.steps[..mid].to_vec();
            b.steps = f.steps[mid..].to_vec();
            Some((Node::Flow(a), Node::Flow(b)))
        }
        Node::Progress(p) if p.items.len() >= 2 => {
            let mid = p.items.len().div_ceil(2);
            let mut a = p.clone();
            let mut b = p.clone();
            a.items = p.items[..mid].to_vec();
            b.items = p.items[mid..].to_vec();
            Some((Node::Progress(a), Node::Progress(b)))
        }
        Node::Gantt(g) if g.tasks.len() >= 2 => {
            let mid = g.tasks.len().div_ceil(2);
            let mut a = g.clone();
            let mut b = g.clone();
            a.tasks = g.tasks[..mid].to_vec();
            b.tasks = g.tasks[mid..].to_vec();
            Some((Node::Gantt(a), Node::Gantt(b)))
        }
        Node::Code(c) => {
            let lines: Vec<&str> = c.code.lines().collect();
            if lines.len() < 4 {
                return None;
            }
            let mid = lines.len().div_ceil(2);
            let start1 = c.start_line.max(1);
            let start2 = start1 + mid;
            let mut c1 = c.clone();
            let mut c2 = c.clone();
            c1.code = lines[..mid].join("\n");
            c2.code = lines[mid..].join("\n");
            c1.start_line = start1;
            c2.start_line = start2;
            c1.highlight = c.highlight.iter().copied().filter(|&ln| ln < start2).collect();
            c2.highlight = c.highlight.iter().copied().filter(|&ln| ln >= start2).collect();
            Some((Node::Code(c1), Node::Code(c2)))
        }
        Node::Text(t) if t.text.chars().count() > 80 => {
            let (p1, p2) = split_long_text(&t.text)?;
            let mut t1 = t.clone();
            let mut t2 = t.clone();
            t1.text = p1;
            t2.text = p2;
            Some((Node::Text(t1), Node::Text(t2)))
        }
        _ => None,
    }
}

fn split_long_text(s: &str) -> Option<(String, String)> {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() < 40 {
        return None;
    }
    let mid = chars.len() / 2;
    // Search outward from midpoint for sentence boundary (`.`, `。`, `!`, `！`, `\n`, `;`, `；`, or space).
    let mut best = None;
    for delta in 0..(chars.len() / 3) {
        for &cand in &[mid + delta, mid.saturating_sub(delta)] {
            if cand > 10 && cand + 10 < chars.len() {
                let c = chars[cand];
                if matches!(c, '。' | '！' | '？' | '\n' | '.' | ';' | '；') {
                    best = Some(cand + 1);
                    break;
                }
            }
        }
        if best.is_some() {
            break;
        }
    }
    let split_at = best.unwrap_or(mid);
    let left: String = chars[..split_at].iter().collect();
    let right: String = chars[split_at..].iter().collect();
    let l = left.trim().to_string();
    let r = right.trim().to_string();
    if l.is_empty() || r.is_empty() {
        None
    } else {
        Some((l, r))
    }
}

fn continuation_titles(title: &str) -> (String, String) {
    let clean = title
        .trim_end_matches(" (Cont.)")
        .trim_end_matches(" (Part 1)")
        .trim_end_matches(" (Part 2)")
        .trim();
    if clean.is_empty() {
        ("Overview (1/2)".to_string(), "Overview (2/2)".to_string())
    } else {
        (format!("{clean} (Part 1)"), format!("{clean} (Part 2)"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kerndeck_dsl::parse_document;

    #[test]
    fn detects_and_autofixes_chaotic_overflow_wcag_and_tiny_font_to_zero_defects() {
        let mut bullets = String::new();
        for i in 1..=22 {
            bullets.push_str(&format!(
                "      - \"**Item {i}:** 人工智能大模型推理引擎在多机多卡分布式集群上的吞吐优化与显存零碎片调度分析，端到端延迟降低 64%。\"\n"
            ));
        }
        let chaotic_src = format!(
            r##"
doc {{
  kind: deck
  theme: executive
  size: 16:9
  title: "Chaos Test Deck"
  footer: "CONFIDENTIAL"
}}

slide "Overloaded & Broken Slide" {{
  kicker: "CHAOS"
  text "Barely visible tiny low-contrast text" size=6 color="#D5DCE6"
  card title="Massive Bullet Wall" {{
    bullets color="#CBD5E1" {{
{bullets}    }}
  }}
}}
"##
        );

        let doc = parse_document(&chaotic_src).expect("parse chaos");
        let fonts = FontRegistry::load_system();
        let outcome = autofix_document(&doc, &fonts);

        assert!(
            outcome.initial_report.total_defects() >= 3,
            "expected multiple initial defects, got {}",
            outcome.initial_report.total_defects()
        );
        assert!(
            outcome.initial_report.count_by_kind(DefectKind::WcagContrast) >= 1,
            "expected WCAG contrast defect"
        );
        assert!(
            outcome.initial_report.count_by_kind(DefectKind::FontTooSmall) >= 1,
            "expected FontTooSmall defect"
        );
        assert!(
            outcome.initial_report.count_by_kind(DefectKind::MarginViolation)
                + outcome.initial_report.count_by_kind(DefectKind::TextOverflow)
                >= 1,
            "expected overflow/margin defect"
        );

        // Autofix MUST drive the chaotic deck all the way to ZERO defects!
        assert_eq!(
            outcome.final_report.total_defects(),
            0,
            "expected 0 defects after autofix, remaining: {:#?}",
            outcome.final_report.defects
        );
        assert!(
            outcome.document.slides.len() >= 2,
            "expected smart slide splitting, got {} slides",
            outcome.document.slides.len()
        );
    }
}
