//! Mixed Latin + CJK typography measurement, inline rich-span parsing, and kinsoku-aware line breaking.

use crate::registry::{FontRegistry, FontSlot};
use kerndeck_core::{
    FontFamily, FontWeight, Point, PositionedLine, PositionedSpan, TextAlign, TextStyle,
};

/// Returns true if `ch` is a CJK ideograph, Hiragana/Katakana, Hangul, or full-width CJK symbol/punctuation.
#[inline]
pub fn is_cjk_char(ch: char) -> bool {
    let cp = ch as u32;
    matches!(
        cp,
        0x2E80..=0x2FFF
            | 0x3000..=0x30FF
            | 0x3100..=0x31FF
            | 0x3200..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xAC00..=0xD7AF
            | 0xF900..=0xFAFF
            | 0xFE30..=0xFE4F
            | 0xFF00..=0xFFEF
            | 0x20000..=0x2A6DF
    )
}

/// Characters prohibited at the start of a wrapped line (CJK kinsoku `避头` + Latin closing punctuation).
#[inline]
fn is_no_line_start(ch: char) -> bool {
    matches!(
        ch,
        '，' | '。'
            | '、'
            | '！'
            | '？'
            | '：'
            | '；'
            | '）'
            | '】'
            | '》'
            | '」'
            | '』'
            | '”'
            | '’'
            | '·'
            | '…'
            | '—'
            | '％'
            | '‰'
            | '℃'
            | '.'
            | ','
            | '!'
            | '?'
            | ':'
            | ';'
            | ')'
            | ']'
            | '}'
            | '%'
    )
}

/// Characters prohibited at the end of a wrapped line (CJK kinsoku `避尾` + opening brackets/quotes).
#[inline]
fn is_no_line_end(ch: char) -> bool {
    matches!(
        ch,
        '（' | '【' | '《' | '「' | '『' | '“' | '‘' | '(' | '[' | '{' | '¥' | '$'
    )
}

#[inline]
fn is_cjk_ideograph_or_kana(ch: char) -> bool {
    let cp = ch as u32;
    matches!(
        cp,
        0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF
    )
}

#[inline]
fn is_latin_or_digit(ch: char) -> bool {
    ch.is_ascii_alphanumeric()
}

/// Optical spacing inserted between CJK ideographs and adjacent Latin/digits (professional editorial typesetting).
#[inline]
pub fn cjk_latin_gap(prev: char, next: char, size_pt: f32) -> f32 {
    if (is_cjk_ideograph_or_kana(prev) && is_latin_or_digit(next))
        || (is_latin_or_digit(prev) && is_cjk_ideograph_or_kana(next))
    {
        size_pt * 0.12
    } else {
        0.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RichSegment {
    pub text: String,
    pub style: TextStyle,
}

/// Parse lightweight inline markup (`***bold-italic***`, `**bold**`, `*italic*`, and `` `mono` ``) into styled segments.
pub fn parse_inline_markup(input: &str, base: TextStyle) -> Vec<RichSegment> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        // Bold + Italic: ***...***
        if i + 2 < chars.len()
            && chars[i] == '*'
            && chars[i + 1] == '*'
            && chars[i + 2] == '*'
            && let Some(close) = find_triple_star(&chars, i + 3)
        {
            if !cur.is_empty() {
                out.push(RichSegment {
                    text: std::mem::take(&mut cur),
                    style: base,
                });
            }
            let inner: String = chars[i + 3..close].iter().collect();
            if !inner.is_empty() {
                let mut st = base;
                st.weight = if base.weight >= FontWeight::Bold {
                    FontWeight::Black
                } else {
                    FontWeight::Bold
                };
                st.italic = true;
                out.push(RichSegment {
                    text: inner,
                    style: st,
                });
            }
            i = close + 3;
            continue;
        }
        // Bold: **...**
        if i + 1 < chars.len()
            && chars[i] == '*'
            && chars[i + 1] == '*'
            && let Some(close) = find_double_star(&chars, i + 2)
        {
            if !cur.is_empty() {
                out.push(RichSegment {
                    text: std::mem::take(&mut cur),
                    style: base,
                });
            }
            let inner: String = chars[i + 2..close].iter().collect();
            if !inner.is_empty() {
                let mut st = base;
                st.weight = if base.weight >= FontWeight::Bold {
                    FontWeight::Black
                } else {
                    FontWeight::Bold
                };
                out.push(RichSegment {
                    text: inner,
                    style: st,
                });
            }
            i = close + 2;
            continue;
        }
        // Italic: *...* (must not have inner leading/trailing spaces so math `2 * 3 * 4` stays literal)
        if chars[i] == '*'
            && i + 2 < chars.len()
            && !chars[i + 1].is_whitespace()
            && chars[i + 1] != '*'
            && let Some(close) = find_single_star(&chars, i + 1)
        {
            if !cur.is_empty() {
                out.push(RichSegment {
                    text: std::mem::take(&mut cur),
                    style: base,
                });
            }
            let inner: String = chars[i + 1..close].iter().collect();
            if !inner.is_empty() {
                let mut st = base;
                st.italic = true;
                out.push(RichSegment {
                    text: inner,
                    style: st,
                });
            }
            i = close + 1;
            continue;
        }
        // Inline code: `...`
        if chars[i] == '`'
            && let Some(close) = chars[i + 1..].iter().position(|&c| c == '`')
        {
            let close_idx = i + 1 + close;
            if !cur.is_empty() {
                out.push(RichSegment {
                    text: std::mem::take(&mut cur),
                    style: base,
                });
            }
            let inner: String = chars[i + 1..close_idx].iter().collect();
            if !inner.is_empty() {
                let mut st = base;
                st.family = FontFamily::Mono;
                st.size_pt = (base.size_pt * 0.92).max(8.0);
                out.push(RichSegment {
                    text: inner,
                    style: st,
                });
            }
            i = close_idx + 1;
            continue;
        }
        cur.push(chars[i]);
        i += 1;
    }

    if !cur.is_empty() || out.is_empty() {
        out.push(RichSegment {
            text: cur,
            style: base,
        });
    }
    out
}

