//! Recursive-descent lexer & parser for KernDeck `.kd` DSL with friendly line/column diagnostics.

use crate::ast::*;
use kerndeck_core::{DocKind, PageSize, SlideTransition, TextAlign};
use std::collections::HashMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub col: usize,
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DSL syntax error at {}:{}: {}", self.line, self.col, self.message)
    }
}

impl std::error::Error for ParseError {}

#[derive(Debug, Clone, PartialEq)]
enum TokKind {
    Ident(String),
    Str(String),
    Num(f64),
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Colon,
    Comma,
    Eq,
    Dash,
    DotDot,
    Eof,
}

#[derive(Debug, Clone)]
struct Token {
    kind: TokKind,
    line: usize,
    col: usize,
}

fn tokenize(src: &str) -> Result<Vec<Token>, ParseError> {
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0usize;
    let mut line = 1usize;
    let mut col = 1usize;
    let mut out = Vec::new();

    while i < chars.len() {
        let ch = chars[i];
        // Whitespace
        if ch.is_whitespace() {
            if ch == '\n' {
                line += 1;
                col = 1;
            } else {
                col += 1;
            }
            i += 1;
            continue;
        }
        // Line comments: `// ...` or `# ...` (note: `#hex` inside quotes is a string, bare `#` starts comment)
        if (ch == '/' && i + 1 < chars.len() && chars[i + 1] == '/') || ch == '#' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }

        let start_line = line;
        let start_col = col;

        // Triple-quoted raw string `"""..."""`
        if ch == '"' && i + 2 < chars.len() && chars[i + 1] == '"' && chars[i + 2] == '"' {
            i += 3;
            col += 3;
            // Strip a single immediate newline after opening `"""` for clean code blocks.
            if i < chars.len() && chars[i] == '\r' {
                i += 1;
            }
            if i < chars.len() && chars[i] == '\n' {
                i += 1;
                line += 1;
                col = 1;
            }
            let mut s = String::new();
            let mut closed = false;
            while i < chars.len() {
                if chars[i] == '"'
                    && i + 2 < chars.len()
                    && chars[i + 1] == '"'
                    && chars[i + 2] == '"'
                {
                    i += 3;
                    col += 3;
                    closed = true;
                    break;
                }
                let c = chars[i];
                s.push(c);
                if c == '\n' {
                    line += 1;
                    col = 1;
                } else {
                    col += 1;
                }
                i += 1;
            }
            if !closed {
                return Err(ParseError {
                    line: start_line,
                    col: start_col,
                    message: "unterminated triple-quoted string".to_string(),
                });
            }
            // Trim single trailing newline before closing `"""`.
            if s.ends_with('\n') {
                s.pop();
            }
            out.push(Token {
                kind: TokKind::Str(s),
                line: start_line,
                col: start_col,
            });
            continue;
        }

        // Standard quoted string `"..."`
        if ch == '"' {
            i += 1;
            col += 1;
            let mut s = String::new();
            let mut closed = false;
            while i < chars.len() {
                let c = chars[i];
                if c == '"' {
                    i += 1;
                    col += 1;
                    closed = true;
                    break;
                }
                if c == '\\' {
                    i += 1;
                    col += 1;
                    if i >= chars.len() {
                        break;
                    }
                    let esc = chars[i];
                    match esc {
                        'n' => s.push('\n'),
                        't' => s.push('\t'),
                        'r' => s.push('\r'),
                        '"' => s.push('"'),
                        '\\' => s.push('\\'),
                        other => s.push(other),
                    }
                    i += 1;
                    col += 1;
                    continue;
                }
                if c == '\n' {
                    line += 1;
                    col = 1;
                } else {
                    col += 1;
                }
                s.push(c);
                i += 1;
            }
            if !closed {
                return Err(ParseError {
                    line: start_line,
                    col: start_col,
                    message: "unterminated string literal".to_string(),
                });
            }
            out.push(Token {
                kind: TokKind::Str(s),
                line: start_line,
                col: start_col,
            });
            continue;
        }

        // Single-char punctuation
        match ch {
            '{' => {
                out.push(Token { kind: TokKind::LBrace, line, col });
                i += 1; col += 1; continue;
            }
            '}' => {
                out.push(Token { kind: TokKind::RBrace, line, col });
                i += 1; col += 1; continue;
            }
            '[' => {
                out.push(Token { kind: TokKind::LBracket, line, col });
                i += 1; col += 1; continue;
            }
            ']' => {
                out.push(Token { kind: TokKind::RBracket, line, col });
                i += 1; col += 1; continue;
            }
            ':' => {
                out.push(Token { kind: TokKind::Colon, line, col });
                i += 1; col += 1; continue;
            }
            ',' | ';' => {
                out.push(Token { kind: TokKind::Comma, line, col });
                i += 1; col += 1; continue;
            }
            '=' => {
                out.push(Token { kind: TokKind::Eq, line, col });
                i += 1; col += 1; continue;
            }
            '.' if i + 1 < chars.len() && chars[i + 1] == '.' => {
                out.push(Token { kind: TokKind::DotDot, line, col });
                i += 2; col += 2; continue;
            }
            '-' => {
                // Negative number if immediately followed by digit, else Dash (for bullet items `- "..."`).
                if i + 1 < chars.len() && chars[i + 1].is_ascii_digit() {
                    let start = i;
                    i += 1; col += 1;
                    while i < chars.len()
                        && (chars[i].is_ascii_digit()
                            || (chars[i] == '.' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit()))
                    {
                        i += 1; col += 1;
                    }
                    let slice: String = chars[start..i].iter().collect();
                    let n: f64 = slice.parse().map_err(|_| ParseError {
                        line: start_line,
                        col: start_col,
                        message: format!("invalid number '{slice}'"),
                    })?;
                    out.push(Token { kind: TokKind::Num(n), line: start_line, col: start_col });
                    continue;
                }
                out.push(Token { kind: TokKind::Dash, line, col });
                i += 1; col += 1; continue;
            }
            _ => {}
        }

        // Numbers (note: `16:9` or `4:3` as bare identifier when `:` follows immediately!)
        if ch.is_ascii_digit() {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_digit()
                    || (chars[i] == '.' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit()))
            {
                i += 1; col += 1;
            }
            if i < chars.len() && chars[i] == ':' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit() {
                i += 1; col += 1;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1; col += 1;
                }
                let ratio: String = chars[start..i].iter().collect();
                out.push(Token { kind: TokKind::Ident(ratio), line: start_line, col: start_col });
                continue;
            }
            let slice: String = chars[start..i].iter().collect();
            let n: f64 = slice.parse().map_err(|_| ParseError {
                line: start_line,
                col: start_col,
                message: format!("invalid number '{slice}'"),
            })?;
            out.push(Token { kind: TokKind::Num(n), line: start_line, col: start_col });
            continue;
        }

        // Identifiers (allow letters, digits, `_`, `-`, `.`)
        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric() || matches!(chars[i], '_' | '-'))
            {
                i += 1; col += 1;
            }
            let ident: String = chars[start..i].iter().collect();
            out.push(Token { kind: TokKind::Ident(ident), line: start_line, col: start_col });
            continue;
        }

        return Err(ParseError {
            line,
            col,
            message: format!("unexpected character '{ch}'"),
        });
    }

    out.push(Token { kind: TokKind::Eof, line, col });
    Ok(out)
}

