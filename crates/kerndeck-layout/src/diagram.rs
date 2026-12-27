//! Zero-dependency pure-Rust Mermaid `flowchart LR/TD` parser & Sugiyama-style layered layout.
//!
//! Emits unified `Scene` primitives that render as 100% natively editable `<p:sp>` / `<p:cxnSp>`
//! shapes & connectors in `.pptx`, crisp vector shapes/paths in `.pdf`, semantic `<g>`/`<path>`
//! elements in `.svg`, and anti-aliased SDF/TTF graphics in `.png`.

use crate::engine::LayoutCtx;
use kerndeck_core::{
    Color, DrawCmd, Fill, FontWeight, PathOp, Point, Rect, SemanticKind, ShapeKind, Stroke,
    TextAlign, TextStyle,
};
use kerndeck_dsl::DiagramNode;
use kerndeck_font::layout_text;
use std::collections::{HashMap, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowDirection {
    LR,
    RL,
    TD,
    BT,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagramShape {
    Rect,
    Rounded,
    Database,
    Diamond,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeStyle {
    Solid,
    Dashed,
    Thick,
}

#[derive(Debug, Clone)]
pub struct DiagramItem {
    pub id: String,
    pub label: String,
    pub shape: DiagramShape,
    pub subgraph: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct DiagramEdge {
    pub from: usize,
    pub to: usize,
    pub label: String,
    pub style: EdgeStyle,
}

#[derive(Debug, Clone)]
pub struct DiagramSubgraph {
    pub title: String,
    pub members: Vec<usize>,
}

#[derive(Debug, Clone)]
pub struct DiagramGraph {
    pub dir: FlowDirection,
    pub nodes: Vec<DiagramItem>,
    pub edges: Vec<DiagramEdge>,
    pub subgraphs: Vec<DiagramSubgraph>,
}

/// Parse Mermaid `flowchart LR/TD/RL/BT` or `graph ...` text into a `DiagramGraph`.
pub fn parse_mermaid_flowchart(src: &str) -> DiagramGraph {
    let mut dir = FlowDirection::LR;
    let mut nodes: Vec<DiagramItem> = Vec::new();
    let mut id_map: HashMap<String, usize> = HashMap::new();
    let mut edges: Vec<DiagramEdge> = Vec::new();
    let mut subgraphs: Vec<DiagramSubgraph> = Vec::new();
    let mut active_sg: Option<usize> = None;

    let ensure_node = |raw_tok: &str,
                       nodes: &mut Vec<DiagramItem>,
                       id_map: &mut HashMap<String, usize>,
                       subgraphs: &mut Vec<DiagramSubgraph>,
                       active_sg: Option<usize>|
     -> Option<usize> {
        let (id, label_opt, shape_opt) = parse_node_token(raw_tok)?;
        if let Some(&idx) = id_map.get(&id) {
            if let Some(lbl) = label_opt {
                nodes[idx].label = lbl;
            }
            if let Some(sh) = shape_opt {
                nodes[idx].shape = sh;
            }
            if nodes[idx].subgraph.is_none()
                && let Some(sg) = active_sg
            {
                nodes[idx].subgraph = Some(sg);
                if !subgraphs[sg].members.contains(&idx) {
                    subgraphs[sg].members.push(idx);
                }
            }
            return Some(idx);
        }
        let idx = nodes.len();
        let label = label_opt.unwrap_or_else(|| id.clone());
        let shape = shape_opt.unwrap_or(DiagramShape::Rect);
        nodes.push(DiagramItem {
            id: id.clone(),
            label,
            shape,
            subgraph: active_sg,
        });
        id_map.insert(id, idx);
        if let Some(sg) = active_sg {
            subgraphs[sg].members.push(idx);
        }
        Some(idx)
    };

    for raw_line in src.lines() {
        let line = raw_line.trim().trim_end_matches(';').trim();
        if line.is_empty()
            || line.starts_with("%%")
            || line.starts_with("style ")
            || line.starts_with("classDef ")
            || line.starts_with("class ")
            || line.starts_with("linkStyle ")
        {
            continue;
        }
        let low = line.to_ascii_lowercase();
        if low.starts_with("flowchart ") || low.starts_with("graph ") {
            let tok = line.split_whitespace().nth(1).unwrap_or("LR");
            dir = match tok.to_ascii_uppercase().as_str() {
                "TD" | "TB" => FlowDirection::TD,
                "BT" => FlowDirection::BT,
                "RL" => FlowDirection::RL,
                _ => FlowDirection::LR,
            };
            continue;
        }
        if low.starts_with("subgraph ") {
            let rest = line[9..].trim();
            let title = parse_subgraph_title(rest);
            let sg_idx = subgraphs.len();
            subgraphs.push(DiagramSubgraph {
                title,
                members: Vec::new(),
            });
            active_sg = Some(sg_idx);
            continue;
        }
        if low == "end" {
            active_sg = None;
            continue;
        }

        // Split chained edges: `A[In] -->|Parse| B(AST) -.-> C[(DB)]`
        let chain = split_edge_chain(line);
        if chain.nodes.len() >= 2 {
            let mut prev: Option<usize> = None;
            for (i, ntok) in chain.nodes.iter().enumerate() {
                let cur = ensure_node(ntok, &mut nodes, &mut id_map, &mut subgraphs, active_sg);
                if let (Some(u), Some(v)) = (prev, cur)
                    && let Some((style, lbl)) = chain.links.get(i - 1)
                {
                    edges.push(DiagramEdge {
                        from: u,
                        to: v,
                        label: lbl.clone(),
                        style: *style,
                    });
                }
                prev = cur;
            }
        } else if let Some(only) = chain.nodes.first() {
            let _ = ensure_node(only, &mut nodes, &mut id_map, &mut subgraphs, active_sg);
        }
    }

    DiagramGraph {
        dir,
        nodes,
        edges,
        subgraphs,
    }
}

fn parse_subgraph_title(rest: &str) -> String {
    if let Some(open) = rest.find('[')
        && let Some(close) = rest.rfind(']')
        && close > open
    {
        return clean_label(&rest[open + 1..close]);
    }
    clean_label(rest)
}

fn clean_label(s: &str) -> String {
    s.trim()
        .trim_matches('"')
        .trim_matches('\'')
        .replace("<br/>", "\n")
        .replace("<br>", "\n")
        .replace("\\n", "\n")
        .trim()
        .to_string()
}

/// Parse a node token such as `A[Label]`, `B(Rounded)`, `C[(Database)]`, `D{Decision}`, or bare `E`.
fn parse_node_token(raw: &str) -> Option<(String, Option<String>, Option<DiagramShape>)> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    // Identifier is leading alphanumeric / `_` / `-`
    let id_end = s
        .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-')))
        .unwrap_or(s.len());
    let id = s[..id_end].trim();
    if id.is_empty() {
        return None;
    }
    let tail = s[id_end..].trim();
    if tail.is_empty() {
        return Some((id.to_string(), None, None));
    }

    if let Some(inner) = tail.strip_prefix("[(").and_then(|t| t.strip_suffix(")]")) {
        return Some((id.to_string(), Some(clean_label(inner)), Some(DiagramShape::Database)));
    }
    if let Some(inner) = tail.strip_prefix("([").and_then(|t| t.strip_suffix("])")) {
        return Some((id.to_string(), Some(clean_label(inner)), Some(DiagramShape::Rounded)));
    }
    if let Some(inner) = tail.strip_prefix("((").and_then(|t| t.strip_suffix("))")) {
        return Some((id.to_string(), Some(clean_label(inner)), Some(DiagramShape::Rounded)));
    }
    if let Some(inner) = tail.strip_prefix("{{").and_then(|t| t.strip_suffix("}}")) {
        return Some((id.to_string(), Some(clean_label(inner)), Some(DiagramShape::Diamond)));
    }
    if let Some(inner) = tail.strip_prefix('{').and_then(|t| t.strip_suffix('}')) {
        return Some((id.to_string(), Some(clean_label(inner)), Some(DiagramShape::Diamond)));
    }
    if let Some(inner) = tail.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
        return Some((id.to_string(), Some(clean_label(inner)), Some(DiagramShape::Rounded)));
    }
    if let Some(inner) = tail.strip_prefix('[').and_then(|t| t.strip_suffix(']')) {
        return Some((id.to_string(), Some(clean_label(inner)), Some(DiagramShape::Rect)));
    }
    Some((id.to_string(), None, None))
}

struct EdgeChain {
    nodes: Vec<String>,
    links: Vec<(EdgeStyle, String)>,
}

/// Split a Mermaid statement into alternating node tokens and `(EdgeStyle, label)` links outside brackets/quotes.
fn split_edge_chain(line: &str) -> EdgeChain {
    let bytes = line.as_bytes();
    let mut nodes = Vec::new();
    let mut links = Vec::new();
    let mut cur_start = 0usize;
    let mut i = 0usize;
    let mut depth_sq = 0i32;
    let mut depth_par = 0i32;
    let mut depth_cur = 0i32;
    let mut in_quote = false;

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' {
            in_quote = !in_quote;
            i += 1;
            continue;
        }
        if !in_quote {
            match b {
                b'[' => depth_sq += 1,
                b']' => depth_sq = (depth_sq - 1).max(0),
                b'(' => depth_par += 1,
                b')' => depth_par = (depth_par - 1).max(0),
                b'{' => depth_cur += 1,
                b'}' => depth_cur = (depth_cur - 1).max(0),
                _ => {}
            }
            if depth_sq == 0 && depth_par == 0 && depth_cur == 0 {
                // Try matching arrow operators at `i`
                if let Some((op_len, style, inline_lbl)) = match_arrow_at(&line[i..]) {
                    let left = line[cur_start..i].trim();
                    if !left.is_empty() {
                        nodes.push(left.to_string());
                    }
                    let mut next_i = i + op_len;
                    let mut label = inline_lbl;
                    // Optional trailing `|label|` immediately after arrow
                    let after = &line[next_i..];
                    let ws = after.len() - after.trim_start().len();
                    if after[ws..].starts_with('|')
                        && let Some(end_pipe) = after[ws + 1..].find('|')
                    {
                        label = clean_label(&after[ws + 1..ws + 1 + end_pipe]);
                        next_i += ws + 1 + end_pipe + 1;
                    }
                    links.push((style, label));
                    cur_start = next_i;
                    i = next_i;
                    continue;
                }
            }
        }
        i += 1;
    }

    let tail = line[cur_start..].trim();
    if !tail.is_empty() {
        nodes.push(tail.to_string());
    }
    EdgeChain { nodes, links }
}

