//! Direct Markdown (`.md`) to KernDeck `Document` compiler with frontmatter, GFM tables,
//! inline CSV charts, KPI cards, GitHub callouts, quotes, images, and LaTeX math.

use crate::ast::*;
use crate::csv::populate_chart_from_csv;
use crate::math::{render_inline_math, render_latex_expr};
use crate::parser::{ParseError, parse_document};
use kerndeck_core::{DocKind, ImageFit, PageSize};

/// Auto-detect `.md`/`.markdown` vs `.kd` DSL and parse into a unified `Document`.
pub fn parse_auto(src: &str, path_hint: Option<&str>) -> Result<Document, ParseError> {
    let is_md = path_hint
        .map(|p| {
            let low = p.to_ascii_lowercase();
            low.ends_with(".md") || low.ends_with(".markdown")
        })
        .unwrap_or_else(|| looks_like_markdown(src));

    if is_md {
        parse_markdown(src)
    } else {
        parse_document(src)
    }
}

fn looks_like_markdown(src: &str) -> bool {
    let trimmed = src.trim_start();
    trimmed.starts_with("---\n")
        || trimmed.starts_with("---\r\n")
        || trimmed.starts_with("# ")
        || trimmed.starts_with("## ")
}

/// Compile a Markdown presentation or report directly into a KernDeck `Document`.
pub fn parse_markdown(src: &str) -> Result<Document, ParseError> {
    let mut doc = Document::default();
    let mut rest = src;

    // 1. Optional YAML frontmatter (`---` ... `---`)
    let trimmed_start = rest.trim_start_matches('\u{feff}');
    if let Some(after_open) = trimmed_start
        .strip_prefix("---\n")
        .or_else(|| trimmed_start.strip_prefix("---\r\n"))
        && let Some(end_idx) = find_frontmatter_end(after_open)
    {
        let fm = &after_open[..end_idx];
        parse_frontmatter(fm, &mut doc);
        let next_pos = after_open[end_idx..]
            .find('\n')
            .map(|n| end_idx + n + 1)
            .unwrap_or(after_open.len());
        rest = after_open.get(next_pos..).unwrap_or("");
        rest = rest.trim_start_matches(['\r', '\n']);
    }

    // 2. Split into slide/page sections on horizontal rule `---` (ignoring fenced code blocks).
    let chunks = split_markdown_slides(rest);
    if chunks.is_empty() {
        return Ok(doc);
    }

    for (idx, chunk) in chunks.iter().enumerate() {
        let slide = parse_md_slide(chunk, idx, &mut doc);
        if !slide.title.is_empty() || !slide.body.is_empty() || !slide.subtitle.is_empty() {
            doc.slides.push(slide);
        }
    }

    if doc.title.is_empty()
        && let Some(first) = doc.slides.first()
    {
        doc.title = first.title.clone();
    }

    Ok(doc)
}

fn find_frontmatter_end(s: &str) -> Option<usize> {
    let mut offset = 0;
    for line in s.split_inclusive('\n') {
        if line.trim() == "---" {
            return Some(offset);
        }
        offset += line.len();
    }
    None
}

fn parse_frontmatter(fm: &str, doc: &mut Document) {
    for line in fm.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((k, raw_v)) = trimmed.split_once(':') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = raw_v
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .to_string();
        if val.is_empty() {
            continue;
        }
        match key.as_str() {
            "kind" => {
                if matches!(val.to_ascii_lowercase().as_str(), "report" | "pdf" | "doc") {
                    doc.kind = DocKind::Report;
                    if doc.page_size == PageSize::Slide16x9 {
                        doc.page_size = PageSize::A4;
                    }
                }
            }
            "theme" => doc.theme = val,
            "size" | "page_size" => {
                if let Some(ps) = PageSize::parse(&val) {
                    doc.page_size = ps;
                }
            }
            "title" => doc.title = val,
            "subtitle" => doc.subtitle = val,
            "author" => doc.author = val,
            "subject" => doc.subject = val,
            "keywords" => doc.keywords = val,
            "footer" => doc.footer = val,
            "logo" => doc.logo = Some(val),
            "accent" => doc.accent_override = Some(val),
            "font_scale" => {
                if let Ok(v) = val.parse::<f32>() {
                    doc.font_scale = v.clamp(0.65, 1.5);
                }
            }
            _ => {}
        }
    }
}