#[derive(Debug, Clone)]
enum AttrVal {
    Str(String),
    Num(f64),
    Bool(bool),
    NumArray(Vec<f64>),
    StrArray(Vec<String>),
}

impl AttrVal {
    fn as_str(&self) -> Option<String> {
        match self {
            AttrVal::Str(s) => Some(s.clone()),
            AttrVal::Num(n) => Some(format!("{n}")),
            AttrVal::Bool(b) => Some(b.to_string()),
            _ => None,
        }
    }

    fn as_f32(&self) -> Option<f32> {
        match self {
            AttrVal::Num(n) => Some(*n as f32),
            AttrVal::Str(s) => s.parse::<f32>().ok(),
            _ => None,
        }
    }

    fn as_usize(&self) -> Option<usize> {
        match self {
            AttrVal::Num(n) if *n >= 0.0 => Some(*n as usize),
            AttrVal::Str(s) => s.parse::<usize>().ok(),
            _ => None,
        }
    }

    fn as_bool(&self) -> Option<bool> {
        match self {
            AttrVal::Bool(b) => Some(*b),
            AttrVal::Str(s) => match s.as_str() {
                "true" | "yes" | "1" => Some(true),
                "false" | "no" | "0" => Some(false),
                _ => None,
            },
            _ => None,
        }
    }

    fn as_num_vec(&self) -> Vec<f64> {
        match self {
            AttrVal::NumArray(v) => v.clone(),
            _ => Vec::new(),
        }
    }

    fn as_line_spec(&self) -> Vec<usize> {
        match self {
            AttrVal::NumArray(v) => {
                let mut out: Vec<usize> = v
                    .iter()
                    .filter(|&&n| n >= 1.0 && n.is_finite())
                    .map(|&n| n.round() as usize)
                    .collect();
                out.sort_unstable();
                out.dedup();
                out
            }
            AttrVal::Num(n) if *n >= 1.0 && n.is_finite() => vec![n.round() as usize],
            AttrVal::Str(s) => parse_line_spec(s),
            AttrVal::StrArray(v) => parse_line_spec(&v.join(",")),
            _ => Vec::new(),
        }
    }
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> &Token {
        &self.tokens[self.pos.min(self.tokens.len() - 1)]
    }

    fn peek_at(&self, offset: usize) -> &Token {
        &self.tokens[(self.pos + offset).min(self.tokens.len() - 1)]
    }