fn match_arrow_at(s: &str) -> Option<(usize, EdgeStyle, String)> {
    // Dotted arrows: `-.->`, `-. label .->`
    if s.starts_with("-.->") {
        return Some((4, EdgeStyle::Dashed, String::new()));
    }
    if let Some(rest) = s.strip_prefix("-.")
        && let Some(end) = rest.find(".->")
        && end <= 48
    {
        return Some((2 + end + 3, EdgeStyle::Dashed, clean_label(&rest[..end])));
    }
    // Thick arrows: `==>`
    if s.starts_with("==>") {
        return Some((3, EdgeStyle::Thick, String::new()));
    }
    // Standard arrows: `-->`, `--->`, `-- label -->`
    if s.starts_with("--->") {
        return Some((4, EdgeStyle::Solid, String::new()));
    }
    if s.starts_with("-->") {
        return Some((3, EdgeStyle::Solid, String::new()));
    }
    if let Some(rest) = s.strip_prefix("-- ")
        && let Some(end) = rest.find("-->")
        && end <= 48
    {
        return Some((3 + end + 3, EdgeStyle::Solid, clean_label(&rest[..end])));
    }
    None
}

// ─────────────────────────────────────────────────────────────────────────────
// Sugiyama-Style Layered Layout + Multi-Target Rendering
// ─────────────────────────────────────────────────────────────────────────────