fn split_markdown_slides(src: &str) -> Vec<String> {
    let mut slides = Vec::new();
    let mut cur = String::new();
    let mut in_fence = false;

    for line in src.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            cur.push_str(line);
            cur.push('\n');
            continue;
        }
        if !in_fence && trimmed == "---" {
            if !cur.trim().is_empty() {
                slides.push(std::mem::take(&mut cur));
            }
            continue;
        }
        cur.push_str(line);
        cur.push('\n');
    }
    if !cur.trim().is_empty() {
        slides.push(cur);
    }
    slides
}

fn parse_md_slide(chunk: &str, slide_idx: usize, doc: &mut Document) -> SlideNode {
    let mut slide = SlideNode::default();
    let lines: Vec<&str> = chunk.lines().collect();
    let mut i = 0;

    // Inspect optional HTML directive comment `<!-- variant: cover | kicker: ... | notes: ... | bg_image: ... -->`
    while i < lines.len() {
        let t = lines[i].trim();
        if t.is_empty() {
            i += 1;
            continue;
        }
        if let Some(inner) = t.strip_prefix("<!--").and_then(|s| s.strip_suffix("-->")) {
            parse_slide_comment_directives(inner, &mut slide);
            i += 1;
            continue;
        }
        break;
    }

    // Parse slide body blocks
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();
        if trimmed.is_empty() {
            i += 1;
            continue;
        }

        // Inline HTML directive comment inside slide (e.g. speaker notes)
        if let Some(inner) = trimmed
            .strip_prefix("<!--")
            .and_then(|s| s.strip_suffix("-->"))
        {
            parse_slide_comment_directives(inner, &mut slide);
            i += 1;
            continue;
        }

        // Headings `#`, `##`, `###`
        if let Some(h1) = trimmed.strip_prefix("# ") {
            if slide.title.is_empty() {
                slide.title = render_inline_math(h1.trim());
                if slide_idx == 0 && slide.variant == SlideVariant::Standard {
                    slide.variant = SlideVariant::Cover;
                }
            } else {
                slide.body.push(Node::Text(TextNode {
                    text: render_inline_math(h1.trim()),
                    heading_level: 1,
                    ..TextNode::default()
                }));
            }
            i += 1;
            continue;
        }
        if let Some(h2) = trimmed.strip_prefix("## ") {
            if slide.title.is_empty() {
                slide.title = render_inline_math(h2.trim());
            } else if slide.subtitle.is_empty() && slide.body.is_empty() {
                slide.subtitle = render_inline_math(h2.trim());
            } else {
                slide.body.push(Node::Text(TextNode {
                    text: render_inline_math(h2.trim()),
                    heading_level: 2,
                    ..TextNode::default()
                }));
            }
            i += 1;
            continue;
        }
        if let Some(h3) = trimmed
            .strip_prefix("###### ")
            .or_else(|| trimmed.strip_prefix("##### "))
            .or_else(|| trimmed.strip_prefix("#### "))
            .or_else(|| trimmed.strip_prefix("### "))
        {
            slide.body.push(Node::Text(TextNode {
                text: render_inline_math(h3.trim()),
                heading_level: 3,
                ..TextNode::default()
            }));
            i += 1;
            continue;
        }

        // Display LaTeX math block `$$ ... $$`
        if trimmed.starts_with("$$") {
            let mut expr = String::new();
            if trimmed.len() > 4 && trimmed.ends_with("$$") {
                expr.push_str(&trimmed[2..trimmed.len() - 2]);
                i += 1;
            } else {
                expr.push_str(trimmed.trim_start_matches("$$"));
                i += 1;
                while i < lines.len() {
                    let lt = lines[i].trim();
                    if lt.ends_with("$$") {
                        expr.push(' ');
                        expr.push_str(lt.trim_end_matches("$$"));
                        i += 1;
                        break;
                    }
                    expr.push(' ');
                    expr.push_str(lt);
                    i += 1;
                }
            }
            let rendered = render_latex_expr(&expr);
            slide.body.push(Node::Callout(CalloutNode {
                title: String::new(),
                text: format!("**{rendered}**"),
                tone: Tone::Soft,
                grow: 0.0,
            }));
            continue;
        }

        // Fenced block: ```chart:<kind>, ```kpi, ```toc, or ```<lang> code
        if let Some(fence_hdr) = trimmed.strip_prefix("```") {
            let hdr = fence_hdr.trim();
            i += 1;
            let mut body_lines = Vec::new();
            while i < lines.len() && !lines[i].trim().starts_with("```") {
                body_lines.push(lines[i]);
                i += 1;
            }
            if i < lines.len() {
                i += 1; // consume closing ```
            }
            let raw_body = body_lines.join("\n");
            if let Some(chart_spec) = hdr.strip_prefix("chart:") {
                slide.body.push(parse_md_chart_fence(chart_spec, &raw_body));
            } else if hdr.eq_ignore_ascii_case("kpi") {
                if let Some(node) = parse_md_kpi_fence(&raw_body) {
                    slide.body.push(node);
                }
            } else {
                let mut parts = hdr.splitn(2, ' ');
                let lang = parts.next().unwrap_or("").trim().to_string();
                let title = parts.next().unwrap_or("").trim().trim_matches('"').to_string();
                slide.body.push(Node::Code(CodeNode {
                    lang,
                    title,
                    code: raw_body,
                    size: Some(9.5),
                    grow: 0.0,
                }));
            }
            continue;
        }

        // Markdown Image `![caption](path)`
        if trimmed.starts_with("![")
            && let Some((cap, path)) = parse_md_image(trimmed)
        {
            slide.body.push(Node::Image(ImageNode {
                path,
                caption: render_inline_math(&cap),
                fit: ImageFit::Contain,
                radius: Some(8.0),
                height: Some(240.0),
                grow: 1.0,
            }));
            i += 1;
            continue;
        }

        // GFM Table (`| col1 | col2 |` followed by `| --- | --- |`)
        if trimmed.starts_with('|')
            && i + 1 < lines.len()
            && is_md_table_separator(lines[i + 1].trim())
        {
            let headers = split_md_table_row(trimmed);
            i += 2; // skip header + separator
            let mut rows = Vec::new();
            while i < lines.len() && lines[i].trim().starts_with('|') {
                rows.push(split_md_table_row(lines[i].trim()));
                i += 1;
            }
            slide.body.push(Node::Table(TableNode {
                headers,
                rows,
                compact: true,
                ..TableNode::default()
            }));
            continue;
        }

        // Blockquotes (`> [!NOTE]` callout OR editorial `quote`)
        if trimmed.starts_with('>') {
            let mut q_lines = Vec::new();
            while i < lines.len() && lines[i].trim().starts_with('>') {
                q_lines.push(lines[i].trim().trim_start_matches('>').trim());
                i += 1;
            }
            slide.body.push(parse_md_blockquote(&q_lines));
            continue;
        }

        // Unordered or ordered bullet lists
        if is_unordered_bullet(trimmed) || is_ordered_bullet(trimmed) {
            let ordered = is_ordered_bullet(trimmed);
            let mut items = Vec::new();
            while i < lines.len() {
                let lt = lines[i].trim();
                if let Some(item) = strip_bullet(lt, ordered) {
                    items.push(render_inline_math(item));
                    i += 1;
                } else {
                    break;
                }
            }
            slide.body.push(Node::Bullets(BulletsNode {
                items,
                ordered,
                ..BulletsNode::default()
            }));
            continue;
        }

        // Regular paragraph (accumulate consecutive plain lines; always consume >= 1 line so malformed syntax never loops)
        let mut para = Vec::new();
        while i < lines.len() {
            let lt = lines[i].trim();
            if !para.is_empty()
                && (lt.is_empty()
                    || lt.starts_with('#')
                    || lt.starts_with("```")
                    || lt.starts_with("$$")
                    || lt.starts_with('>')
                    || lt.starts_with("![")
                    || lt.starts_with('|')
                    || lt.starts_with("<!--")
                    || is_unordered_bullet(lt)
                    || is_ordered_bullet(lt))
            {
                break;
            }
            para.push(lt);
            i += 1;
        }
        let joined = render_inline_math(&para.join(" "));
        if slide.variant == SlideVariant::Cover && slide.subtitle.is_empty() && slide.body.is_empty()
        {
            slide.subtitle = joined;
        } else if slide.variant == SlideVariant::Cover && slide.meta.is_empty() && slide.body.is_empty()
        {
            slide.meta = joined;
        } else {
            slide.body.push(Node::Text(TextNode {
                text: joined,
                ..TextNode::default()
            }));
        }
    }

    // Populate document title/author fallback from first cover slide
    if slide_idx == 0 && doc.title.is_empty() && !slide.title.is_empty() {
        doc.title = slide.title.clone();
    }
    slide
}