fn find_triple_star(chars: &[char], start: usize) -> Option<usize> {
    let mut j = start;
    while j + 2 < chars.len() {
        if chars[j] == '*' && chars[j + 1] == '*' && chars[j + 2] == '*' {
            return Some(j);
        }
        j += 1;
    }
    None
}

fn find_double_star(chars: &[char], start: usize) -> Option<usize> {
    let mut j = start;
    while j + 1 < chars.len() {
        if chars[j] == '*' && chars[j + 1] == '*' {
            return Some(j);
        }
        j += 1;
    }
    None
}

fn find_single_star(chars: &[char], start: usize) -> Option<usize> {
    let mut j = start;
    while j < chars.len() {
        if chars[j] == '\n' {
            return None;
        }
        if chars[j] == '*' {
            if j > start && !chars[j - 1].is_whitespace() && chars.get(j + 1) != Some(&'*') {
                return Some(j);
            }
            return None;
        }
        j += 1;
    }
    None
}

/// Exact single-line width in points using loaded font metrics, kerning, letter-spacing, and CJK/Latin optical gaps.
pub fn measure_single_line(reg: &FontRegistry, text: &str, style: &TextStyle) -> f32 {
    let mut total = 0.0_f32;
    let mut prev_char: Option<char> = None;
    let mut prev_glyph: Option<(FontSlot, ttf_parser::GlyphId)> = None;

    for ch in text.chars() {
        if let Some(pc) = prev_char {
            total += cjk_latin_gap(pc, ch, style.size_pt);
        }
        if let Some(g) = reg.resolve_glyph(ch, style.family, style.weight, style.italic, style.size_pt)
        {
            if let Some((pslot, pgid)) = prev_glyph
                && pslot == g.slot
            {
                total += reg.kerning_pt(pslot, pgid, g.glyph_id, style.size_pt);
            }
            total += g.advance_pt + style.letter_spacing;
            prev_glyph = Some((g.slot, g.glyph_id));
        } else {
            total += reg.char_advance(ch, style.family, style.weight, style.italic, style.size_pt)
                + style.letter_spacing;
            prev_glyph = None;
        }
        prev_char = Some(ch);
    }
    if !text.is_empty() && style.letter_spacing > 0.0 {
        total = (total - style.letter_spacing).max(0.0);
    }
    total
}

#[derive(Debug, Clone)]
pub struct MeasuredText {
    pub lines: Vec<PositionedLine>,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone)]
struct StyledAtom {
    text: String,
    style: TextStyle,
    is_space: bool,
    is_newline: bool,
    width: f32,
}