pub fn measure_diagram_height(_ctx: &LayoutCtx<'_>, d: &DiagramNode, _avail_w: f32) -> f32 {
    if let Some(h) = d.height {
        return h.max(100.0);
    }
    let g = parse_mermaid_flowchart(&d.source);
    let title_h = if d.title.is_empty() { 0.0 } else { 24.0 };
    let base = match g.dir {
        FlowDirection::TD | FlowDirection::BT => {
            let layers = compute_layers(&g).len().max(2);
            (layers as f32 * 64.0 + 36.0).clamp(170.0, 290.0)
        }
        FlowDirection::LR | FlowDirection::RL => {
            let max_in_layer = compute_layers(&g).iter().map(Vec::len).max().unwrap_or(1);
            (max_in_layer as f32 * 72.0 + 70.0).clamp(165.0, 275.0)
        }
    };
    base + title_h
}

pub fn render_diagram(
    ctx: &mut LayoutCtx<'_>,
    d: &DiagramNode,
    rect: Rect,
    overlap_group: u32,
) {
    let t = ctx.theme;
    let group = ctx.alloc_group();
    let g = parse_mermaid_flowchart(&d.source);

    // Outer themed diagram frame
    ctx.commands.push(DrawCmd::Rect {
        rect,
        radius: t.card_radius,
        fill: Some(Fill::Solid(t.surface)),
        stroke: Some(Stroke::solid(t.border, 1.0)),
        shadow: t.card_shadow,
    });

    let mut inner_y = rect.y + 12.0;
    if !d.title.is_empty() {
        let title_st = TextStyle {
            family: t.heading_family,
            weight: FontWeight::Bold,
            italic: false,
            size_pt: ctx.scaled(11.5),
            line_height: 1.2,
            letter_spacing: 0.0,
            color: t.ink,
        };
        ctx.emit_text(
            &d.title,
            title_st,
            Rect::new(rect.x + 14.0, inner_y, (rect.w - 28.0).max(40.0), 18.0),
            TextAlign::Left,
            t.surface,
            false,
            SemanticKind::Heading,
            "diagram_title",
            group,
            false,
            true,
        );
        inner_y += 22.0;
    }

    if g.nodes.is_empty() {
        ctx.push_box(
            SemanticKind::FlowDiagram,
            rect,
            rect,
            format!("diagram:{}", d.title),
            overlap_group,
            true,
            true,
        );
        return;
    }

    let layers = compute_layers(&g);
    let num_layers = layers.len().max(1);
    let max_per_layer = layers.iter().map(Vec::len).max().unwrap_or(1).max(1);

    let has_subgraphs = !g.subgraphs.is_empty();
    let has_back_edge = has_cycle_back_edge(&g, &layers);
    let pad_x = 18.0;
    let pad_top = if has_subgraphs { 24.0 } else { 10.0 };
    let pad_bot = if has_back_edge { 42.0 } else { 14.0 };
    let canvas = Rect::new(
        rect.x + pad_x,
        inner_y + pad_top,
        (rect.w - pad_x * 2.0).max(80.0),
        (rect.bottom() - inner_y - pad_top - pad_bot).max(60.0),
    );

    let is_horiz = matches!(g.dir, FlowDirection::LR | FlowDirection::RL);
    let reversed = matches!(g.dir, FlowDirection::RL | FlowDirection::BT);
    let max_edge_lbl_chars = g
        .edges
        .iter()
        .map(|e| e.label.chars().count())
        .max()
        .unwrap_or(0);

    // Compute balanced node box dimensions & exact coordinates for every node
    let mut node_rects = vec![Rect::default(); g.nodes.len()];
    let mut node_rank = vec![0usize; g.nodes.len()];

    if is_horiz {
        let gap_x = if num_layers <= 1 {
            0.0
        } else {
            let desired: f32 = if max_edge_lbl_chars > 0 {
                (max_edge_lbl_chars as f32 * 5.2 + 24.0).clamp(50.0, 82.0)
            } else {
                34.0
            };
            desired.min((canvas.w * 0.45) / (num_layers - 1) as f32).max(20.0)
        };
        let node_w = ((canvas.w - gap_x * (num_layers - 1) as f32) / num_layers as f32).clamp(58.0, 168.0);
        let total_w = node_w * num_layers as f32 + gap_x * (num_layers - 1) as f32;
        let start_x = canvas.x + ((canvas.w - total_w) * 0.5).max(0.0);

        let gap_y = if max_per_layer <= 1 { 0.0 } else { 14.0 };
        let base_h = ((canvas.h - gap_y * (max_per_layer - 1) as f32) / max_per_layer as f32).clamp(34.0, 62.0);

        for (li, layer) in layers.iter().enumerate() {
            let eff_li = if reversed { num_layers - 1 - li } else { li };
            let x = start_x + eff_li as f32 * (node_w + gap_x);
            let cnt = layer.len();
            let col_h = cnt as f32 * base_h + (cnt.saturating_sub(1)) as f32 * gap_y;
            let start_y = canvas.y + ((canvas.h - col_h) * 0.5).max(0.0);
            for (ri, &nid) in layer.iter().enumerate() {
                node_rank[nid] = li;
                let nh = if g.nodes[nid].shape == DiagramShape::Diamond {
                    (base_h * 1.12).min(canvas.h)
                } else {
                    base_h
                };
                let y = start_y + ri as f32 * (base_h + gap_y) - (nh - base_h) * 0.5;
                node_rects[nid] = Rect::new(x, y.clamp(canvas.y, canvas.bottom() - nh), node_w, nh);
            }
        }
    } else {
        let gap_y = if num_layers <= 1 {
            0.0
        } else {
            let desired: f32 = if max_edge_lbl_chars > 0 { 34.0 } else { 24.0 };
            desired.min((canvas.h * 0.42) / (num_layers - 1) as f32).max(16.0)
        };
        let node_h = ((canvas.h - gap_y * (num_layers - 1) as f32) / num_layers as f32).clamp(30.0, 54.0);
        let total_h = node_h * num_layers as f32 + gap_y * (num_layers - 1) as f32;
        let start_y = canvas.y + ((canvas.h - total_h) * 0.5).max(0.0);

        let gap_x = if max_per_layer <= 1 { 0.0 } else { 18.0 };
        let base_w = ((canvas.w - gap_x * (max_per_layer - 1) as f32) / max_per_layer as f32).clamp(72.0, 185.0);

        for (li, layer) in layers.iter().enumerate() {
            let eff_li = if reversed { num_layers - 1 - li } else { li };
            let y = start_y + eff_li as f32 * (node_h + gap_y);
            let cnt = layer.len();
            let row_w = cnt as f32 * base_w + (cnt.saturating_sub(1)) as f32 * gap_x;
            let start_x = canvas.x + ((canvas.w - row_w) * 0.5).max(0.0);
            for (ci, &nid) in layer.iter().enumerate() {
                node_rank[nid] = li;
                let x = start_x + ci as f32 * (base_w + gap_x);
                node_rects[nid] = Rect::new(x, y, base_w, node_h);
            }
        }
    }

    // 1. Subgraph containers (emitted behind edges and nodes)
    for (sg_idx, sg) in g.subgraphs.iter().enumerate() {
        if sg.members.is_empty() {
            continue;
        }
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for &nid in &sg.members {
            let r = node_rects[nid];
            min_x = min_x.min(r.x);
            min_y = min_y.min(r.y);
            max_x = max_x.max(r.right());
            max_y = max_y.max(r.bottom());
        }
        let sg_rect = Rect::new(
            (min_x - 10.0).max(rect.x + 6.0),
            (min_y - 20.0).max(inner_y + 2.0),
            ((max_x + 10.0).min(rect.right() - 6.0) - (min_x - 10.0).max(rect.x + 6.0)).max(40.0),
            ((max_y + 10.0).min(rect.bottom() - 6.0) - (min_y - 20.0).max(inner_y + 2.0)).max(30.0),
        );
        let sg_col = t.chart_palette[sg_idx % t.chart_palette.len()];
        let sg_fill = if t.is_dark {
            sg_col.lerp(t.surface, 0.86)
        } else {
            sg_col.lerp(Color::WHITE, 0.92)
        };
        ctx.commands.push(DrawCmd::GroupStart {
            id: format!("diagram_subgraph_{sg_idx}"),
            label: sg.title.clone(),
        });
        ctx.commands.push(DrawCmd::Rect {
            rect: sg_rect,
            radius: 8.0,
            fill: Some(Fill::Solid(sg_fill)),
            stroke: Some(Stroke::dashed(sg_col.with_alpha(0.55), 1.0, vec![4.0, 3.0])),
            shadow: None,
        });
        let sg_lbl_st = TextStyle {
            family: t.body_family,
            weight: FontWeight::Bold,
            italic: false,
            size_pt: 8.2,
            line_height: 1.15,
            letter_spacing: 0.4,
            color: Color::ensure_wcag_contrast(sg_col, sg_fill, 4.6),
        };
        ctx.emit_text(
            &sg.title.to_uppercase(),
            sg_lbl_st,
            Rect::new(sg_rect.x + 8.0, sg_rect.y + 4.0, (sg_rect.w - 16.0).max(30.0), 12.0),
            TextAlign::Left,
            sg_fill,
            false,
            SemanticKind::Chrome,
            "diagram_subgraph",
            group,
            false,
            true,
        );
        ctx.commands.push(DrawCmd::GroupEnd);
    }

    // 2. Edges + arrowheads + midpoint labels
    let edge_color = if t.is_dark {
        Color::rgb(148, 163, 184)
    } else {
        Color::rgb(100, 116, 139)
    };
    let mut deferred_labels: Vec<(Point, String, Color)> = Vec::new();

    for (e_idx, edge) in g.edges.iter().enumerate() {
        let ra = node_rects[edge.from];
        let rb = node_rects[edge.to];
        let is_back = node_rank[edge.to] <= node_rank[edge.from];

        let col = match edge.style {
            EdgeStyle::Thick => t.accent,
            EdgeStyle::Dashed => t.accent_secondary,
            EdgeStyle::Solid => edge_color,
        };
        let stroke = match edge.style {
            EdgeStyle::Solid => Stroke::solid(col, 1.45),
            EdgeStyle::Dashed => Stroke::dashed(col, 1.35, vec![4.5, 3.2]),
            EdgeStyle::Thick => Stroke::solid(col, 2.2),
        };

        let (mid_pt, tip_pt, tangent_dx, tangent_dy) = if is_back {
            // Smooth outer arc below (LR) or to the right (TD) so cycle edges never cut through boxes!
            let (p0, p1, ctrl) = if is_horiz {
                let p0 = Point::new(ra.x + ra.w * 0.5, ra.bottom());
                let p1 = Point::new(rb.x + rb.w * 0.5, rb.bottom() + 2.0);
                let arc_y = (ra.bottom().max(rb.bottom()) + 44.0).min(rect.bottom() - 10.0);
                (p0, p1, Point::new((p0.x + p1.x) * 0.5, arc_y))
            } else {
                let p0 = Point::new(ra.right(), ra.y + ra.h * 0.5);
                let p1 = Point::new(rb.right() + 2.0, rb.y + rb.h * 0.5);
                let arc_x = (ra.right().max(rb.right()) + 34.0).min(rect.right() - 10.0);
                (p0, p1, Point::new(arc_x, (p0.y + p1.y) * 0.5))
            };
            ctx.commands.push(DrawCmd::Path {
                ops: vec![PathOp::MoveTo(p0), PathOp::QuadTo(ctrl, p1)],
                fill: None,
                stroke: Some(stroke),
            });
            let mid = Point::new(
                0.25 * p0.x + 0.5 * ctrl.x + 0.25 * p1.x,
                0.25 * p0.y + 0.5 * ctrl.y + 0.25 * p1.y,
            );
            (mid, p1, p1.x - ctrl.x, p1.y - ctrl.y)
        } else if is_horiz {
            let (p0, p1) = if !reversed {
                (
                    Point::new(ra.right(), ra.y + ra.h * 0.5),
                    Point::new(rb.x - 1.5, rb.y + rb.h * 0.5),
                )
            } else {
                (
                    Point::new(ra.x, ra.y + ra.h * 0.5),
                    Point::new(rb.right() + 1.5, rb.y + rb.h * 0.5),
                )
            };
            if (p0.y - p1.y).abs() < 2.0 {
                // Straight native connector (`<p:cxnSp>` in PPTX!)
                ctx.commands.push(DrawCmd::Line {
                    x1: p0.x,
                    y1: p0.y,
                    x2: p1.x,
                    y2: p1.y,
                    stroke,
                });
            } else {
                let mx = (p0.x + p1.x) * 0.5;
                ctx.commands.push(DrawCmd::Path {
                    ops: vec![
                        PathOp::MoveTo(p0),
                        PathOp::CubicTo(Point::new(mx, p0.y), Point::new(mx, p1.y), p1),
                    ],
                    fill: None,
                    stroke: Some(stroke),
                });
            }
            let mid = Point::new((p0.x + p1.x) * 0.5, (p0.y + p1.y) * 0.5);
            (mid, p1, if !reversed { 1.0 } else { -1.0 }, 0.0)
        } else {
            let (p0, p1) = if !reversed {
                (
                    Point::new(ra.x + ra.w * 0.5, ra.bottom()),
                    Point::new(rb.x + rb.w * 0.5, rb.y - 1.5),
                )
            } else {
                (
                    Point::new(ra.x + ra.w * 0.5, ra.y),
                    Point::new(rb.x + rb.w * 0.5, rb.bottom() + 1.5),
                )
            };
            if (p0.x - p1.x).abs() < 2.0 {
                ctx.commands.push(DrawCmd::Line {
                    x1: p0.x,
                    y1: p0.y,
                    x2: p1.x,
                    y2: p1.y,
                    stroke,
                });
            } else {
                let my = (p0.y + p1.y) * 0.5;
                ctx.commands.push(DrawCmd::Path {
                    ops: vec![
                        PathOp::MoveTo(p0),
                        PathOp::CubicTo(Point::new(p0.x, my), Point::new(p1.x, my), p1),
                    ],
                    fill: None,
                    stroke: Some(stroke),
                });
            }
            let mid = Point::new((p0.x + p1.x) * 0.5, (p0.y + p1.y) * 0.5);
            (mid, p1, 0.0, if !reversed { 1.0 } else { -1.0 })
        };

        emit_arrowhead(ctx, tip_pt, tangent_dx, tangent_dy, col);
        if !edge.label.is_empty() {
            let _ = e_idx;
            deferred_labels.push((mid_pt, edge.label.clone(), col));
        }
    }

    // 3. Diagram Nodes (grouped as editable `<p:grpSp>` in PPTX & semantic `<g>` in SVG!)
    for (nid, item) in g.nodes.iter().enumerate() {
        let nr = node_rects[nid];
        let (fill_c, border_c) = node_palette(t, item.shape, nid);

        ctx.commands.push(DrawCmd::GroupStart {
            id: format!("diagram_node_{}", item.id),
            label: format!("{} ({})", item.label.replace('\n', " "), item.id),
        });

        match item.shape {
            DiagramShape::Rect => {
                ctx.commands.push(DrawCmd::Rect {
                    rect: nr,
                    radius: 5.0,
                    fill: Some(Fill::Solid(fill_c)),
                    stroke: Some(Stroke::solid(border_c, 1.35)),
                    shadow: t.card_shadow,
                });
            }
            DiagramShape::Rounded => {
                ctx.commands.push(DrawCmd::Rect {
                    rect: nr,
                    radius: (nr.h * 0.42).min(18.0),
                    fill: Some(Fill::Solid(fill_c)),
                    stroke: Some(Stroke::solid(border_c, 1.45)),
                    shadow: t.card_shadow,
                });
            }
            DiagramShape::Database => {
                ctx.commands.push(DrawCmd::Shape {
                    rect: nr,
                    kind: ShapeKind::Cylinder,
                    fill: Some(Fill::Solid(fill_c)),
                    stroke: Some(Stroke::solid(border_c, 1.4)),
                    shadow: t.card_shadow,
                });
            }
            DiagramShape::Diamond => {
                ctx.commands.push(DrawCmd::Shape {
                    rect: nr,
                    kind: ShapeKind::Diamond,
                    fill: Some(Fill::Solid(fill_c)),
                    stroke: Some(Stroke::solid(border_c, 1.4)),
                    shadow: t.card_shadow,
                });
            }
        }

        // Fit centered node label inside inscribed safe box without overflowing
        let (tx_pad, ty_top_pad, ty_bot_pad) = match item.shape {
            DiagramShape::Diamond => (nr.w * 0.16, nr.h * 0.16, nr.h * 0.16),
            DiagramShape::Database => (8.0, (nr.h * 0.24).max(10.0), 6.0),
            DiagramShape::Rounded | DiagramShape::Rect => (8.0, 5.0, 5.0),
        };
        let avail_tw = (nr.w - tx_pad * 2.0).max(28.0);
        let avail_th = (nr.h - ty_top_pad - ty_bot_pad).max(14.0);
        let ink = Color::ensure_wcag_contrast(t.ink, fill_c, 5.0);

        let mut pt = ctx.scaled(10.0);
        let mut measured_h = avail_th;
        while pt >= 8.2 {
            let probe = TextStyle {
                family: t.body_family,
                weight: FontWeight::SemiBold,
                italic: false,
                size_pt: pt,
                line_height: 1.2,
                letter_spacing: 0.0,
                color: ink,
            };
            let m = layout_text(
                ctx.fonts,
                &item.label,
                probe,
                avail_tw,
                TextAlign::Center,
                Point::default(),
                false,
            );
            measured_h = m.height;
            if m.height <= avail_th + 1.0 && m.width <= avail_tw + 1.0 {
                break;
            }
            pt -= 0.6;
        }
        let lbl_st = TextStyle {
            family: t.body_family,
            weight: FontWeight::SemiBold,
            italic: false,
            size_pt: pt.max(8.2),
            line_height: 1.2,
            letter_spacing: 0.0,
            color: ink,
        };
        let text_y = nr.y + ty_top_pad + ((avail_th - measured_h) * 0.5).max(0.0);
        ctx.emit_text(
            &item.label,
            lbl_st,
            Rect::new(nr.x + tx_pad, text_y, avail_tw, avail_th),
            TextAlign::Center,
            fill_c,
            false,
            SemanticKind::FlowDiagram,
            "diagram_node",
            group,
            false,
            true,
        );

        ctx.commands.push(DrawCmd::GroupEnd);
    }

    // 4. Edge label pills (rendered on top so text is crisp over arrows)
    for (mid, label, col) in deferred_labels {
        let pill_bg = t.surface;
        let lbl_st = TextStyle {
            family: t.body_family,
            weight: FontWeight::SemiBold,
            italic: false,
            size_pt: 8.2,
            line_height: 1.15,
            letter_spacing: 0.0,
            color: Color::ensure_wcag_contrast(col, pill_bg, 4.8),
        };
        let m = layout_text(ctx.fonts, &label, lbl_st, 120.0, TextAlign::Center, Point::default(), false);
        let pw = (m.width + 10.0).clamp(24.0, 124.0);
        let ph = (m.height + 4.0).clamp(13.0, 20.0);
        let pr = Rect::new(
            (mid.x - pw * 0.5).clamp(rect.x + 4.0, rect.right() - pw - 4.0),
            (mid.y - ph * 0.5).clamp(rect.y + 4.0, rect.bottom() - ph - 4.0),
            pw,
            ph,
        );
        ctx.commands.push(DrawCmd::Rect {
            rect: pr,
            radius: ph * 0.45,
            fill: Some(Fill::Solid(pill_bg)),
            stroke: Some(Stroke::solid(col.with_alpha(0.45), 0.75)),
            shadow: None,
        });
        ctx.emit_text(
            &label,
            lbl_st,
            Rect::new(pr.x + 2.0, pr.y + 1.5, pr.w - 4.0, pr.h - 2.0),
            TextAlign::Center,
            pill_bg,
            false,
            SemanticKind::Chrome,
            "diagram_edge_lbl",
            group,
            false,
            true,
        );
    }

    ctx.push_box(
        SemanticKind::FlowDiagram,
        rect,
        rect,
        format!("diagram:{}", d.title),
        overlap_group,
        true,
        true,
    );
}

