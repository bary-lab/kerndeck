//! Deterministic `.kd` DSL serializer so `eval --autofix` can output clean, re-parseable source.

use crate::ast::*;
use kerndeck_core::{DocKind, PageSize, SlideTransition, TextAlign};

fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn push_indent(out: &mut String, depth: usize) {
    for _ in 0..depth {
        out.push_str("  ");
    }
}

fn fmt_num(n: f64) -> String {
    if (n - n.round()).abs() < 1e-6 {
        format!("{}", n.round() as i64)
    } else {
        format!("{n:.2}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string()
    }
}

pub fn serialize_document(doc: &Document) -> String {
    let mut out = String::new();
    out.push_str("doc {\n");
    out.push_str(&format!(
        "  kind: {}\n",
        match doc.kind {
            DocKind::Deck => "deck",
            DocKind::Report => "report",
        }
    ));
    let theme_val = if doc.theme.contains('.') || doc.theme.contains('/') || doc.theme.contains(' ') {
        quote(&doc.theme)
    } else {
        doc.theme.clone()
    };
    out.push_str(&format!("  theme: {theme_val}\n"));
    let size_str = match doc.page_size {
        PageSize::Slide16x9 => "16:9",
        PageSize::Slide4x3 => "4:3",
        PageSize::A4 => "a4",
        PageSize::A4Landscape => "a4-landscape",
        PageSize::Letter => "letter",
        PageSize::Custom(_, _) => "16:9",
    };
    out.push_str(&format!("  size: {size_str}\n"));
    if !doc.title.is_empty() {
        out.push_str(&format!("  title: {}\n", quote(&doc.title)));
    }
    if !doc.subtitle.is_empty() {
        out.push_str(&format!("  subtitle: {}\n", quote(&doc.subtitle)));
    }
    if !doc.author.is_empty() {
        out.push_str(&format!("  author: {}\n", quote(&doc.author)));
    }
    if !doc.subject.is_empty() {
        out.push_str(&format!("  subject: {}\n", quote(&doc.subject)));
    }
    if !doc.keywords.is_empty() {
        out.push_str(&format!("  keywords: {}\n", quote(&doc.keywords)));
    }
    if !doc.footer.is_empty() {
        out.push_str(&format!("  footer: {}\n", quote(&doc.footer)));
    }
    if let Some(logo) = &doc.logo {
        out.push_str(&format!("  logo: {}\n", quote(logo)));
    }
    if let Some(accent) = &doc.accent_override {
        out.push_str(&format!("  accent: {}\n", quote(accent)));
    }
    if (doc.font_scale - 1.0).abs() > 1e-4 {
        out.push_str(&format!("  font_scale: {}\n", fmt_num(doc.font_scale as f64)));
    }
    if let Some(m) = doc.margin_override {
        out.push_str(&format!("  margin: {}\n", fmt_num(m as f64)));
    }
    if doc.transition != SlideTransition::None {
        out.push_str(&format!("  transition: {}\n", doc.transition.as_str()));
    }
    out.push_str("}\n");

    let kw = if doc.kind == DocKind::Report { "page" } else { "slide" };
    for slide in &doc.slides {
        out.push('\n');
        out.push_str(kw);
        if slide.variant != SlideVariant::Standard {
            out.push(' ');
            out.push_str(slide.variant.as_str());
        }
        if !slide.title.is_empty() && slide.variant == SlideVariant::Standard {
            out.push(' ');
            out.push_str(&quote(&slide.title));
        }
        out.push_str(" {\n");
        if !slide.kicker.is_empty() {
            out.push_str(&format!("  kicker: {}\n", quote(&slide.kicker)));
        }
        if !slide.title.is_empty() && slide.variant != SlideVariant::Standard {
            out.push_str(&format!("  title: {}\n", quote(&slide.title)));
        }
        if !slide.subtitle.is_empty() {
            out.push_str(&format!("  subtitle: {}\n", quote(&slide.subtitle)));
        }
        if !slide.meta.is_empty() {
            out.push_str(&format!("  meta: {}\n", quote(&slide.meta)));
        }
        if let Some(bg) = &slide.bg_override {
            out.push_str(&format!("  bg: {}\n", quote(bg)));
        }
        if let Some(bgi) = &slide.bg_image {
            out.push_str(&format!("  bg_image: {}\n", quote(bgi)));
        }
        if (slide.font_scale - 1.0).abs() > 1e-4 {
            out.push_str(&format!("  font_scale: {}\n", fmt_num(slide.font_scale as f64)));
        }
        if let Some(tr) = slide.transition {
            out.push_str(&format!("  transition: {}\n", tr.as_str()));
        }
        if (slide.gap - 14.0).abs() > 1e-4 {
            out.push_str(&format!("  gap: {}\n", fmt_num(slide.gap as f64)));
        }
        if let Some(notes) = &slide.notes {
            out.push_str(&format!("  notes: {}\n", quote(notes)));
        }
        for node in &slide.body {
            serialize_node(node, &mut out, 1);
        }
        out.push_str("}\n");
    }

    if !doc.flow_blocks.is_empty() {
        out.push_str("\npages {\n");
        for node in &doc.flow_blocks {
            serialize_node(node, &mut out, 1);
        }
        out.push_str("}\n");
    }

    out
}

fn serialize_node(node: &Node, out: &mut String, depth: usize) {
    push_indent(out, depth);
    match node {
        Node::Row { gap, align, grow, children } => {
            out.push_str(&format!(
                "row gap={} align={} grow={} {{\n",
                fmt_num(*gap as f64),
                align.as_str(),
                fmt_num(*grow as f64)
            ));
            for c in children {
                serialize_node(c, out, depth + 1);
            }
            push_indent(out, depth);
            out.push_str("}\n");
        }
        Node::Col { gap, align, grow, children } => {
            out.push_str(&format!(
                "col gap={} align={} grow={} {{\n",
                fmt_num(*gap as f64),
                align.as_str(),
                fmt_num(*grow as f64)
            ));
            for c in children {
                serialize_node(c, out, depth + 1);
            }
            push_indent(out, depth);
            out.push_str("}\n");
        }
        Node::Grid { cols, weights, gap, grow, children } => {
            out.push_str(&format!(
                "grid cols={} gap={} grow={}",
                cols,
                fmt_num(*gap as f64),
                fmt_num(*grow as f64)
            ));
            if !weights.is_empty() {
                let ws: Vec<String> = weights.iter().map(|&w| fmt_num(w as f64)).collect();
                out.push_str(&format!(" weights=[{}]", ws.join(", ")));
            }
            out.push_str(" {\n");
            for c in children {
                serialize_node(c, out, depth + 1);
            }
            push_indent(out, depth);
            out.push_str("}\n");
        }
        Node::Card(c) => {
            out.push_str("card");
            if !c.title.is_empty() {
                out.push_str(&format!(" title={}", quote(&c.title)));
            }
            if !c.subtitle.is_empty() {
                out.push_str(&format!(" subtitle={}", quote(&c.subtitle)));
            }
            if !c.tag.is_empty() {
                out.push_str(&format!(" tag={}", quote(&c.tag)));
            }
            if let Some(ic) = &c.icon {
                out.push_str(&format!(" icon={}", quote(ic)));
            }
            if c.tone != Tone::Default {
                out.push_str(&format!(" tone={}", c.tone.as_str()));
            }
            if let Some(p) = c.padding {
                out.push_str(&format!(" padding={}", fmt_num(p as f64)));
            }
            if (c.gap - 8.0).abs() > 1e-4 {
                out.push_str(&format!(" gap={}", fmt_num(c.gap as f64)));
            }
            if (c.grow - 1.0).abs() > 1e-4 {
                out.push_str(&format!(" grow={}", fmt_num(c.grow as f64)));
            }
            out.push_str(" {\n");
            for ch in &c.children {
                serialize_node(ch, out, depth + 1);
            }
            push_indent(out, depth);
            out.push_str("}\n");
        }
        Node::Text(t) => {
            let kw = match t.heading_level {
                1 => "h1",
                2 => "h2",
                3 => "h3",
                _ => "text",
            };
            out.push_str(&format!("{kw} {}", quote(&t.text)));
            if let Some(s) = t.size {
                out.push_str(&format!(" size={}", fmt_num(s as f64)));
            }
            if let Some(c) = &t.color {
                out.push_str(&format!(" color={}", quote(c)));
            }
            if t.bold {
                out.push_str(" bold=true");
            }
            if t.italic {
                out.push_str(" italic=true");
            }
            if t.muted {
                out.push_str(" muted=true");
            }
            if t.align != TextAlign::Left {
                let a = match t.align {
                    TextAlign::Center => "center",
                    TextAlign::Right => "right",
                    TextAlign::Left => "left",
                };
                out.push_str(&format!(" align={a}"));
            }
            if let Some(ref href) = t.link {
                out.push_str(&format!(" link={}", quote(href)));
            }
            if t.grow > 0.0 {
                out.push_str(&format!(" grow={}", fmt_num(t.grow as f64)));
            }
            out.push('\n');
        }
        Node::Bullets(b) => {
            out.push_str("bullets");
            if b.ordered {
                out.push_str(" ordered=true");
            }
            if let Some(s) = b.size {
                out.push_str(&format!(" size={}", fmt_num(s as f64)));
            }
            if let Some(g) = b.gap {
                out.push_str(&format!(" gap={}", fmt_num(g as f64)));
            }
            if let Some(c) = &b.color {
                out.push_str(&format!(" color={}", quote(c)));
            }
            if b.grow > 0.0 {
                out.push_str(&format!(" grow={}", fmt_num(b.grow as f64)));
            }
            out.push_str(" {\n");
            for item in &b.items {
                push_indent(out, depth + 1);
                out.push_str(&format!("- {}\n", quote(item)));
            }
            push_indent(out, depth);
            out.push_str("}\n");
        }
        Node::Kpi(k) => {
            out.push_str(&format!(
                "kpi {} label={}",
                quote(&k.value),
                quote(&k.label)
            ));
            if !k.delta.is_empty() {
                out.push_str(&format!(" delta={}", quote(&k.delta)));
            }
            if !k.sub.is_empty() {
                out.push_str(&format!(" sub={}", quote(&k.sub)));
            }
            out.push_str(&format!(" tone={}", k.tone.as_str()));
            if !k.spark.is_empty() {
                let s: Vec<String> = k.spark.iter().map(|&v| fmt_num(v)).collect();
                out.push_str(&format!(" spark=[{}]", s.join(", ")));
            }
            if (k.grow - 1.0).abs() > 1e-4 {
                out.push_str(&format!(" grow={}", fmt_num(k.grow as f64)));
            }
            out.push('\n');
        }
        Node::Chart(c) => {
            out.push_str(&format!("chart {}", c.kind.as_str()));
            if !c.title.is_empty() {
                out.push_str(&format!(" title={}", quote(&c.title)));
            }
            if !c.subtitle.is_empty() {
                out.push_str(&format!(" subtitle={}", quote(&c.subtitle)));
            }
            if !c.unit.is_empty() {
                out.push_str(&format!(" unit={}", quote(&c.unit)));
            }
            if !c.legend {
                out.push_str(" legend=false");
            }
            if let Some(h) = c.height {
                out.push_str(&format!(" height={}", fmt_num(h as f64)));
            }
            if (c.grow - 1.0).abs() > 1e-4 {
                out.push_str(&format!(" grow={}", fmt_num(c.grow as f64)));
            }
            out.push_str(" {\n");
            push_indent(out, depth + 1);
            let labs: Vec<String> = c.labels.iter().map(|l| quote(l)).collect();
            out.push_str(&format!("labels: [{}]\n", labs.join(", ")));
            for s in &c.series {
                push_indent(out, depth + 1);
                out.push_str(&format!("series {}", quote(&s.name)));
                if let Some(col) = &s.color {
                    out.push_str(&format!(" color={}", quote(col)));
                }
                let vals: Vec<String> = s.values.iter().map(|&v| fmt_num(v)).collect();
                out.push_str(&format!(": [{}]\n", vals.join(", ")));
            }
            push_indent(out, depth);
            out.push_str("}\n");
        }
        Node::Table(t) => {
            out.push_str(if t.is_matrix { "matrix" } else { "table" });
            if !t.title.is_empty() {
                out.push_str(&format!(" title={}", quote(&t.title)));
            }
            if let Some(hc) = t.highlight_col {
                out.push_str(&format!(" highlight_col={hc}"));
            }
            if t.compact {
                out.push_str(" compact=true");
            }
            if (t.grow - 1.0).abs() > 1e-4 {
                out.push_str(&format!(" grow={}", fmt_num(t.grow as f64)));
            }
            out.push_str(" {\n");
            if !t.headers.is_empty() {
                push_indent(out, depth + 1);
                let hs: Vec<String> = t.headers.iter().map(|h| quote(h)).collect();
                out.push_str(&format!("headers: [{}]\n", hs.join(", ")));
            }
            for r in &t.rows {
                push_indent(out, depth + 1);
                let cs: Vec<String> = r.iter().map(|c| quote(c)).collect();
                out.push_str(&format!("row: [{}]\n", cs.join(", ")));
            }
            push_indent(out, depth);
            out.push_str("}\n");
        }
        Node::Timeline(tl) => {
            out.push_str("timeline");
            if !tl.title.is_empty() {
                out.push_str(&format!(" title={}", quote(&tl.title)));
            }
            if tl.vertical {
                out.push_str(" direction=vertical");
            }
            if (tl.grow - 1.0).abs() > 1e-4 {
                out.push_str(&format!(" grow={}", fmt_num(tl.grow as f64)));
            }
            out.push_str(" {\n");
            for item in &tl.items {
                push_indent(out, depth + 1);
                out.push_str(&format!(
                    "item {} title={} desc={} status={}\n",
                    quote(&item.period),
                    quote(&item.title),
                    quote(&item.desc),
                    item.status.as_str()
                ));
            }
            push_indent(out, depth);
            out.push_str("}\n");
        }
        Node::Flow(f) => {
            out.push_str("flow");
            if !f.title.is_empty() {
                out.push_str(&format!(" title={}", quote(&f.title)));
            }
            if f.vertical {
                out.push_str(" direction=vertical");
            }
            if (f.grow - 1.0).abs() > 1e-4 {
                out.push_str(&format!(" grow={}", fmt_num(f.grow as f64)));
            }
            out.push_str(" {\n");
            for step in &f.steps {
                push_indent(out, depth + 1);
                out.push_str(&format!(
                    "step {} title={} desc={}",
                    quote(&step.badge),
                    quote(&step.title),
                    quote(&step.desc)
                ));
                if !step.tag.is_empty() {
                    out.push_str(&format!(" tag={}", quote(&step.tag)));
                }
                if step.tone != Tone::Default {
                    out.push_str(&format!(" tone={}", step.tone.as_str()));
                }
                out.push('\n');
            }
            push_indent(out, depth);
            out.push_str("}\n");
        }
        Node::Diagram(d) => {
            out.push_str("diagram");
            if !d.title.is_empty() {
                out.push_str(&format!(" title={}", quote(&d.title)));
            }
            if let Some(h) = d.height {
                out.push_str(&format!(" height={}", fmt_num(h as f64)));
            }
            if (d.grow - 1.0).abs() > 1e-4 {
                out.push_str(&format!(" grow={}", fmt_num(d.grow as f64)));
            }
            out.push_str(" \"\"\"\n");
            out.push_str(&d.source);
            if !d.source.ends_with('\n') {
                out.push('\n');
            }
            out.push_str("\"\"\"\n");
        }
        Node::Code(c) => {
            out.push_str(&format!("code lang={}", quote(&c.lang)));
            if !c.title.is_empty() {
                out.push_str(&format!(" title={}", quote(&c.title)));
            }
            if let Some(s) = c.size {
                out.push_str(&format!(" size={}", fmt_num(s as f64)));
            }
            if !c.line_numbers {
                out.push_str(" line_numbers=false");
            }
            if !c.highlight.is_empty() {
                out.push_str(&format!(" highlight=[{}]", format_line_ranges(&c.highlight)));
            }
            if c.start_line > 1 {
                out.push_str(&format!(" start_line={}", c.start_line));
            }
            if c.tone != Tone::Default {
                out.push_str(&format!(" tone={}", c.tone.as_str()));
            }
            if (c.grow - 1.0).abs() > 1e-4 {
                out.push_str(&format!(" grow={}", fmt_num(c.grow as f64)));
            }
            out.push_str(" \"\"\"\n");
            out.push_str(&c.code);
            if !c.code.ends_with('\n') {
                out.push('\n');
            }
            out.push_str("\"\"\"\n");
        }
        Node::Image(img) => {
            out.push_str(&format!("image {}", quote(&img.path)));
            if !img.caption.is_empty() {
                out.push_str(&format!(" caption={}", quote(&img.caption)));
            }
            if img.fit != kerndeck_core::ImageFit::Contain {
                out.push_str(&format!(" fit={}", img.fit.as_str()));
            }
            if let Some(r) = img.radius {
                out.push_str(&format!(" radius={}", fmt_num(r as f64)));
            }
            if let Some(h) = img.height {
                out.push_str(&format!(" height={}", fmt_num(h as f64)));
            }
            if (img.grow - 1.0).abs() > 1e-4 {
                out.push_str(&format!(" grow={}", fmt_num(img.grow as f64)));
            }
            out.push('\n');
        }
        Node::Quote(q) => {
            out.push_str(&format!("quote {}", quote(&q.text)));
            if !q.author.is_empty() {
                out.push_str(&format!(" author={}", quote(&q.author)));
            }
            if !q.role.is_empty() {
                out.push_str(&format!(" role={}", quote(&q.role)));
            }
            out.push_str(&format!(" tone={}", q.tone.as_str()));
            if q.grow > 0.0 {
                out.push_str(&format!(" grow={}", fmt_num(q.grow as f64)));
            }
            out.push('\n');
        }
        Node::Progress(p) => {
            out.push_str("progress");
            if !p.title.is_empty() {
                out.push_str(&format!(" title={}", quote(&p.title)));
            }
            if p.grow > 0.0 {
                out.push_str(&format!(" grow={}", fmt_num(p.grow as f64)));
            }
            out.push_str(" {\n");
            for it in &p.items {
                push_indent(out, depth + 1);
                out.push_str(&format!(
                    "item {} value={} max={}",
                    quote(&it.label),
                    fmt_num(it.value),
                    fmt_num(it.max)
                ));
                if !it.display.is_empty() {
                    out.push_str(&format!(" display={}", quote(&it.display)));
                }
                out.push_str(&format!(" tone={}\n", it.tone.as_str()));
            }
            push_indent(out, depth);
            out.push_str("}\n");
        }
        Node::Gantt(g) => {
            out.push_str("gantt");
            if !g.title.is_empty() {
                out.push_str(&format!(" title={}", quote(&g.title)));
            }
            if !g.columns.is_empty() {
                let cols: Vec<String> = g.columns.iter().map(|c| quote(c)).collect();
                out.push_str(&format!(" columns=[{}]", cols.join(", ")));
            }
            if (g.grow - 1.0).abs() > 1e-4 {
                out.push_str(&format!(" grow={}", fmt_num(g.grow as f64)));
            }
            out.push_str(" {\n");
            for task in &g.tasks {
                push_indent(out, depth + 1);
                out.push_str(&format!(
                    "task {} start={} end={}",
                    quote(&task.name),
                    fmt_num(task.start as f64),
                    fmt_num(task.end as f64)
                ));
                if !task.label.is_empty() {
                    out.push_str(&format!(" label={}", quote(&task.label)));
                }
                out.push_str(&format!(" tone={}\n", task.tone.as_str()));
            }
            push_indent(out, depth);
            out.push_str("}\n");
        }
        Node::Svg(sv) => {
            out.push_str(&format!("svg {}", quote(&sv.source)));
            if !sv.caption.is_empty() {
                out.push_str(&format!(" caption={}", quote(&sv.caption)));
            }
            if let Some(h) = sv.height {
                out.push_str(&format!(" height={}", fmt_num(h as f64)));
            }
            if (sv.grow - 1.0).abs() > 1e-4 {
                out.push_str(&format!(" grow={}", fmt_num(sv.grow as f64)));
            }
            out.push('\n');
        }
        Node::Toc(toc) => {
            out.push_str(&format!("toc title={}", quote(&toc.title)));
            if toc.grow > 0.0 {
                out.push_str(&format!(" grow={}", fmt_num(toc.grow as f64)));
            }
            out.push('\n');
        }
        Node::Footnote(fn_node) => {
            out.push_str(&format!("footnote {}\n", quote(&fn_node.text)));
        }
        Node::Callout(c) => {
            out.push_str("callout");
            if !c.title.is_empty() {
                out.push_str(&format!(" title={}", quote(&c.title)));
            }
            out.push_str(&format!(" tone={}", c.tone.as_str()));
            if c.grow > 0.0 {
                out.push_str(&format!(" grow={}", fmt_num(c.grow as f64)));
            }
            out.push_str(&format!(" {}\n", quote(&c.text)));
        }
        Node::Badge(b) => {
            out.push_str(&format!("badge {} tone={}\n", quote(&b.text), b.tone.as_str()));
        }
        Node::Divider => out.push_str("divider\n"),
        Node::Spacer(sz) => out.push_str(&format!("spacer size={}\n", fmt_num(*sz as f64))),
    }
}

fn format_line_ranges(lines: &[usize]) -> String {
    if lines.is_empty() {
        return String::new();
    }
    let mut sorted = lines.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let mut parts = Vec::new();
    let mut start = sorted[0];
    let mut prev = sorted[0];
    for &ln in &sorted[1..] {
        if ln == prev + 1 {
            prev = ln;
        } else {
            if start == prev {
                parts.push(start.to_string());
            } else {
                parts.push(format!("{start}..{prev}"));
            }
            start = ln;
            prev = ln;
        }
    }
    if start == prev {
        parts.push(start.to_string());
    } else {
        parts.push(format!("{start}..{prev}"));
    }
    parts.join(", ")
}