    fn next(&mut self) -> Token {
        let tok = self.peek().clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    fn err(&self, msg: impl Into<String>) -> ParseError {
        let t = self.peek();
        ParseError {
            line: t.line,
            col: t.col,
            message: msg.into(),
        }
    }

    fn expect_lbrace(&mut self) -> Result<(), ParseError> {
        if matches!(self.peek().kind, TokKind::LBrace) {
            self.next();
            Ok(())
        } else {
            Err(self.err("expected '{'"))
        }
    }

    fn expect_rbrace(&mut self) -> Result<(), ParseError> {
        if matches!(self.peek().kind, TokKind::RBrace) {
            self.next();
            Ok(())
        } else {
            Err(self.err("expected '}'"))
        }
    }

    fn parse_attr_val(&mut self) -> Result<AttrVal, ParseError> {
        match &self.peek().kind {
            TokKind::Str(s) => {
                let s = s.clone();
                self.next();
                Ok(AttrVal::Str(s))
            }
            TokKind::Num(n) => {
                let n = *n;
                self.next();
                Ok(AttrVal::Num(n))
            }
            TokKind::Ident(id) => {
                let id = id.clone();
                self.next();
                match id.as_str() {
                    "true" => Ok(AttrVal::Bool(true)),
                    "false" => Ok(AttrVal::Bool(false)),
                    _ => Ok(AttrVal::Str(id)),
                }
            }
            TokKind::LBracket => self.parse_array_val(),
            _ => Err(self.err("expected attribute value")),
        }
    }

    fn parse_array_val(&mut self) -> Result<AttrVal, ParseError> {
        self.next(); // '['
        let mut nums = Vec::new();
        let mut strs = Vec::new();
        let mut has_str = false;

        while !matches!(self.peek().kind, TokKind::RBracket | TokKind::Eof) {
            match &self.peek().kind {
                TokKind::Num(n) => {
                    let first = *n;
                    self.next();
                    // Support inclusive integer ranges inside arrays, e.g. `highlight=[3, 5..7]`
                    if matches!(self.peek().kind, TokKind::DotDot | TokKind::Dash)
                        && let TokKind::Num(end_n) = self.peek_at(1).kind
                    {
                        self.next(); // '..' or '-'
                        self.next(); // end
                        let s = first.round().max(1.0) as usize;
                        let e = (end_n.round().max(1.0) as usize).min(s.saturating_add(500));
                        for k in s..=e {
                            nums.push(k as f64);
                            strs.push(format!("{k}"));
                        }
                    } else {
                        nums.push(first);
                        strs.push(format!("{first}"));
                    }
                }
                TokKind::Str(s) => {
                    has_str = true;
                    strs.push(s.clone());
                    self.next();
                }
                TokKind::Ident(s) => {
                    has_str = true;
                    strs.push(s.clone());
                    self.next();
                }
                _ => return Err(self.err("unexpected token inside '[...]'")),
            }
            if matches!(self.peek().kind, TokKind::Comma) {
                self.next();
            }
        }
        if !matches!(self.peek().kind, TokKind::RBracket) {
            return Err(self.err("expected ']'"));
        }
        self.next();
        if has_str {
            Ok(AttrVal::StrArray(strs))
        } else {
            Ok(AttrVal::NumArray(nums))
        }
    }

    /// Parse `key=val` attribute pairs until `{`, `}`, EOF, or a non-attribute token.
    fn parse_inline_attrs(&mut self) -> Result<HashMap<String, AttrVal>, ParseError> {
        let mut attrs = HashMap::new();
        loop {
            if let TokKind::Ident(k) = &self.peek().kind
                && matches!(self.peek_at(1).kind, TokKind::Eq)
            {
                let key = k.clone();
                self.next(); // key
                self.next(); // '='
                let val = self.parse_attr_val()?;
                attrs.insert(key, val);
                if matches!(self.peek().kind, TokKind::Comma) {
                    self.next();
                }
                continue;
            }
            break;
        }
        Ok(attrs)
    }

    fn parse_document(&mut self) -> Result<Document, ParseError> {
        let mut doc = Document::default();
        while !matches!(self.peek().kind, TokKind::Eof) {
            let kw = match &self.peek().kind {
                TokKind::Ident(s) => s.clone(),
                _ => return Err(self.err("expected top-level block (`doc`, `slide`, `page`, or `flow`)")),
            };
            self.next();
            match kw.as_str() {
                "doc" | "meta" | "document" => self.parse_doc_header(&mut doc)?,
                "slide" | "page" => {
                    let slide = self.parse_slide()?;
                    doc.slides.push(slide);
                }
                "report_flow" | "document_flow" | "pages" => {
                    self.expect_lbrace()?;
                    while !matches!(self.peek().kind, TokKind::RBrace | TokKind::Eof) {
                        doc.flow_blocks.push(self.parse_node()?);
                    }
                    self.expect_rbrace()?;
                }
                other => {
                    return Err(self.err(format!(
                        "unknown top-level block '{other}' (expected `doc`, `slide`, `page`, or `pages`)"
                    )));
                }
            }
        }
        Ok(doc)
    }

    fn parse_doc_header(&mut self, doc: &mut Document) -> Result<(), ParseError> {
        self.expect_lbrace()?;
        while !matches!(self.peek().kind, TokKind::RBrace | TokKind::Eof) {
            let key = match &self.peek().kind {
                TokKind::Ident(k) => k.clone(),
                _ => return Err(self.err("expected property name inside `doc { ... }`")),
            };
            self.next();
            if matches!(self.peek().kind, TokKind::Colon | TokKind::Eq) {
                self.next();
            }
            let val = self.parse_attr_val()?;
            match key.as_str() {
                "kind" => {
                    if let Some(s) = val.as_str() {
                        doc.kind = match s.to_ascii_lowercase().as_str() {
                            "report" | "pdf" | "doc" => {
                                if doc.page_size == PageSize::Slide16x9 {
                                    doc.page_size = PageSize::A4;
                                }
                                DocKind::Report
                            }
                            _ => DocKind::Deck,
                        };
                    }
                }
                "theme" => {
                    if let Some(s) = val.as_str() {
                        doc.theme = s;
                    }
                }
                "size" | "page_size" => {
                    if let Some(s) = val.as_str()
                        && let Some(ps) = PageSize::parse(&s)
                    {
                        doc.page_size = ps;
                    }
                }
                "title" => {
                    if let Some(s) = val.as_str() {
                        doc.title = s;
                    }
                }
                "subtitle" => {
                    if let Some(s) = val.as_str() {
                        doc.subtitle = s;
                    }
                }
                "author" => {
                    if let Some(s) = val.as_str() {
                        doc.author = s;
                    }
                }
                "subject" => {
                    if let Some(s) = val.as_str() {
                        doc.subject = s;
                    }
                }
                "keywords" => {
                    if let Some(s) = val.as_str() {
                        doc.keywords = s;
                    }
                }
                "footer" => {
                    if let Some(s) = val.as_str() {
                        doc.footer = s;
                    }
                }
                "logo" => {
                    doc.logo = val.as_str();
                }
                "accent" => {
                    doc.accent_override = val.as_str();
                }
                "font_scale" => {
                    if let Some(v) = val.as_f32() {
                        doc.font_scale = v.clamp(0.65, 1.5);
                    }
                }
                "margin" => {
                    doc.margin_override = val.as_f32();
                }
                "transition" => {
                    if let Some(s) = val.as_str()
                        && let Some(tr) = SlideTransition::parse(&s)
                    {
                        doc.transition = tr;
                    }
                }
                _ => {}
            }
            if matches!(self.peek().kind, TokKind::Comma) {
                self.next();
            }
        }
        self.expect_rbrace()
    }

    fn parse_slide(&mut self) -> Result<SlideNode, ParseError> {
        let mut slide = SlideNode::default();

        // Optional variant identifier (e.g. `slide cover`, `slide section`, `slide hero`, `slide closing`)
        if let TokKind::Ident(id) = &self.peek().kind
            && !matches!(self.peek_at(1).kind, TokKind::Eq)
            && let Some(v) = SlideVariant::parse(id)
        {
            slide.variant = v;
            self.next();
        }

        // Optional positional title string (e.g. `slide "Market Size"`)
        if let TokKind::Str(s) = &self.peek().kind {
            slide.title = s.clone();
            self.next();
        }

        // Optional inline attributes before `{` (e.g. `bg="#0B1120" gap=12`)
        let header_attrs = self.parse_inline_attrs()?;
        if let Some(bg) = header_attrs.get("bg").and_then(AttrVal::as_str) {
            slide.bg_override = Some(bg);
        }
        if let Some(bgi) = header_attrs.get("bg_image").and_then(AttrVal::as_str) {
            slide.bg_image = Some(bgi);
        }
        if let Some(g) = header_attrs.get("gap").and_then(AttrVal::as_f32) {
            slide.gap = g;
        }
        if let Some(sc) = header_attrs.get("font_scale").and_then(AttrVal::as_f32) {
            slide.font_scale = sc.clamp(0.65, 1.5);
        }
        if let Some(tr_s) = header_attrs.get("transition").and_then(AttrVal::as_str)
            && let Some(tr) = SlideTransition::parse(&tr_s)
        {
            slide.transition = Some(tr);
        }

        self.expect_lbrace()?;
        while !matches!(self.peek().kind, TokKind::RBrace | TokKind::Eof) {
            // Check for slide-level `key: value` header fields (`title:`, `subtitle:`, `kicker:`, `eyebrow:`, `meta:`, `notes:`, `bg:`, `gap:`, `font_scale:`).
            if let TokKind::Ident(k) = &self.peek().kind
                && matches!(self.peek_at(1).kind, TokKind::Colon)
            {
                let key = k.clone();
                self.next(); // key
                self.next(); // ':'
                let val = self.parse_attr_val()?;
                match key.as_str() {
                    "title" => slide.title = val.as_str().unwrap_or_default(),
                    "subtitle" => slide.subtitle = val.as_str().unwrap_or_default(),
                    "kicker" | "eyebrow" => slide.kicker = val.as_str().unwrap_or_default(),
                    "meta" => slide.meta = val.as_str().unwrap_or_default(),
                    "notes" => slide.notes = val.as_str(),
                    "bg" => slide.bg_override = val.as_str(),
                    "bg_image" => slide.bg_image = val.as_str(),
                    "gap" => {
                        if let Some(v) = val.as_f32() {
                            slide.gap = v;
                        }
                    }
                    "font_scale" => {
                        if let Some(v) = val.as_f32() {
                            slide.font_scale = v.clamp(0.65, 1.5);
                        }
                    }
                    "transition" => {
                        if let Some(s) = val.as_str()
                            && let Some(tr) = SlideTransition::parse(&s)
                        {
                            slide.transition = Some(tr);
                        }
                    }
                    _ => {}
                }
                if matches!(self.peek().kind, TokKind::Comma) {
                    self.next();
                }
                continue;
            }
            slide.body.push(self.parse_node()?);
        }
        self.expect_rbrace()?;
        Ok(slide)
    }

    fn parse_node(&mut self) -> Result<Node, ParseError> {
        let kw = match &self.peek().kind {
            TokKind::Ident(s) => s.clone(),
            _ => return Err(self.err("expected layout or widget element")),
        };
        self.next();

        match kw.as_str() {
            "row" => {
                let attrs = self.parse_inline_attrs()?;
                let gap = attrs.get("gap").and_then(AttrVal::as_f32).unwrap_or(14.0);
                let align = attrs
                    .get("align")
                    .and_then(AttrVal::as_str)
                    .map_or(FlexAlign::Stretch, |s| FlexAlign::parse(&s));
                let grow = attrs.get("grow").and_then(AttrVal::as_f32).unwrap_or(1.0);
                let children = self.parse_node_children()?;
                Ok(Node::Row { gap, align, grow, children })
            }
            "col" | "column" | "stack" => {
                let attrs = self.parse_inline_attrs()?;
                let gap = attrs.get("gap").and_then(AttrVal::as_f32).unwrap_or(10.0);
                let align = attrs
                    .get("align")
                    .and_then(AttrVal::as_str)
                    .map_or(FlexAlign::Stretch, |s| FlexAlign::parse(&s));
                let grow = attrs.get("grow").and_then(AttrVal::as_f32).unwrap_or(1.0);
                let children = self.parse_node_children()?;
                Ok(Node::Col { gap, align, grow, children })
            }
            "grid" => {
                let attrs = self.parse_inline_attrs()?;
                let cols = attrs.get("cols").and_then(AttrVal::as_usize).unwrap_or(2).max(1);
                let gap = attrs.get("gap").and_then(AttrVal::as_f32).unwrap_or(14.0);
                let grow = attrs.get("grow").and_then(AttrVal::as_f32).unwrap_or(1.0);
                let weights = match attrs.get("weights") {
                    Some(AttrVal::NumArray(v)) => v.iter().map(|&x| x as f32).collect(),
                    Some(AttrVal::Str(s)) => s
                        .split(',')
                        .filter_map(|p| p.trim().parse::<f32>().ok())
                        .collect(),
                    _ => Vec::new(),
                };
                let children = self.parse_node_children()?;
                Ok(Node::Grid { cols, weights, gap, grow, children })
            }
            "card" => {
                let mut positional_title = String::new();
                if let TokKind::Str(s) = &self.peek().kind {
                    positional_title = s.clone();
                    self.next();
                }
                let attrs = self.parse_inline_attrs()?;
                let title = attrs
                    .get("title")
                    .and_then(AttrVal::as_str)
                    .unwrap_or(positional_title);
                let subtitle = attrs.get("subtitle").and_then(AttrVal::as_str).unwrap_or_default();
                let tag = attrs.get("tag").and_then(AttrVal::as_str).unwrap_or_default();
                let icon = attrs.get("icon").and_then(AttrVal::as_str);
                let tone = attrs
                    .get("tone")
                    .and_then(AttrVal::as_str)
                    .map_or(Tone::Default, |s| Tone::parse(&s));
                let padding = attrs.get("padding").and_then(AttrVal::as_f32);
                let gap = attrs.get("gap").and_then(AttrVal::as_f32).unwrap_or(8.0);
                let grow = attrs.get("grow").and_then(AttrVal::as_f32).unwrap_or(1.0);
                let children = self.parse_node_children()?;
                Ok(Node::Card(CardNode {
                    title,
                    subtitle,
                    tag,
                    icon,
                    tone,
                    padding,
                    gap,
                    grow,
                    children,
                }))
            }
            "h1" | "h2" | "h3" | "text" | "p" => {
                let heading_level = match kw.as_str() {
                    "h1" => 1,
                    "h2" => 2,
                    "h3" => 3,
                    _ => 0,
                };
                let mut text = String::new();
                if let TokKind::Str(s) = &self.peek().kind {
                    text = s.clone();
                    self.next();
                }
                let attrs = self.parse_inline_attrs()?;
                if text.is_empty()
                    && let TokKind::Str(s) = &self.peek().kind
                {
                    text = s.clone();
                    self.next();
                }
                let align = match attrs.get("align").and_then(AttrVal::as_str).as_deref() {
                    Some("center") => TextAlign::Center,
                    Some("right") => TextAlign::Right,
                    _ => TextAlign::Left,
                };
                Ok(Node::Text(TextNode {
                    text,
                    heading_level,
                    size: attrs.get("size").and_then(AttrVal::as_f32),
                    color: attrs.get("color").and_then(AttrVal::as_str),
                    bold: attrs.get("bold").and_then(AttrVal::as_bool).unwrap_or(false)
                        || attrs
                            .get("weight")
                            .and_then(AttrVal::as_str)
                            .is_some_and(|w| w.eq_ignore_ascii_case("bold")),
                    italic: attrs.get("italic").and_then(AttrVal::as_bool).unwrap_or(false),
                    muted: attrs.get("muted").and_then(AttrVal::as_bool).unwrap_or(false),
                    align,
                    link: attrs
                        .get("link")
                        .or_else(|| attrs.get("href"))
                        .or_else(|| attrs.get("url"))
                        .and_then(AttrVal::as_str),
                    grow: attrs.get("grow").and_then(AttrVal::as_f32).unwrap_or(0.0),
                }))
            }
            "bullets" | "list" => {
                let attrs = self.parse_inline_attrs()?;
                let ordered = attrs.get("ordered").and_then(AttrVal::as_bool).unwrap_or(false);
                let size = attrs.get("size").and_then(AttrVal::as_f32);
                let gap = attrs.get("gap").and_then(AttrVal::as_f32);
                let color = attrs.get("color").and_then(AttrVal::as_str);
                let grow = attrs.get("grow").and_then(AttrVal::as_f32).unwrap_or(0.0);
                self.expect_lbrace()?;
                let mut items = Vec::new();
                while !matches!(self.peek().kind, TokKind::RBrace | TokKind::Eof) {
                    if matches!(self.peek().kind, TokKind::Dash) {
                        self.next();
                    }
                    match &self.peek().kind {
                        TokKind::Str(s) => {
                            items.push(s.clone());
                            self.next();
                        }
                        _ => return Err(self.err("expected quoted bullet item string")),
                    }
                    if matches!(self.peek().kind, TokKind::Comma) {
                        self.next();
                    }
                }
                self.expect_rbrace()?;
                Ok(Node::Bullets(BulletsNode {
                    items,
                    ordered,
                    size,
                    gap,
                    color,
                    grow,
                }))
            }
            "kpi" | "metric" => {
                let mut value = String::new();
                if let TokKind::Str(s) = &self.peek().kind {
                    value = s.clone();
                    self.next();
                }
                let attrs = self.parse_inline_attrs()?;
                if value.is_empty() {
                    value = attrs.get("value").and_then(AttrVal::as_str).unwrap_or_default();
                }
                Ok(Node::Kpi(KpiNode {
                    value,
                    label: attrs.get("label").and_then(AttrVal::as_str).unwrap_or_default(),
                    delta: attrs.get("delta").and_then(AttrVal::as_str).unwrap_or_default(),
                    sub: attrs.get("sub").and_then(AttrVal::as_str).unwrap_or_default(),
                    tone: attrs
                        .get("tone")
                        .and_then(AttrVal::as_str)
                        .map_or(Tone::Accent, |s| Tone::parse(&s)),
                    spark: attrs.get("spark").map_or_else(Vec::new, AttrVal::as_num_vec),
                    grow: attrs.get("grow").and_then(AttrVal::as_f32).unwrap_or(1.0),
                }))
            }
            "chart" => self.parse_chart(),
            "table" | "matrix" => self.parse_table(kw == "matrix"),
            "timeline" | "roadmap" => self.parse_timeline(),
            "flow" | "arch" => {
                let attrs = self.parse_inline_attrs()?;
                self.parse_flow_body(attrs)
            }
            "diagram" | "mermaid" => {
                let attrs = self.parse_inline_attrs()?;
                if let TokKind::Str(source) = &self.peek().kind {
                    let source = source.clone();
                    self.next();
                    Ok(Node::Diagram(DiagramNode {
                        title: attrs.get("title").and_then(AttrVal::as_str).unwrap_or_default(),
                        source,
                        height: attrs.get("height").and_then(AttrVal::as_f32),
                        grow: attrs.get("grow").and_then(AttrVal::as_f32).unwrap_or(1.0),
                    }))
                } else {
                    self.parse_flow_body(attrs)
                }
            }
            "code" => {
                let attrs = self.parse_inline_attrs()?;
                let code = match &self.peek().kind {
                    TokKind::Str(s) => {
                        let s = s.clone();
                        self.next();
                        s
                    }
                    _ => return Err(self.err("expected code string literal (`\"\"\"...\"\"\"`)")),
                };
                Ok(Node::Code(CodeNode {
                    lang: attrs
                        .get("lang")
                        .and_then(AttrVal::as_str)
                        .unwrap_or_else(|| "text".to_string()),
                    title: attrs.get("title").and_then(AttrVal::as_str).unwrap_or_default(),
                    code,
                    size: attrs.get("size").and_then(AttrVal::as_f32),
                    line_numbers: attrs
                        .get("line_numbers")
                        .and_then(AttrVal::as_bool)
                        .unwrap_or(true),
                    highlight: attrs
                        .get("highlight")
                        .map_or_else(Vec::new, AttrVal::as_line_spec),
                    start_line: attrs
                        .get("start_line")
                        .and_then(AttrVal::as_usize)
                        .unwrap_or(1)
                        .max(1),
                    tone: attrs
                        .get("tone")
                        .and_then(AttrVal::as_str)
                        .map_or(Tone::Default, |s| Tone::parse(&s)),
                    grow: attrs.get("grow").and_then(AttrVal::as_f32).unwrap_or(1.0),
                }))
            }
            "callout" | "note" => {
                let attrs = self.parse_inline_attrs()?;
                let text = if let TokKind::Str(s) = &self.peek().kind {
                    let s = s.clone();
                    self.next();
                    s
                } else {
                    attrs.get("text").and_then(AttrVal::as_str).unwrap_or_default()
                };
                Ok(Node::Callout(CalloutNode {
                    title: attrs.get("title").and_then(AttrVal::as_str).unwrap_or_default(),
                    text,
                    tone: attrs
                        .get("tone")
                        .and_then(AttrVal::as_str)
                        .map_or(Tone::Accent, |s| Tone::parse(&s)),
                    grow: attrs.get("grow").and_then(AttrVal::as_f32).unwrap_or(0.0),
                }))
            }
            "quote" | "pullquote" => {
                let mut text = String::new();
                if let TokKind::Str(s) = &self.peek().kind {
                    text = s.clone();
                    self.next();
                }
                let attrs = self.parse_inline_attrs()?;
                if text.is_empty() {
                    if let TokKind::Str(s) = &self.peek().kind {
                        text = s.clone();
                        self.next();
                    } else {
                        text = attrs.get("text").and_then(AttrVal::as_str).unwrap_or_default();
                    }
                }
                Ok(Node::Quote(QuoteNode {
                    text,
                    author: attrs.get("author").and_then(AttrVal::as_str).unwrap_or_default(),
                    role: attrs.get("role").and_then(AttrVal::as_str).unwrap_or_default(),
                    tone: attrs
                        .get("tone")
                        .and_then(AttrVal::as_str)
                        .map_or(Tone::Accent, |s| Tone::parse(&s)),
                    grow: attrs.get("grow").and_then(AttrVal::as_f32).unwrap_or(0.0),
                }))
            }
            "progress" | "bars" => self.parse_progress(),
            "gantt" | "schedule" => self.parse_gantt(),
            "svg" => {
                let mut source = String::new();
                if let TokKind::Str(s) = &self.peek().kind {
                    source = s.clone();
                    self.next();
                }
                let attrs = self.parse_inline_attrs()?;
                if source.is_empty() {
                    source = attrs
                        .get("src")
                        .or_else(|| attrs.get("path"))
                        .and_then(AttrVal::as_str)
                        .unwrap_or_default();
                }
                Ok(Node::Svg(SvgNode {
                    source,
                    caption: attrs.get("caption").and_then(AttrVal::as_str).unwrap_or_default(),
                    height: attrs.get("height").and_then(AttrVal::as_f32),
                    grow: attrs.get("grow").and_then(AttrVal::as_f32).unwrap_or(1.0),
                }))
            }
            "toc" => {
                let attrs = self.parse_inline_attrs()?;
                Ok(Node::Toc(TocNode {
                    title: attrs
                        .get("title")
                        .and_then(AttrVal::as_str)
                        .unwrap_or_else(|| "Contents".to_string()),
                    grow: attrs.get("grow").and_then(AttrVal::as_f32).unwrap_or(0.0),
                }))
            }
            "footnote" | "source" => {
                let mut text = String::new();
                if let TokKind::Str(s) = &self.peek().kind {
                    text = s.clone();
                    self.next();
                }
                let attrs = self.parse_inline_attrs()?;
                if text.is_empty() {
                    text = attrs.get("text").and_then(AttrVal::as_str).unwrap_or_default();
                }
                Ok(Node::Footnote(FootnoteNode { text }))
            }
            "image" | "img" => {
                let mut path = String::new();
                if let TokKind::Str(s) = &self.peek().kind {
                    path = s.clone();
                    self.next();
                }
                let attrs = self.parse_inline_attrs()?;
                if path.is_empty() {
                    path = attrs
                        .get("src")
                        .or_else(|| attrs.get("path"))
                        .and_then(AttrVal::as_str)
                        .unwrap_or_default();
                }
                Ok(Node::Image(ImageNode {
                    path,
                    caption: attrs.get("caption").and_then(AttrVal::as_str).unwrap_or_default(),
                    fit: attrs
                        .get("fit")
                        .and_then(AttrVal::as_str)
                        .map_or(kerndeck_core::ImageFit::Contain, |s| {
                            kerndeck_core::ImageFit::parse(&s)
                        }),
                    radius: attrs.get("radius").and_then(AttrVal::as_f32),
                    height: attrs.get("height").and_then(AttrVal::as_f32),
                    grow: attrs.get("grow").and_then(AttrVal::as_f32).unwrap_or(1.0),
                }))
            }
            "badge" | "pill" => {
                let mut text = String::new();
                if let TokKind::Str(s) = &self.peek().kind {
                    text = s.clone();
                    self.next();
                }
                let attrs = self.parse_inline_attrs()?;
                if text.is_empty() {
                    text = attrs.get("text").and_then(AttrVal::as_str).unwrap_or_default();
                }
                Ok(Node::Badge(BadgeNode {
                    text,
                    tone: attrs
                        .get("tone")
                        .and_then(AttrVal::as_str)
                        .map_or(Tone::Accent, |s| Tone::parse(&s)),
                }))
            }
            "divider" | "hr" => Ok(Node::Divider),
            "spacer" => {
                let attrs = self.parse_inline_attrs()?;
                let size = attrs.get("size").and_then(AttrVal::as_f32).unwrap_or(12.0);
                Ok(Node::Spacer(size))
            }
            other => Err(self.err(format!("unknown element '{other}'"))),
        }
    }

    fn parse_node_children(&mut self) -> Result<Vec<Node>, ParseError> {
        self.expect_lbrace()?;
        let mut children = Vec::new();
        while !matches!(self.peek().kind, TokKind::RBrace | TokKind::Eof) {
            children.push(self.parse_node()?);
        }
        self.expect_rbrace()?;
        Ok(children)
    }

    fn parse_chart(&mut self) -> Result<Node, ParseError> {
        let kind = match &self.peek().kind {
            TokKind::Ident(k) => {
                let ck = ChartKind::parse(k).ok_or_else(|| {
                    self.err(format!(
                        "unknown chart type '{k}' (expected bar|hbar|stacked|line|area|pie|donut)"
                    ))
                })?;
                self.next();
                ck
            }
            _ => return Err(self.err("expected chart type after `chart`")),
        };
        let attrs = self.parse_inline_attrs()?;
        let mut chart = ChartNode {
            kind,
            title: attrs.get("title").and_then(AttrVal::as_str).unwrap_or_default(),
            subtitle: attrs.get("subtitle").and_then(AttrVal::as_str).unwrap_or_default(),
            unit: attrs.get("unit").and_then(AttrVal::as_str).unwrap_or_default(),
            legend: attrs.get("legend").and_then(AttrVal::as_bool).unwrap_or(true),
            height: attrs.get("height").and_then(AttrVal::as_f32),
            grow: attrs.get("grow").and_then(AttrVal::as_f32).unwrap_or(1.0),
            data_path: attrs.get("data").and_then(AttrVal::as_str),
            labels: Vec::new(),
            series: Vec::new(),
        };

        if !matches!(self.peek().kind, TokKind::LBrace) {
            if chart.data_path.is_some() {
                return Ok(Node::Chart(chart));
            }
            return Err(self.err("expected '{' or `data=\"file.csv\"` on `chart`"));
        }
        self.expect_lbrace()?;
        while !matches!(self.peek().kind, TokKind::RBrace | TokKind::Eof) {
            let kw = match &self.peek().kind {
                TokKind::Ident(s) => s.clone(),
                _ => return Err(self.err("expected `labels` or `series` inside `chart`")),
            };
            self.next();
            match kw.as_str() {
                "labels" => {
                    if matches!(self.peek().kind, TokKind::Colon | TokKind::Eq) {
                        self.next();
                    }
                    match self.parse_array_val()? {
                        AttrVal::StrArray(v) => chart.labels = v,
                        AttrVal::NumArray(v) => {
                            chart.labels = v.into_iter().map(|n| format!("{n}")).collect();
                        }
                        _ => {}
                    }
                }
                "series" => {
                    let name = match &self.peek().kind {
                        TokKind::Str(s) => {
                            let s = s.clone();
                            self.next();
                            s
                        }
                        _ => "Series".to_string(),
                    };
                    let sattrs = self.parse_inline_attrs()?;
                    let color = sattrs.get("color").and_then(AttrVal::as_str);
                    if matches!(self.peek().kind, TokKind::Colon | TokKind::Eq) {
                        self.next();
                    }
                    let values = self.parse_array_val()?.as_num_vec();
                    chart.series.push(ChartSeries { name, color, values });
                }
                other => return Err(self.err(format!("unexpected key '{other}' inside `chart`"))),
            }
            if matches!(self.peek().kind, TokKind::Comma) {
                self.next();
            }
        }
        self.expect_rbrace()?;
        Ok(Node::Chart(chart))
    }

    fn parse_table(&mut self, is_matrix: bool) -> Result<Node, ParseError> {
        let attrs = self.parse_inline_attrs()?;
        let mut table = TableNode {
            title: attrs.get("title").and_then(AttrVal::as_str).unwrap_or_default(),
            headers: Vec::new(),
            rows: Vec::new(),
            is_matrix,
            highlight_col: attrs.get("highlight_col").and_then(AttrVal::as_usize),
            compact: attrs.get("compact").and_then(AttrVal::as_bool).unwrap_or(false),
            grow: attrs.get("grow").and_then(AttrVal::as_f32).unwrap_or(1.0),
            data_path: attrs.get("data").and_then(AttrVal::as_str),
        };
        if !matches!(self.peek().kind, TokKind::LBrace) {
            if table.data_path.is_some() {
                return Ok(Node::Table(table));
            }
            return Err(self.err("expected '{' or `data=\"file.csv\"` on table"));
        }
        self.expect_lbrace()?;
        while !matches!(self.peek().kind, TokKind::RBrace | TokKind::Eof) {
            let kw = match &self.peek().kind {
                TokKind::Ident(s) => s.clone(),
                _ => return Err(self.err("expected `headers` or `row` inside table/matrix")),
            };
            self.next();
            if matches!(self.peek().kind, TokKind::Colon | TokKind::Eq) {
                self.next();
            }
            let cells = match self.parse_array_val()? {
                AttrVal::StrArray(v) => v,
                AttrVal::NumArray(v) => v.into_iter().map(|n| format!("{n}")).collect(),
                _ => Vec::new(),
            };
            match kw.as_str() {
                "headers" | "header" | "cols" => table.headers = cells,
                "row" | "r" => table.rows.push(cells),
                other => return Err(self.err(format!("unexpected key '{other}' inside table"))),
            }
            if matches!(self.peek().kind, TokKind::Comma) {
                self.next();
            }
        }
        self.expect_rbrace()?;
        Ok(Node::Table(table))
    }

    fn parse_gantt(&mut self) -> Result<Node, ParseError> {
        let attrs = self.parse_inline_attrs()?;
        let columns = match attrs.get("columns").or_else(|| attrs.get("cols")) {
            Some(AttrVal::StrArray(v)) => v.clone(),
            _ => vec!["Q1".into(), "Q2".into(), "Q3".into(), "Q4".into()],
        };
        self.expect_lbrace()?;
        let mut tasks = Vec::new();
        while !matches!(self.peek().kind, TokKind::RBrace | TokKind::Eof) {
            if let TokKind::Ident(kw) = &self.peek().kind
                && matches!(kw.as_str(), "task" | "bar" | "item")
            {
                self.next();
                let mut name = String::new();
                if let TokKind::Str(s) = &self.peek().kind {
                    name = s.clone();
                    self.next();
                }
                let tattrs = self.parse_inline_attrs()?;
                if name.is_empty() {
                    name = tattrs.get("name").and_then(AttrVal::as_str).unwrap_or_default();
                }
                let start = tattrs.get("start").and_then(AttrVal::as_f32).unwrap_or(0.0);
                let end = tattrs
                    .get("end")
                    .and_then(AttrVal::as_f32)
                    .unwrap_or(start + 1.0);
                let label = tattrs.get("label").and_then(AttrVal::as_str).unwrap_or_default();
                let tone = tattrs
                    .get("tone")
                    .and_then(AttrVal::as_str)
                    .map_or(Tone::Accent, |s| Tone::parse(&s));
                tasks.push(GanttTask {
                    name,
                    start,
                    end,
                    label,
                    tone,
                });
                if matches!(self.peek().kind, TokKind::Comma) {
                    self.next();
                }
            } else {
                return Err(self.err("expected `task` inside `gantt`"));
            }
        }
        self.expect_rbrace()?;
        Ok(Node::Gantt(GanttNode {
            title: attrs.get("title").and_then(AttrVal::as_str).unwrap_or_default(),
            columns,
            tasks,
            grow: attrs.get("grow").and_then(AttrVal::as_f32).unwrap_or(1.0),
        }))
    }

    fn parse_progress(&mut self) -> Result<Node, ParseError> {
        let attrs = self.parse_inline_attrs()?;
        self.expect_lbrace()?;
        let mut items = Vec::new();
        while !matches!(self.peek().kind, TokKind::RBrace | TokKind::Eof) {
            if let TokKind::Ident(kw) = &self.peek().kind
                && matches!(kw.as_str(), "item" | "bar" | "metric")
            {
                self.next();
                let mut label = String::new();
                if let TokKind::Str(s) = &self.peek().kind {
                    label = s.clone();
                    self.next();
                }
                let iattrs = self.parse_inline_attrs()?;
                if label.is_empty() {
                    label = iattrs.get("label").and_then(AttrVal::as_str).unwrap_or_default();
                }
                let value = iattrs
                    .get("value")
                    .or_else(|| iattrs.get("val"))
                    .and_then(AttrVal::as_f32)
                    .map(f64::from)
                    .unwrap_or(0.0);
                let max = iattrs
                    .get("max")
                    .and_then(AttrVal::as_f32)
                    .map(f64::from)
                    .unwrap_or(100.0)
                    .max(1e-6);
                let display = iattrs
                    .get("display")
                    .or_else(|| iattrs.get("text"))
                    .and_then(AttrVal::as_str)
                    .unwrap_or_default();
                let tone = iattrs
                    .get("tone")
                    .and_then(AttrVal::as_str)
                    .map_or(Tone::Accent, |s| Tone::parse(&s));
                items.push(ProgressItem {
                    label,
                    value,
                    max,
                    display,
                    tone,
                });
            } else {
                self.next();
            }
        }
        self.expect_rbrace()?;
        Ok(Node::Progress(ProgressNode {
            title: attrs.get("title").and_then(AttrVal::as_str).unwrap_or_default(),
            grow: attrs.get("grow").and_then(AttrVal::as_f32).unwrap_or(0.0),
            items,
        }))
    }

    fn parse_timeline(&mut self) -> Result<Node, ParseError> {
        let attrs = self.parse_inline_attrs()?;
        let vertical = attrs
            .get("direction")
            .and_then(AttrVal::as_str)
            .is_some_and(|d| d.eq_ignore_ascii_case("vertical"));
        let mut tl = TimelineNode {
            title: attrs.get("title").and_then(AttrVal::as_str).unwrap_or_default(),
            vertical,
            grow: attrs.get("grow").and_then(AttrVal::as_f32).unwrap_or(1.0),
            items: Vec::new(),
        };
        self.expect_lbrace()?;
        while !matches!(self.peek().kind, TokKind::RBrace | TokKind::Eof) {
            let kw = match &self.peek().kind {
                TokKind::Ident(s) => s.clone(),
                _ => return Err(self.err("expected `item` inside `timeline`")),
            };
            self.next();
            if !matches!(kw.as_str(), "item" | "milestone" | "step") {
                return Err(self.err(format!("unexpected '{kw}' inside `timeline`")));
            }
            let mut period = String::new();
            if let TokKind::Str(s) = &self.peek().kind {
                period = s.clone();
                self.next();
            }
            let iattrs = self.parse_inline_attrs()?;
            if period.is_empty() {
                period = iattrs.get("period").and_then(AttrVal::as_str).unwrap_or_default();
            }
            tl.items.push(TimelineItem {
                period,
                title: iattrs.get("title").and_then(AttrVal::as_str).unwrap_or_default(),
                desc: iattrs.get("desc").and_then(AttrVal::as_str).unwrap_or_default(),
                status: iattrs
                    .get("status")
                    .and_then(AttrVal::as_str)
                    .map_or(MilestoneStatus::Next, |s| MilestoneStatus::parse(&s)),
            });
            if matches!(self.peek().kind, TokKind::Comma) {
                self.next();
            }
        }
        self.expect_rbrace()?;
        Ok(Node::Timeline(tl))
    }

    fn parse_flow_body(&mut self, attrs: HashMap<String, AttrVal>) -> Result<Node, ParseError> {
        let vertical = attrs
            .get("direction")
            .and_then(AttrVal::as_str)
            .is_some_and(|d| d.eq_ignore_ascii_case("vertical"));
        let mut flow = FlowNode {
            title: attrs.get("title").and_then(AttrVal::as_str).unwrap_or_default(),
            vertical,
            grow: attrs.get("grow").and_then(AttrVal::as_f32).unwrap_or(1.0),
            steps: Vec::new(),
        };
        self.expect_lbrace()?;
        while !matches!(self.peek().kind, TokKind::RBrace | TokKind::Eof) {
            let kw = match &self.peek().kind {
                TokKind::Ident(s) => s.clone(),
                _ => return Err(self.err("expected `step` inside `flow`")),
            };
            self.next();
            if !matches!(kw.as_str(), "step" | "node" | "stage") {
                return Err(self.err(format!("unexpected '{kw}' inside `flow`")));
            }
            let mut badge = String::new();
            if let TokKind::Str(s) = &self.peek().kind {
                badge = s.clone();
                self.next();
            }
            let sattrs = self.parse_inline_attrs()?;
            if badge.is_empty() {
                badge = sattrs.get("badge").and_then(AttrVal::as_str).unwrap_or_default();
            }
            flow.steps.push(FlowStep {
                badge,
                title: sattrs.get("title").and_then(AttrVal::as_str).unwrap_or_default(),
                desc: sattrs.get("desc").and_then(AttrVal::as_str).unwrap_or_default(),
                tag: sattrs.get("tag").and_then(AttrVal::as_str).unwrap_or_default(),
                tone: sattrs
                    .get("tone")
                    .and_then(AttrVal::as_str)
                    .map_or(Tone::Default, |s| Tone::parse(&s)),
            });
            if matches!(self.peek().kind, TokKind::Comma) {
                self.next();
            }
        }
        self.expect_rbrace()?;
        Ok(Node::Flow(flow))
    }
}

pub fn parse_document(src: &str) -> Result<Document, ParseError> {
    let tokens = tokenize(src)?;
    let mut parser = Parser { tokens, pos: 0 };
    parser.parse_document()
}