fn parse_slide_comment_directives(inner: &str, slide: &mut SlideNode) {
    for part in inner.split('|') {
        let Some((k, v)) = part.split_once(':') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim().trim_matches('"').to_string();
        match key.as_str() {
            "variant" | "layout" => {
                if let Some(sv) = SlideVariant::parse(&val) {
                    slide.variant = sv;
                }
            }
            "kicker" => slide.kicker = val,
            "subtitle" => slide.subtitle = render_inline_math(&val),
            "meta" => slide.meta = val,
            "notes" => slide.notes = Some(val),
            "bg" => slide.bg_override = Some(val),
            "bg_image" => slide.bg_image = Some(val),
            _ => {}
        }
    }
}

fn parse_md_chart_fence(spec: &str, csv_body: &str) -> Node {
    let mut parts = spec.splitn(2, char::is_whitespace);
    let kind_str = parts.next().unwrap_or("bar");
    let attr_str = parts.next().unwrap_or("");
    let kind = ChartKind::parse(kind_str).unwrap_or(ChartKind::Bar);
    let mut chart = ChartNode {
        kind,
        height: Some(225.0),
        grow: 1.0,
        ..ChartNode::default()
    };
    if let Some(t) = extract_kv_attr(attr_str, "title") {
        chart.title = t;
    }
    if let Some(st) = extract_kv_attr(attr_str, "subtitle") {
        chart.subtitle = st;
    }
    if let Some(u) = extract_kv_attr(attr_str, "unit") {
        chart.unit = u;
    }
    populate_chart_from_csv(&mut chart, csv_body);
    Node::Chart(chart)
}