/// Tokenize rich segments into breakable atoms (spaces, Latin words, kinsoku-grouped CJK units, hard newlines).
fn tokenize_rich_atoms(reg: &FontRegistry, segments: &[RichSegment]) -> Vec<StyledAtom> {
    let mut atoms: Vec<StyledAtom> = Vec::new();

    for seg in segments {
        let chars: Vec<char> = seg.text.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let ch = chars[i];
            if ch == '\n' {
                atoms.push(StyledAtom {
                    text: String::new(),
                    style: seg.style,
                    is_space: false,
                    is_newline: true,
                    width: 0.0,
                });
                i += 1;
                continue;
            }
            if ch == '\r' {
                i += 1;
                continue;
            }
            if ch == ' ' || ch == '\t' {
                let start = i;
                while i < chars.len() && (chars[i] == ' ' || chars[i] == '\t') {
                    i += 1;
                }
                let s: String = chars[start..i]
                    .iter()
                    .map(|&c| if c == '\t' { ' ' } else { c })
                    .collect();
                let width = measure_single_line(reg, &s, &seg.style);
                atoms.push(StyledAtom {
                    text: s,
                    style: seg.style,
                    is_space: true,
                    is_newline: false,
                    width,
                });
                continue;
            }
            if is_cjk_char(ch) {
                // Group leading `no_line_end` openers with the following char, and trailing `no_line_start` punctuation with the current char.
                let mut buf = String::new();
                buf.push(ch);
                i += 1;
                if is_no_line_end(ch) && i < chars.len() && chars[i] != '\n' && chars[i] != ' ' {
                    buf.push(chars[i]);
                    i += 1;
                }
                while i < chars.len() && is_no_line_start(chars[i]) {
                    buf.push(chars[i]);
                    i += 1;
                }
                let width = measure_single_line(reg, &buf, &seg.style);
                atoms.push(StyledAtom {
                    text: buf,
                    style: seg.style,
                    is_space: false,
                    is_newline: false,
                    width,
                });
                continue;
            }

            // Latin / numeric / symbol word chunk:
            // - Breaks after hyphens / em-dashes cleanly.
            // - Keeps short unit slashes intact (`tok/s`, `GB/s`, `Q1/Q2`, `A/B`, `24/7`, `H200/B200`)
            //   while still allowing long URLs and file paths to break after `/`.
            let mut buf = String::new();
            while i < chars.len() {
                let c = chars[i];
                if c == '\n' || c == '\r' || c == ' ' || c == '\t' {
                    break;
                }
                if is_cjk_char(c) {
                    // Attach trailing CJK closing punctuation to this Latin word to satisfy kinsoku!
                    if is_no_line_start(c) {
                        buf.push(c);
                        i += 1;
                        continue;
                    }
                    break;
                }
                buf.push(c);
                i += 1;
                if matches!(c, '-' | '—') && i < chars.len() && !is_no_line_start(chars[i]) {
                    break;
                }
                if c == '/' && i < chars.len() && !is_no_line_start(chars[i]) {
                    // Look ahead to see how long the segment after `/` is.
                    let mut look = i;
                    while look < chars.len()
                        && !matches!(chars[look], ' ' | '\t' | '\n' | '\r' | '/' | '-')
                        && !is_cjk_char(chars[look])
                    {
                        look += 1;
                    }
                    let tail_len = look - i;
                    let total_token_len = buf.chars().count() + tail_len;
                    // Only break after `/` for long paths/URLs, never short compound units like `tok/s` or `GB/s`.
                    if total_token_len >= 12 && tail_len >= 4 {
                        break;
                    }
                }
            }
            let width = measure_single_line(reg, &buf, &seg.style);
            atoms.push(StyledAtom {
                text: buf,
                style: seg.style,
                is_space: false,
                is_newline: false,
                width,
            });
        }
    }
    atoms
}

/// Lay out plain text (with optional inline `**bold**` / `*italic*` / `` `code` `` markup) within `max_width`.
pub fn layout_text(
    reg: &FontRegistry,
    text: &str,
    style: TextStyle,
    max_width: f32,
    align: TextAlign,
    origin: Point,
    parse_markup: bool,
) -> MeasuredText {
    let segments = if parse_markup {
        parse_inline_markup(text, style)
    } else {
        vec![RichSegment {
            text: text.to_string(),
            style,
        }]
    };
    layout_rich_text(reg, &segments, style, max_width, align, origin)
}

