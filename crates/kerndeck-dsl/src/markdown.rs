//! Direct Markdown (`.md`) to KernDeck `Document` compiler with frontmatter, GFM tables,
//! inline CSV charts, KPI cards, GitHub callouts, quotes, images, and LaTeX math.

use crate::ast::*;
use crate::csv::populate_chart_from_csv;
use crate::math::{render_inline_math, render_latex_expr};
use crate::parser::{ParseError, parse_document};
use kerndeck_core::{DocKind, ImageFit, PageSize, SlideTransition};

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
            "transition" => {
                if let Some(tr) = SlideTransition::parse(&val) {
                    doc.transition = tr;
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

    let body = parse_md_blocks(&lines[i..], Some((&mut slide, slide_idx)));
    slide.body.extend(body);

    // Populate document title/author fallback from first cover slide
    if slide_idx == 0 && doc.title.is_empty() && !slide.title.is_empty() {
        doc.title = slide.title.clone();
    }
    slide
}

fn parse_md_blocks(
    lines: &[&str],
    mut slide_ctx: Option<(&mut SlideNode, usize)>,
) -> Vec<Node> {
    let mut nodes = Vec::new();
    let mut i = 0;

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
            if let Some((slide, _)) = slide_ctx.as_mut() {
                parse_slide_comment_directives(inner, slide);
            }
            i += 1;
            continue;
        }

        // Multi-column fenced div container: `::: columns [weights=[1.1,0.9]] [gap=14]`
        if is_columns_open(trimmed) {
            let (node, consumed) = parse_md_columns(&lines[i..]);
            if let Some(n) = node {
                nodes.push(n);
            }
            i += consumed.max(1);
            continue;
        }

        // Stray closing `:::` outside a container
        if trimmed == ":::" {
            i += 1;
            continue;
        }

        // Headings `#`, `##`, `###`..`######`
        if let Some(h1) = trimmed.strip_prefix("# ") {
            if let Some((slide, slide_idx)) = slide_ctx.as_mut()
                && slide.title.is_empty()
            {
                slide.title = render_inline_math(h1.trim());
                if *slide_idx == 0 && slide.variant == SlideVariant::Standard {
                    slide.variant = SlideVariant::Cover;
                }
            } else {
                nodes.push(Node::Text(TextNode {
                    text: render_inline_math(h1.trim()),
                    heading_level: 1,
                    ..TextNode::default()
                }));
            }
            i += 1;
            continue;
        }
        if let Some(h2) = trimmed.strip_prefix("## ") {
            if let Some((slide, _)) = slide_ctx.as_mut() {
                if slide.title.is_empty() {
                    slide.title = render_inline_math(h2.trim());
                } else if slide.subtitle.is_empty() && slide.body.is_empty() && nodes.is_empty() {
                    slide.subtitle = render_inline_math(h2.trim());
                } else {
                    nodes.push(Node::Text(TextNode {
                        text: render_inline_math(h2.trim()),
                        heading_level: 2,
                        ..TextNode::default()
                    }));
                }
            } else {
                nodes.push(Node::Text(TextNode {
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
            nodes.push(Node::Text(TextNode {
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
            nodes.push(Node::Callout(CalloutNode {
                title: String::new(),
                text: format!("**{rendered}**"),
                tone: Tone::Soft,
                grow: 0.0,
            }));
            continue;
        }

        // Fenced block: ```chart:<kind>, ```kpi, or ```<lang> {3,5-7} title="..." code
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
                nodes.push(parse_md_chart_fence(chart_spec, &raw_body));
            } else if hdr.eq_ignore_ascii_case("kpi") {
                if let Some(node) = parse_md_kpi_fence(&raw_body) {
                    nodes.push(node);
                }
            } else if is_mermaid_fence(hdr) {
                nodes.push(parse_md_mermaid_fence(hdr, raw_body));
            } else {
                nodes.push(parse_md_code_fence(hdr, raw_body));
            }
            continue;
        }

        // Markdown Image `![caption](path)`
        if trimmed.starts_with("![")
            && let Some((cap, path)) = parse_md_image(trimmed)
        {
            nodes.push(Node::Image(ImageNode {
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
            nodes.push(Node::Table(TableNode {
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
            nodes.push(parse_md_blockquote(&q_lines));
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
            nodes.push(Node::Bullets(BulletsNode {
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
                    || lt.starts_with(":::")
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
        if let Some((slide, _)) = slide_ctx.as_mut() {
            if slide.variant == SlideVariant::Cover
                && slide.subtitle.is_empty()
                && slide.body.is_empty()
                && nodes.is_empty()
            {
                slide.subtitle = joined;
                continue;
            } else if slide.variant == SlideVariant::Cover
                && slide.meta.is_empty()
                && slide.body.is_empty()
                && nodes.is_empty()
            {
                slide.meta = joined;
                continue;
            }
        }
        nodes.push(Node::Text(TextNode {
            text: joined,
            ..TextNode::default()
        }));
    }

    nodes
}

fn is_columns_open(trimmed: &str) -> bool {
    let Some(rest) = trimmed.strip_prefix(":::") else {
        return false;
    };
    let head = rest.split_whitespace().next().unwrap_or("");
    head.eq_ignore_ascii_case("columns") || head.eq_ignore_ascii_case("cols")
}

fn is_col_open(trimmed: &str) -> bool {
    let Some(rest) = trimmed.strip_prefix(":::") else {
        return false;
    };
    let head = rest.split_whitespace().next().unwrap_or("");
    head.eq_ignore_ascii_case("col") || head.eq_ignore_ascii_case("column")
}

/// Parse `::: columns [weights=[1.1,0.9]] [gap=14]` containing `::: col` blocks (nested or flat form).
fn parse_md_columns(lines: &[&str]) -> (Option<Node>, usize) {
    let header = lines[0].trim().trim_start_matches(":::").trim();
    let gap = extract_f32_attr(header, "gap").unwrap_or(14.0).clamp(4.0, 48.0);
    let mut explicit_weights = extract_num_array_attr(header, "weights");

    let mut cols: Vec<(Option<f32>, Vec<&str>)> = Vec::new();
    let mut cur_lines: Vec<&str> = Vec::new();
    let mut cur_weight: Option<f32> = None;
    let mut in_col = false;
    let mut in_fence = false;
    let mut i = 1usize;

    while i < lines.len() {
        let raw = lines[i];
        let t = raw.trim();
        if t.starts_with("```") {
            in_fence = !in_fence;
            cur_lines.push(raw);
            i += 1;
            continue;
        }
        if !in_fence {
            if is_col_open(t) {
                if in_col || !cur_lines.is_empty() {
                    cols.push((cur_weight, std::mem::take(&mut cur_lines)));
                }
                let col_hdr = t.trim_start_matches(":::").trim();
                cur_weight = extract_f32_attr(col_hdr, "grow")
                    .or_else(|| extract_f32_attr(col_hdr, "weight"));
                in_col = true;
                i += 1;
                continue;
            }
            if t == ":::" {
                if in_col {
                    cols.push((cur_weight, std::mem::take(&mut cur_lines)));
                    cur_weight = None;
                    in_col = false;
                    // Look ahead to the next non-empty line to distinguish nested vs flat `:::` closing.
                    let mut k = i + 1;
                    while k < lines.len() && lines[k].trim().is_empty() {
                        k += 1;
                    }
                    if k < lines.len() && is_col_open(lines[k].trim()) {
                        i = k;
                        continue;
                    }
                    if k < lines.len() && lines[k].trim() == ":::" {
                        i = k + 1; // consume outer closing `:::`
                        break;
                    }
                    i += 1;
                    break;
                } else {
                    if !cur_lines.is_empty() {
                        cols.push((cur_weight, std::mem::take(&mut cur_lines)));
                    }
                    i += 1;
                    break;
                }
            }
        }
        if !in_col && !t.is_empty() {
            in_col = true;
        }
        if in_col {
            cur_lines.push(raw);
        }
        i += 1;
    }

    if in_col && !cur_lines.is_empty() {
        cols.push((cur_weight, cur_lines));
    }

    let mut children = Vec::new();
    let mut per_col_weights = Vec::new();
    let mut any_col_weight = false;

    for (w_opt, col_lines) in cols {
        let col_nodes = parse_md_blocks(&col_lines, None);
        if col_nodes.is_empty() {
            continue;
        }
        if w_opt.is_some() {
            any_col_weight = true;
        }
        per_col_weights.push(w_opt.unwrap_or(1.0));
        if col_nodes.len() == 1 {
            children.push(col_nodes.into_iter().next().unwrap());
        } else {
            children.push(Node::Col {
                gap: 10.0,
                align: FlexAlign::Stretch,
                grow: 1.0,
                children: col_nodes,
            });
        }
    }

    if children.is_empty() {
        return (None, i);
    }

    if explicit_weights.is_empty() && any_col_weight {
        explicit_weights = per_col_weights;
    }
    let col_count = children.len().clamp(1, 4);
    let node = Node::Grid {
        cols: col_count,
        weights: explicit_weights,
        gap,
        grow: 1.0,
        children,
    };
    (Some(node), i)
}

/// Parse Markdown code fence header:
/// e.g. ````rust {3,5-7} title="engine.rs" line_numbers=true```` or ````sql{2,5-7} query.sql````
fn parse_md_code_fence(hdr: &str, code: String) -> Node {
    let mut lang = String::new();
    let mut title = String::new();
    let mut highlight = Vec::new();
    let mut line_numbers = true;
    let mut size: Option<f32> = Some(9.5);
    let mut tone = Tone::Default;

    let mut rest = hdr.trim();

    // Extract language token (stops at whitespace or `{`)
    if !rest.is_empty() {
        let lang_end = rest
            .find(|c: char| c.is_whitespace() || c == '{')
            .unwrap_or(rest.len());
        lang = rest[..lang_end].trim().to_string();
        rest = rest[lang_end..].trim();
    }

    // Extract optional `{3,5-7}` highlight brace spec anywhere in header
    if let Some(open) = rest.find('{')
        && let Some(rel_close) = rest[open + 1..].find('}')
    {
        let inner = &rest[open + 1..open + 1 + rel_close];
        highlight = parse_line_spec(inner);
        let before = rest[..open].trim();
        let after = rest[open + 1 + rel_close + 1..].trim();
        let combined = match (before.is_empty(), after.is_empty()) {
            (true, true) => String::new(),
            (false, true) => before.to_string(),
            (true, false) => after.to_string(),
            (false, false) => format!("{before} {after}"),
        };
        if let Some(t) = extract_kv_attr(&combined, "title").or_else(|| extract_kv_attr(&combined, "file")) {
            title = t;
        }
        if let Some(sz) = extract_f32_attr(&combined, "size") {
            size = Some(sz);
        }
        if let Some(tn) = extract_kv_attr(&combined, "tone").or_else(|| extract_bare_kv(&combined, "tone")) {
            tone = Tone::parse(&tn);
        }
        if combined.contains("line_numbers=false")
            || combined.contains("line-numbers=false")
            || combined.contains("no-line-numbers")
        {
            line_numbers = false;
        }
        if title.is_empty() {
            title = extract_bare_title(&combined);
        }
    } else {
        if let Some(t) = extract_kv_attr(rest, "title").or_else(|| extract_kv_attr(rest, "file")) {
            title = t;
        }
        if let Some(sz) = extract_f32_attr(rest, "size") {
            size = Some(sz);
        }
        if let Some(hl) = extract_kv_attr(rest, "highlight") {
            highlight = parse_line_spec(&hl);
        }
        if let Some(tn) = extract_kv_attr(rest, "tone").or_else(|| extract_bare_kv(rest, "tone")) {
            tone = Tone::parse(&tn);
        }
        if rest.contains("line_numbers=false")
            || rest.contains("line-numbers=false")
            || rest.contains("no-line-numbers")
        {
            line_numbers = false;
        }
        if title.is_empty() {
            title = extract_bare_title(rest);
        }
    }

    if lang.is_empty() {
        lang = "text".to_string();
    }

    Node::Code(CodeNode {
        lang,
        title,
        code,
        size,
        line_numbers,
        highlight,
        start_line: 1,
        tone,
        grow: 1.0,
    })
}

fn extract_bare_kv(s: &str, key: &str) -> Option<String> {
    let pat = format!("{key}=");
    let pos = s.find(&pat)? + pat.len();
    let rest = &s[pos..];
    if rest.starts_with('"') {
        return None;
    }
    let val = rest.split_whitespace().next()?.trim_matches(',');
    if val.is_empty() {
        None
    } else {
        Some(val.to_string())
    }
}

fn extract_f32_attr(s: &str, key: &str) -> Option<f32> {
    extract_bare_kv(s, key)
        .or_else(|| extract_kv_attr(s, key))?
        .parse::<f32>()
        .ok()
}

fn extract_num_array_attr(s: &str, key: &str) -> Vec<f32> {
    let pat = format!("{key}=[");
    let Some(pos) = s.find(&pat) else {
        return Vec::new();
    };
    let rest = &s[pos + pat.len()..];
    let Some(end) = rest.find(']') else {
        return Vec::new();
    };
    rest[..end]
        .split([',', ' '])
        .filter_map(|p| p.trim().parse::<f32>().ok())
        .filter(|&v| v > 0.0 && v.is_finite())
        .collect()
}

fn extract_bare_title(rest: &str) -> String {
    // Pick the first non-key=val, non-flag token (e.g. `engine.rs` or `"engine.rs"`).
    for tok in rest.split_whitespace() {
        if tok.contains('=') || tok == "no-line-numbers" {
            continue;
        }
        let cleaned = tok.trim_matches('"').trim_matches('\'');
        if !cleaned.is_empty() {
            return cleaned.to_string();
        }
    }
    String::new()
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
            "transition" => {
                if let Some(tr) = SlideTransition::parse(&val) {
                    slide.transition = Some(tr);
                }
            }
            _ => {}
        }
    }
}

fn is_mermaid_fence(hdr: &str) -> bool {
    let first = hdr.split_whitespace().next().unwrap_or("");
    first.eq_ignore_ascii_case("mermaid") || first.eq_ignore_ascii_case("diagram")
}

fn parse_md_mermaid_fence(hdr: &str, source: String) -> Node {
    let rest = hdr
        .split_once(char::is_whitespace)
        .map(|(_, r)| r.trim())
        .unwrap_or("");
    let title = extract_kv_attr(rest, "title").unwrap_or_default();
    let height = extract_f32_attr(rest, "height");
    Node::Diagram(DiagramNode {
        title,
        source,
        height,
        grow: 1.0,
    })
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

    #[test]
    fn parses_multicolumn_markdown_and_code_highlight_fences() {
        let md = r#"---
kind: deck
theme: keynote-dark
title: "Multi-Col Code Deck"
---

# Cover Slide

---
# Two-Column Nested + Three-Column Flat

::: columns weights=[1.15, 0.85] gap=16
::: col
```rust {2,4-6} title="kernel.rs"
use std::io;
pub fn run() {
    let x = 1;
    let y = 2;
    let z = x + y;
    println!("{z}");
}
```
:::
::: col
### Notes
- Fast compile
- Zero overflow
:::
:::

---
# Flat 3-Column Layout

::: columns
::: col
```python {1,3} line_numbers=false tone=soft
import kerndeck
# build
kerndeck.build("a.md", "out")
```
::: col
```sql{2} query.sql
-- audit
SELECT 1;
```
::: col
```yaml
theme: keynote-dark
```
:::
"#;
        let doc = parse_markdown(md).expect("parse multicol md");
        assert_eq!(doc.slides.len(), 3);

        // Slide 2: 2-column grid with custom weights & highlighted Rust code
        let Node::Grid { cols, weights, gap, children, .. } = &doc.slides[1].body[0] else {
            panic!("expected 2-col Grid, got {:?}", doc.slides[1].body);
        };
        assert_eq!(*cols, 2);
        assert_eq!(weights.as_slice(), &[1.15, 0.85]);
        assert!((*gap - 16.0).abs() < 0.01);
        assert_eq!(children.len(), 2);
        let Node::Code(rust_code) = &children[0] else {
            panic!("expected Code in col 0");
        };
        assert_eq!(rust_code.lang, "rust");
        assert_eq!(rust_code.title, "kernel.rs");
        assert_eq!(rust_code.highlight, vec![2, 4, 5, 6]);
        assert!(rust_code.line_numbers);

        // Slide 3: flat 3-column grid
        let Node::Grid { cols: cols3, children: ch3, .. } = &doc.slides[2].body[0] else {
            panic!("expected 3-col Grid");
        };
        assert_eq!(*cols3, 3);
        assert_eq!(ch3.len(), 3);
        let Node::Code(py_code) = &ch3[0] else {
            panic!("expected python code");
        };
        assert!(!py_code.line_numbers);
        assert_eq!(py_code.tone, Tone::Soft);
        assert_eq!(py_code.highlight, vec![1, 3]);
        let Node::Code(sql_code) = &ch3[1] else {
            panic!("expected sql code");
        };
        assert_eq!(sql_code.lang, "sql");
        assert_eq!(sql_code.title, "query.sql");
        assert_eq!(sql_code.highlight, vec![2]);

        // Unclosed / broken `::: columns` never hangs or panics
        let broken = "# Broken\n::: columns\n::: col\norphan text\n:::\n:::\n";
        let _ = parse_markdown(broken).expect("broken columns parses safely");
    }
}