fn parse_md_kpi_fence(body: &str) -> Option<Node> {
    let mut kpis = Vec::new();
    for line in body.lines() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        let cols: Vec<&str> = t.split('|').map(str::trim).collect();
        if cols.len() >= 2 {
            kpis.push(Node::Kpi(KpiNode {
                value: cols[0].to_string(),
                label: cols[1].to_string(),
                delta: cols.get(2).copied().unwrap_or("").to_string(),
                sub: String::new(),
                tone: cols.get(3).map(|s| Tone::parse(s)).unwrap_or(Tone::Accent),
                spark: Vec::new(),
                grow: 1.0,
            }));
        }
    }
    if kpis.is_empty() {
        None
    } else {
        let cols = kpis.len().clamp(1, 4);
        Some(Node::Grid {
            cols,
            weights: Vec::new(),
            gap: 12.0,
            grow: 0.0,
            children: kpis,
        })
    }
}

fn parse_md_blockquote(lines: &[&str]) -> Node {
    if lines.is_empty() {
        return Node::Callout(CalloutNode::default());
    }
    let first = lines[0];
    let alert = [
        ("[!NOTE]", "Note", Tone::Accent),
        ("[!TIP]", "Key Insight", Tone::Positive),
        ("[!IMPORTANT]", "Key Takeaway", Tone::Accent),
        ("[!WARNING]", "Risk & Watchout", Tone::Warning),
        ("[!CAUTION]", "Critical Caution", Tone::Danger),
    ];
    for (marker, title, tone) in alert {
        if let Some(rest) = first.strip_prefix(marker) {
            let mut text_parts = Vec::new();
            if !rest.trim().is_empty() {
                text_parts.push(rest.trim());
            }
            text_parts.extend_from_slice(&lines[1..]);
            return Node::Callout(CalloutNode {
                title: title.to_string(),
                text: render_inline_math(&text_parts.join(" ")),
                tone,
                grow: 0.0,
            });
        }
    }

    // Editorial pull-quote (`> "Quote text" — Author, Role`)
    let mut body_parts = Vec::new();
    let mut author = String::new();
    let mut role = String::new();
    for &l in lines {
        if let Some(attr) = l
            .strip_prefix("— ")
            .or_else(|| l.strip_prefix("-- "))
            .or_else(|| l.strip_prefix("—"))
        {
            if let Some((a, r)) = attr.split_once(',') {
                author = a.trim().to_string();
                role = r.trim().to_string();
            } else {
                author = attr.trim().to_string();
            }
        } else {
            body_parts.push(l);
        }
    }
    let text = render_inline_math(body_parts.join(" ").trim().trim_matches('"'));
    Node::Quote(QuoteNode {
        text,
        author,
        role,
        tone: Tone::Accent,
        grow: 0.0,
    })
}