/// Optically balanced multi-line headline layout (eliminates 1-word orphans on 2–4 line titles
/// while strictly preserving the exact same line count and bounding box `max_width`).
pub fn layout_balanced_text(
    reg: &FontRegistry,
    text: &str,
    style: TextStyle,
    max_width: f32,
    align: TextAlign,
    origin: Point,
    parse_markup: bool,
) -> MeasuredText {
    let greedy = layout_text(reg, text, style, max_width, align, origin, parse_markup);
    // Only balance multi-line headlines (2..=4 lines) without explicit hard newlines.
    if greedy.lines.len() < 2 || greedy.lines.len() > 4 || text.contains('\n') {
        return greedy;
    }
    let target_lines = greedy.lines.len();
    let segments = if parse_markup {
        parse_inline_markup(text, style)
    } else {
        vec![RichSegment {
            text: text.to_string(),
            style,
        }]
    };

    // Binary search narrowest effective wrap width `w_opt` that preserves `target_lines`.
    let mut lo = (max_width * 0.52).max(60.0);
    let mut hi = max_width;
    let mut best_w = max_width;
    for _ in 0..8 {
        let mid = (lo + hi) * 0.5;
        let cand = layout_rich_text(reg, &segments, style, mid, TextAlign::Left, origin);
        if cand.lines.len() <= target_lines {
            best_w = mid;
            hi = mid;
        } else {
            lo = mid;
        }
    }
    if (max_width - best_w) < 6.0 {
        return greedy;
    }
    // Re-wrap at `best_w`, then re-align lines inside full `max_width` so Center/Right alignment stays centered in the box!
    let mut balanced = layout_rich_text(reg, &segments, style, best_w, TextAlign::Left, origin);
    if align != TextAlign::Left {
        for line in &mut balanced.lines {
            let new_x = match align {
                TextAlign::Left => origin.x,
                TextAlign::Center => origin.x + ((max_width - line.width) * 0.5).max(0.0),
                TextAlign::Right => origin.x + (max_width - line.width).max(0.0),
            };
            let dx = new_x - line.x;
            line.x = new_x;
            for span in &mut line.spans {
                span.x += dx;
            }
        }
    }
    balanced
}