fn node_palette(t: &crate::theme::Theme, shape: DiagramShape, idx: usize) -> (Color, Color) {
    match shape {
        DiagramShape::Rounded => (t.accent_soft, t.accent),
        DiagramShape::Database => (t.positive_soft, t.positive),
        DiagramShape::Diamond => (t.warning_soft, t.warning),
        DiagramShape::Rect => {
            let accent = t.chart_palette[idx % t.chart_palette.len()];
            let fill = if t.is_dark {
                t.surface_soft
            } else {
                accent.lerp(Color::WHITE, 0.94)
            };
            (fill, accent)
        }
    }
}

fn emit_arrowhead(ctx: &mut LayoutCtx<'_>, tip: Point, dx: f32, dy: f32, col: Color) {
    let len = dx.hypot(dy).max(1e-4);
    let ux = dx / len;
    let uy = dy / len;
    let px = -uy;
    let py = ux;
    let head_len = 7.0;
    let half_w = 3.4;
    let base = Point::new(tip.x - ux * head_len, tip.y - uy * head_len);
    let p1 = Point::new(base.x + px * half_w, base.y + py * half_w);
    let p2 = Point::new(base.x - px * half_w, base.y - py * half_w);
    ctx.commands.push(DrawCmd::Polyline {
        points: vec![tip, p1, p2],
        stroke: None,
        fill: Some(Fill::Solid(col)),
        closed: true,
    });
}