fn extract_kv_attr(s: &str, key: &str) -> Option<String> {
    let pat = format!("{key}=\"");
    let pos = s.find(&pat)? + pat.len();
    let rest = &s[pos..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn parse_md_image(line: &str) -> Option<(String, String)> {
    let rest = line.strip_prefix("![")?;
    let cap_end = rest.find("](")?;
    let cap = &rest[..cap_end];
    let after = &rest[cap_end + 2..];
    let path_end = after.find(')')?;
    let path = &after[..path_end];
    Some((cap.to_string(), path.trim().to_string()))
}

fn is_md_table_separator(line: &str) -> bool {
    line.starts_with('|')
        && line.contains("---")
        && line
            .chars()
            .all(|c| matches!(c, '|' | '-' | ':' | ' ' | '\t'))
}

fn split_md_table_row(line: &str) -> Vec<String> {
    line.trim()
        .trim_start_matches('|')
        .trim_end_matches('|')
        .split('|')
        .map(|c| render_inline_math(c.trim()))
        .collect()
}

fn is_unordered_bullet(line: &str) -> bool {
    line.starts_with("- ") || line.starts_with("* ")
}

fn is_ordered_bullet(line: &str) -> bool {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    i > 0 && i + 1 < bytes.len() && bytes[i] == b'.' && bytes[i + 1] == b' '
}

fn strip_bullet(line: &str, ordered: bool) -> Option<&str> {
    if !ordered {
        line.strip_prefix("- ").or_else(|| line.strip_prefix("* "))
    } else if is_ordered_bullet(line) {
        let dot = line.find('.')?;
        Some(line[dot + 2..].trim())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_markdown_deck_with_frontmatter_kpi_csv_chart_table_and_math() {
        let md = r#"---
kind: deck
theme: executive
title: "Markdown Native Pitch"
author: "KernDeck Team"
---

# Markdown Native Presentations
Zero DSL learning curve — straight from `.md` to `.pptx` + `.pdf`.

---
<!-- kicker: 01 · TRACTION -->
# Revenue Growth & Unit Economics

```kpi
$48.2M | Annualized ARR | +380% YoY | positive
142% | Net Retention | +18 pts | accent
```

```chart:bar title="Quarterly ARR ($M)" unit="M"
Quarter,ARR
Q1,15.4
Q2,24.8
Q3,35.6
Q4,48.2
```

> [!IMPORTANT]
> Compounding efficiency follows $T(n) = O(n \log n)$ while ARR scaled from $20.2M to $48.2M.
"#;
        let doc = parse_auto(md, Some("pitch.md")).expect("parse md");
        assert_eq!(doc.title, "Markdown Native Pitch");
        assert_eq!(doc.slides.len(), 2);
        assert_eq!(doc.slides[0].variant, SlideVariant::Cover);
        assert_eq!(doc.slides[1].kicker, "01 · TRACTION");
        assert_eq!(doc.slides[1].body.len(), 3);
        if let Node::Callout(c) = &doc.slides[1].body[2] {
            assert!(c.text.contains("T(n) = O(n log n)"));
            assert!(c.text.contains("$48.2M"));
        } else {
            panic!("expected callout");
        }
    }
}