pub fn layout_rich_text(
    reg: &FontRegistry,
    segments: &[RichSegment],
    base_style: TextStyle,
    max_width: f32,
    align: TextAlign,
    origin: Point,
) -> MeasuredText {
    let origin_x = origin.x;
    let origin_y = origin.y;
    let max_w = max_width.max(12.0);
    let atoms = tokenize_rich_atoms(reg, segments);
    let line_h = (base_style.size_pt * base_style.line_height).max(base_style.size_pt * 1.05);
    let asc_ratio = reg.ascender_ratio(base_style.family, base_style.weight, base_style.italic);
    // Vertically center the em-box inside the line box so leading is evenly split top & bottom.
    let leading = (line_h - base_style.size_pt).max(0.0);
    let baseline_offset = leading * 0.45 + base_style.size_pt * asc_ratio;

    let preserve_indent = base_style.family == FontFamily::Mono;
    let mut raw_lines: Vec<Vec<StyledAtom>> = Vec::new();
    let mut cur_line: Vec<StyledAtom> = Vec::new();
    let mut cur_w = 0.0_f32;

    for atom in atoms {
        if atom.is_newline {
            trim_trailing_spaces(&mut cur_line);
            raw_lines.push(std::mem::take(&mut cur_line));
            cur_w = 0.0;
            continue;
        }
        if atom.is_space && cur_line.is_empty() && !preserve_indent {
            continue;
        }

        let gap = last_char(&cur_line)
            .zip(atom.text.chars().next())
            .map_or(0.0, |(a, b)| cjk_latin_gap(a, b, atom.style.size_pt));

        if !cur_line.is_empty() && cur_w + gap + atom.width > max_w + 0.01 {
            if atom.is_space {
                // Drop trailing space at wrap point.
                trim_trailing_spaces(&mut cur_line);
                raw_lines.push(std::mem::take(&mut cur_line));
                cur_w = 0.0;
                continue;
            }
            trim_trailing_spaces(&mut cur_line);
            raw_lines.push(std::mem::take(&mut cur_line));
            cur_w = 0.0;
        }

        // If a single unbroken atom still exceeds `max_w` (e.g., long URL/identifier), char-split it cleanly!
        if cur_line.is_empty() && atom.width > max_w + 0.01 && atom.text.chars().count() > 1 {
            let mut piece = String::new();
            let mut piece_w = 0.0_f32;
            for ch in atom.text.chars() {
                let cw = reg.char_advance(
                    ch,
                    atom.style.family,
                    atom.style.weight,
                    atom.style.italic,
                    atom.style.size_pt,
                ) + atom.style.letter_spacing;
                if !piece.is_empty() && piece_w + cw > max_w + 0.01 {
                    let w = measure_single_line(reg, &piece, &atom.style);
                    raw_lines.push(vec![StyledAtom {
                        text: std::mem::take(&mut piece),
                        style: atom.style,
                        is_space: false,
                        is_newline: false,
                        width: w,
                    }]);
                    piece_w = 0.0;
                }
                piece.push(ch);
                piece_w += cw;
            }
            if !piece.is_empty() {
                let w = measure_single_line(reg, &piece, &atom.style);
                cur_line.push(StyledAtom {
                    text: piece,
                    style: atom.style,
                    is_space: false,
                    is_newline: false,
                    width: w,
                });
                cur_w = w;
            }
            continue;
        }

        let new_gap = last_char(&cur_line)
            .zip(atom.text.chars().next())
            .map_or(0.0, |(a, b)| cjk_latin_gap(a, b, atom.style.size_pt));
        cur_w += new_gap + atom.width;
        cur_line.push(atom);
    }

    if !cur_line.is_empty() || raw_lines.is_empty() {
        trim_trailing_spaces(&mut cur_line);
        raw_lines.push(cur_line);
    }

    // Merge consecutive atoms sharing the same `TextStyle` into clean `PositionedSpan`s.
    let mut lines = Vec::with_capacity(raw_lines.len());
    let mut widest = 0.0_f32;

    for (idx, line_atoms) in raw_lines.into_iter().enumerate() {
        let y_top = origin_y + idx as f32 * line_h;
        let y_baseline = y_top + baseline_offset;

        // Coalesce consecutive atoms with identical style while keeping exact CJK/Latin optical spacing.
        let mut merged_runs: Vec<(String, TextStyle)> = Vec::new();
        for a in line_atoms {
            if let Some((last_text, last_style)) = merged_runs.last_mut()
                && *last_style == a.style
            {
                last_text.push_str(&a.text);
                continue;
            }
            merged_runs.push((a.text, a.style));
        }

        // Measure total line width accurately.
        let mut span_widths = Vec::with_capacity(merged_runs.len());
        let mut line_w = 0.0_f32;
        let mut prev_end: Option<char> = None;
        for (txt, st) in &merged_runs {
            let inter_gap = prev_end
                .zip(txt.chars().next())
                .map_or(0.0, |(a, b)| cjk_latin_gap(a, b, st.size_pt));
            let sw = measure_single_line(reg, txt, st);
            span_widths.push((inter_gap, sw));
            line_w += inter_gap + sw;
            if let Some(lc) = txt.chars().last() {
                prev_end = Some(lc);
            }
        }

        let start_x = match align {
            TextAlign::Left => origin_x,
            TextAlign::Center => origin_x + ((max_width - line_w) * 0.5).max(0.0),
            TextAlign::Right => origin_x + (max_width - line_w).max(0.0),
        };

        let mut cursor_x = start_x;
        let mut spans = Vec::with_capacity(merged_runs.len());
        for ((txt, st), (inter_gap, sw)) in merged_runs.into_iter().zip(span_widths) {
            cursor_x += inter_gap;
            spans.push(PositionedSpan {
                text: txt,
                x: cursor_x,
                y_baseline,
                width: sw,
                style: st,
            });
            cursor_x += sw;
        }

        widest = widest.max(line_w);
        lines.push(PositionedLine {
            spans,
            x: start_x,
            y_top,
            y_baseline,
            width: line_w,
            height: line_h,
        });
    }

    let total_height = lines.len() as f32 * line_h;
    MeasuredText {
        lines,
        width: widest,
        height: total_height,
    }
}

fn trim_trailing_spaces(atoms: &mut Vec<StyledAtom>) {
    while atoms.last().is_some_and(|a| a.is_space) {
        atoms.pop();
    }
}