fn has_cycle_back_edge(g: &DiagramGraph, layers: &[Vec<usize>]) -> bool {
    let mut rank = vec![0usize; g.nodes.len()];
    for (li, layer) in layers.iter().enumerate() {
        for &nid in layer {
            rank[nid] = li;
        }
    }
    g.edges.iter().any(|e| rank[e.to] <= rank[e.from])
}

/// Sugiyama-style topological longest-path layering + 2-pass barycenter crossing reduction.
fn compute_layers(g: &DiagramGraph) -> Vec<Vec<usize>> {
    let n = g.nodes.len();
    if n == 0 {
        return Vec::new();
    }

    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut indeg = vec![0usize; n];
    for e in &g.edges {
        if e.from != e.to {
            adj[e.from].push(e.to);
            indeg[e.to] += 1;
        }
    }

    // Kahn topological ordering with deterministic cycle fallback
    let mut q = VecDeque::new();
    for (i, &deg) in indeg.iter().enumerate() {
        if deg == 0 {
            q.push_back(i);
        }
    }
    let mut topo = Vec::with_capacity(n);
    let mut visited = vec![false; n];
    while topo.len() < n {
        if let Some(u) = q.pop_front() {
            if visited[u] {
                continue;
            }
            visited[u] = true;
            topo.push(u);
            for &v in &adj[u] {
                indeg[v] = indeg[v].saturating_sub(1);
                if indeg[v] == 0 && !visited[v] {
                    q.push_back(v);
                }
            }
        } else if let Some(next_unvisited) = visited.iter().position(|&v| !v) {
            // Break cycle deterministically by picking first unvisited node
            q.push_back(next_unvisited);
        } else {
            break;
        }
    }

    let mut topo_pos = vec![0usize; n];
    for (pos, &u) in topo.iter().enumerate() {
        topo_pos[u] = pos;
    }

    // Longest-path rank assignment ignoring back-edges (`topo_pos[v] <= topo_pos[u]`)
    let mut rank = vec![0usize; n];
    for &u in &topo {
        for &v in &adj[u] {
            if topo_pos[v] > topo_pos[u] {
                rank[v] = rank[v].max(rank[u] + 1);
            }
        }
    }

    let max_rank = rank.iter().copied().max().unwrap_or(0);
    let mut layers: Vec<Vec<usize>> = vec![Vec::new(); max_rank + 1];
    for (nid, &r) in rank.iter().enumerate() {
        layers[r].push(nid);
    }

    // 2-pass barycenter crossing reduction (forward then backward)
    let mut parents: Vec<Vec<usize>> = vec![Vec::new(); n];
    for e in &g.edges {
        if rank[e.from] < rank[e.to] {
            parents[e.to].push(e.from);
        }
    }
    for _ in 0..2 {
        let mut pos_in_layer = vec![0.0_f32; n];
        for layer in &layers {
            for (idx, &nid) in layer.iter().enumerate() {
                pos_in_layer[nid] = idx as f32;
            }
        }
        for layer in layers.iter_mut().skip(1) {
            layer.sort_by(|&a, &b| {
                let ba = barycenter(&parents[a], &pos_in_layer, pos_in_layer[a]);
                let bb = barycenter(&parents[b], &pos_in_layer, pos_in_layer[b]);
                ba.total_cmp(&bb).then(a.cmp(&b))
            });
            for (idx, &nid) in layer.iter().enumerate() {
                pos_in_layer[nid] = idx as f32;
            }
        }
        let rev_count = layers.len().saturating_sub(1);
        for layer in layers[..rev_count].iter_mut().rev() {
            layer.sort_by(|&a, &b| {
                let ca: Vec<usize> = adj[a].iter().copied().filter(|&v| rank[v] > rank[a]).collect();
                let cb: Vec<usize> = adj[b].iter().copied().filter(|&v| rank[v] > rank[b]).collect();
                let ba = barycenter(&ca, &pos_in_layer, pos_in_layer[a]);
                let bb = barycenter(&cb, &pos_in_layer, pos_in_layer[b]);
                ba.total_cmp(&bb).then(a.cmp(&b))
            });
            for (idx, &nid) in layer.iter().enumerate() {
                pos_in_layer[nid] = idx as f32;
            }
        }
    }

    layers
}