fn last_char(atoms: &[StyledAtom]) -> Option<char> {
    atoms.last().and_then(|a| a.text.chars().last())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_mixed_cjk_latin_with_kinsoku() {
        let reg = FontRegistry::load_system();
        let style = TextStyle {
            size_pt: 14.0,
            line_height: 1.4,
            ..TextStyle::default()
        };
        let text = "KernDeck 实现了 3.4x 吞吐提升，彻底终结 AI 生成 PPT 文字溢出与元素重叠问题。";
        let m = layout_text(&reg, text, style, 200.0, TextAlign::Left, Point::new(0.0, 0.0), false);
        assert!(m.lines.len() >= 2, "should wrap to multiple lines");
        for line in &m.lines {
            let full: String = line.spans.iter().map(|s| s.text.as_str()).collect();
            if let Some(first) = full.chars().next() {
                assert!(
                    !is_no_line_start(first),
                    "kinsoku violation: line started with '{first}' in '{full}'"
                );
            }
        }
    }

    #[test]
    fn parses_inline_bold_and_code_markup() {
        let base = TextStyle::default();
        let segs = parse_inline_markup("**Zero Overflow:** run `kerndeck eval` now", base);
        assert_eq!(segs.len(), 4);
        assert_eq!(segs[0].text, "Zero Overflow:");
        assert!(segs[0].style.weight.is_bold());
        assert_eq!(segs[2].text, "kerndeck eval");
        assert_eq!(segs[2].style.family, FontFamily::Mono);
    }

    #[test]
    fn breaks_super_long_unbroken_url_without_horizontal_overflow() {
        let reg = FontRegistry::load_system();
        let style = TextStyle {
            size_pt: 12.0,
            ..TextStyle::default()
        };
        let url = "https://enterprise-ai-infrastructure.example.com/v2/clusters/super-long-unbroken-endpoint-identifier";
        let m = layout_text(&reg, url, style, 180.0, TextAlign::Left, Point::new(0.0, 0.0), false);
        assert!(m.lines.len() >= 3);
        assert!(m.width <= 185.0, "width exceeded box: {}", m.width);
    }

    #[test]
    fn preserves_short_unit_slashes_like_tok_per_sec() {
        let reg = FontRegistry::load_system();
        let style = TextStyle {
            size_pt: 11.0,
            ..TextStyle::default()
        };
        let copy = "Memory-optimized pods sustain 145 tok/s per user at 128K context.";
        let m = layout_text(&reg, copy, style, 172.0, TextAlign::Left, Point::new(0.0, 0.0), false);
        for line in &m.lines {
            let s: String = line.spans.iter().map(|sp| sp.text.as_str()).collect();
            assert!(!s.ends_with("tok/"), "split unit slash awkwardly: '{s}'");
        }
    }

    #[test]
    fn parses_inline_italic_and_bold_italic_without_breaking_math() {
        let base = TextStyle::default();
        let segs = parse_inline_markup("Achieve *zero* overflow with ***full*** parity (2 * 3 * 4)", base);
        assert!(segs.iter().any(|s| s.text == "zero" && s.style.italic && !s.style.weight.is_bold()));
        assert!(segs.iter().any(|s| s.text == "full" && s.style.italic && s.style.weight.is_bold()));
        let joined: String = segs.iter().map(|s| s.text.as_str()).collect();
        assert!(joined.contains("2 * 3 * 4"));
    }

    #[test]
    fn balances_multiline_headlines_to_eliminate_orphans() {
        let reg = FontRegistry::load_system();
        let style = TextStyle {
            size_pt: 28.0,
            weight: FontWeight::Bold,
            ..TextStyle::default()
        };
        let title = "Photonic KV-Cache & Disaggregated Inference Architecture for AI";
        let greedy = layout_text(&reg, title, style, 560.0, TextAlign::Center, Point::new(0.0, 0.0), false);
        let balanced = layout_balanced_text(&reg, title, style, 560.0, TextAlign::Center, Point::new(0.0, 0.0), false);
        assert_eq!(greedy.lines.len(), balanced.lines.len());
        if balanced.lines.len() == 2 {
            let g_diff = (greedy.lines[0].width - greedy.lines[1].width).abs();
            let b_diff = (balanced.lines[0].width - balanced.lines[1].width).abs();
            assert!(b_diff <= g_diff, "balanced lines should be at least as even as greedy: {b_diff} vs {g_diff}");
        }
    }
}