fn barycenter(neighbors: &[usize], pos: &[f32], fallback: f32) -> f32 {
    if neighbors.is_empty() {
        return fallback;
    }
    let sum: f32 = neighbors.iter().map(|&u| pos[u]).sum();
    sum / neighbors.len() as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mermaid_shapes_edges_subgraphs_and_cycles() {
        let mmd = r#"
flowchart LR
  %% Pipeline architecture
  subgraph Core["Rust Core"]
    A[Markdown / .kd] -->|Parse| B(Layered AST)
    B --> C{0 Defects?}
  end
  C -->|Yes| D[(OOXML + PDF)]
  C -.->|Autofix| B
"#;
        let g = parse_mermaid_flowchart(mmd);
        assert_eq!(g.dir, FlowDirection::LR);
        assert_eq!(g.nodes.len(), 4);
        assert_eq!(g.nodes[0].shape, DiagramShape::Rect);
        assert_eq!(g.nodes[1].shape, DiagramShape::Rounded);
        assert_eq!(g.nodes[2].shape, DiagramShape::Diamond);
        assert_eq!(g.nodes[3].shape, DiagramShape::Database);
        assert_eq!(g.edges.len(), 4);
        assert_eq!(g.edges[0].label, "Parse");
        assert_eq!(g.edges[3].style, EdgeStyle::Dashed);
        assert_eq!(g.edges[3].label, "Autofix");
        assert_eq!(g.subgraphs.len(), 1);
        assert_eq!(g.subgraphs[0].title, "Rust Core");
        assert_eq!(g.subgraphs[0].members.len(), 3);

        let layers = compute_layers(&g);
        assert_eq!(layers.len(), 4);
    }
}
