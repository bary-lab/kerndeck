//! Zero-dependency pure-Rust syntax tokenizer for Rust, Python, TypeScript/JavaScript,
//! Go, SQL, Bash, JSON, YAML, and KernDeck `.kd` with theme-aware dark/light WCAG palettes.

use crate::theme::Theme;
use kerndeck_core::{Color, FontWeight, TextStyle};
use kerndeck_dsl::Tone;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyntaxLang {
    Rust,
    Python,
    TypeScript,
    Go,
    Sql,
    Bash,
    Json,
    Yaml,
    Kd,
    Plain,
}

impl SyntaxLang {
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "rust" | "rs" => Self::Rust,
            "python" | "py" | "python3" => Self::Python,
            "typescript" | "ts" | "tsx" | "javascript" | "js" | "jsx" | "mjs" => Self::TypeScript,
            "go" | "golang" => Self::Go,
            "sql" | "postgres" | "postgresql" | "sqlite" | "mysql" => Self::Sql,
            "bash" | "sh" | "shell" | "zsh" => Self::Bash,
            "json" | "jsonc" => Self::Json,
            "yaml" | "yml" => Self::Yaml,
            "kd" | "kerndeck" => Self::Kd,
            _ => Self::Plain,
        }
    }

    pub fn display_label(self, raw: &str) -> String {
        match self {
            Self::Rust => "RUST".to_string(),
            Self::Python => "PYTHON".to_string(),
            Self::TypeScript => {
                if raw.trim().eq_ignore_ascii_case("js") || raw.trim().eq_ignore_ascii_case("javascript") {
                    "JAVASCRIPT".to_string()
                } else {
                    "TYPESCRIPT".to_string()
                }
            }
            Self::Go => "GO".to_string(),
            Self::Sql => "SQL".to_string(),
            Self::Bash => "BASH".to_string(),
            Self::Json => "JSON".to_string(),
            Self::Yaml => "YAML".to_string(),
            Self::Kd => "KD".to_string(),
            Self::Plain => {
                let t = raw.trim();
                if t.is_empty() {
                    "TEXT".to_string()
                } else {
                    t.to_ascii_uppercase()
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Plain,
    Keyword,
    String,
    Comment,
    Number,
    Type,
    Punctuation,
}

#[derive(Debug, Clone, Copy)]
pub struct CodePalette {
    pub bg: Color,
    pub header_bg: Color,
    pub border: Color,
    pub header_ink: Color,
    pub gutter_ink: Color,
    pub ink: Color,
    pub keyword: Color,
    pub string: Color,
    pub number: Color,
    pub comment: Color,
    pub ty: Color,
    pub punctuation: Color,
    pub highlight_bg: Color,
    pub highlight_bar: Color,
}

impl CodePalette {
    /// Derive a WCAG AA contrast-guaranteed dark or light syntax palette from the active `Theme`.
    pub fn for_theme(t: &Theme, tone: Tone) -> Self {
        let use_light = matches!(tone, Tone::Soft | Tone::Outline)
            || (!t.is_dark && t.code_bg.relative_luminance() >= 0.35);

        if use_light {
            let bg = Color::rgb(248, 250, 252);
            let header_bg = Color::rgb(236, 241, 248);
            let highlight_bg = t.accent.lerp(bg, 0.86);
            let ensure = |c: Color| {
                let c1 = Color::ensure_wcag_contrast(c, bg, 4.8);
                Color::ensure_wcag_contrast(c1, highlight_bg, 4.6)
            };
            Self {
                bg,
                header_bg,
                border: Color::rgb(203, 213, 225),
                header_ink: Color::ensure_wcag_contrast(Color::rgb(51, 65, 85), header_bg, 5.0),
                gutter_ink: ensure(Color::rgb(100, 116, 139)),
                ink: ensure(Color::rgb(15, 23, 42)),
                keyword: ensure(Color::rgb(29, 78, 216)),
                string: ensure(Color::rgb(4, 120, 87)),
                number: ensure(Color::rgb(180, 83, 9)),
                comment: ensure(Color::rgb(100, 116, 139)),
                ty: ensure(Color::rgb(109, 40, 217)),
                punctuation: ensure(Color::rgb(71, 85, 105)),
                highlight_bg,
                highlight_bar: ensure(t.accent),
            }
        } else {
            let bg = t.code_bg;
            let header_bg = t.code_header_bg;
            let highlight_bg = t.accent.lerp(bg, 0.74);
            let ensure = |c: Color| {
                let c1 = Color::ensure_wcag_contrast(c, bg, 4.8);
                Color::ensure_wcag_contrast(c1, highlight_bg, 4.6)
            };
            Self {
                bg,
                header_bg,
                border: header_bg.lighten(0.16),
                header_ink: Color::ensure_wcag_contrast(Color::rgb(186, 200, 220), header_bg, 4.8),
                gutter_ink: ensure(Color::rgb(138, 156, 182)),
                ink: ensure(t.code_ink),
                keyword: ensure(t.code_kw),
                string: ensure(t.code_str),
                number: ensure(t.code_num),
                comment: ensure(t.code_comment),
                ty: ensure(t.code_type),
                punctuation: ensure(Color::rgb(156, 172, 198)),
                highlight_bg,
                highlight_bar: ensure(if t.is_dark {
                    t.accent
                } else {
                    t.accent.lighten(0.32)
                }),
            }
        }
    }

    pub fn style_for(&self, kind: TokenKind, base: TextStyle) -> TextStyle {
        match kind {
            TokenKind::Plain => TextStyle {
                color: self.ink,
                ..base
            },
            TokenKind::Keyword => TextStyle {
                color: self.keyword,
                weight: FontWeight::Bold,
                ..base
            },
            TokenKind::String => TextStyle {
                color: self.string,
                ..base
            },
            TokenKind::Comment => TextStyle {
                color: self.comment,
                italic: true,
                ..base
            },
            TokenKind::Number => TextStyle {
                color: self.number,
                ..base
            },
            TokenKind::Type => TextStyle {
                color: self.ty,
                ..base
            },
            TokenKind::Punctuation => TextStyle {
                color: self.punctuation,
                ..base
            },
        }
    }
}

/// Tokenize one line of source code into `(TokenKind, text)` runs without external crates.
pub fn tokenize_line(lang_raw: &str, line: &str) -> Vec<(TokenKind, String)> {
    let lang = SyntaxLang::parse(lang_raw);
    if line.is_empty() {
        return vec![(TokenKind::Plain, String::new())];
    }
    match lang {
        SyntaxLang::Json => tokenize_json_line(line),
        SyntaxLang::Yaml => tokenize_yaml_line(line),
        _ => tokenize_general_line(lang, line),
    }
}

/// Highlight a code line into styled `RichSegment` spans ready for `layout_rich_text`.
pub fn highlight_line(
    lang_raw: &str,
    line: &str,
    base: TextStyle,
    palette: &CodePalette,
) -> Vec<kerndeck_font::RichSegment> {
    tokenize_line(lang_raw, line)
        .into_iter()
        .map(|(kind, text)| kerndeck_font::RichSegment {
            text,
            style: palette.style_for(kind, base),
        })
        .collect()
}

fn push_tok(out: &mut Vec<(TokenKind, String)>, kind: TokenKind, text: String) {
    if text.is_empty() {
        return;
    }
    if let Some((last_k, last_s)) = out.last_mut()
        && *last_k == kind
    {
        last_s.push_str(&text);
        return;
    }
    out.push((kind, text));
}

fn tokenize_json_line(line: &str) -> Vec<(TokenKind, String)> {
    let chars: Vec<char> = line.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];
        if ch.is_whitespace() {
            let start = i;
            while i < chars.len() && chars[i].is_whitespace() {
                i += 1;
            }
            push_tok(&mut out, TokenKind::Plain, chars[start..i].iter().collect());
            continue;
        }
        if ch == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            push_tok(&mut out, TokenKind::Comment, chars[i..].iter().collect());
            break;
        }
        if ch == '"' {
            let start = i;
            i += 1;
            while i < chars.len() {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    i += 2;
                    continue;
                }
                if chars[i] == '"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            let mut k = i;
            while k < chars.len() && chars[k].is_whitespace() {
                k += 1;
            }
            let kind = if k < chars.len() && chars[k] == ':' {
                TokenKind::Keyword
            } else {
                TokenKind::String
            };
            push_tok(&mut out, kind, chars[start..i].iter().collect());
            continue;
        }
        if ch.is_ascii_digit() || (ch == '-' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit()) {
            let start = i;
            i += 1;
            while i < chars.len()
                && (chars[i].is_ascii_digit()
                    || matches!(chars[i], '.' | 'e' | 'E' | '+' | '-'))
            {
                i += 1;
            }
            push_tok(&mut out, TokenKind::Number, chars[start..i].iter().collect());
            continue;
        }
        if ch.is_ascii_alphabetic() {
            let start = i;
            while i < chars.len() && chars[i].is_ascii_alphanumeric() {
                i += 1;
            }
            let w: String = chars[start..i].iter().collect();
            let kind = if matches!(w.as_str(), "true" | "false" | "null") {
                TokenKind::Keyword
            } else {
                TokenKind::Plain
            };
            push_tok(&mut out, kind, w);
            continue;
        }
        let kind = if matches!(ch, '{' | '}' | '[' | ']' | ':' | ',') {
            TokenKind::Punctuation
        } else {
            TokenKind::Plain
        };
        push_tok(&mut out, kind, ch.to_string());
        i += 1;
    }
    out
}

fn tokenize_yaml_line(line: &str) -> Vec<(TokenKind, String)> {
    let mut out = Vec::new();
    let trimmed = line.trim_start();
    let indent_len = line.len() - trimmed.len();
    if indent_len > 0 {
        push_tok(&mut out, TokenKind::Plain, line[..indent_len].to_string());
    }
    if trimmed.starts_with('#') {
        push_tok(&mut out, TokenKind::Comment, trimmed.to_string());
        return out;
    }
    if trimmed == "---" || trimmed == "..." {
        push_tok(&mut out, TokenKind::Punctuation, trimmed.to_string());
        return out;
    }

    let mut rest = trimmed;
    if let Some(after_dash) = rest.strip_prefix("- ") {
        push_tok(&mut out, TokenKind::Punctuation, "- ".to_string());
        rest = after_dash;
    }

    // Split `key: value` outside quotes
    if let Some(colon_pos) = find_yaml_key_colon(rest) {
        let key = &rest[..colon_pos];
        push_tok(&mut out, TokenKind::Keyword, key.to_string());
        push_tok(&mut out, TokenKind::Punctuation, ":".to_string());
        let val_part = &rest[colon_pos + 1..];
        tokenize_yaml_value(val_part, &mut out);
    } else {
        tokenize_yaml_value(rest, &mut out);
    }
    out
}

fn find_yaml_key_colon(s: &str) -> Option<usize> {
    if s.starts_with('"') || s.starts_with('\'') || s.starts_with('[') || s.starts_with('{') {
        return None;
    }
    let bytes = s.as_bytes();
    for i in 0..bytes.len() {
        if bytes[i] == b':' && (i + 1 == bytes.len() || bytes[i + 1].is_ascii_whitespace()) {
            return if i > 0 { Some(i) } else { None };
        }
        if bytes[i] == b'#' {
            return None;
        }
    }
    None
}

fn tokenize_yaml_value(val: &str, out: &mut Vec<(TokenKind, String)>) {
    let chars: Vec<char> = val.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if ch.is_whitespace() {
            let start = i;
            while i < chars.len() && chars[i].is_whitespace() {
                i += 1;
            }
            push_tok(out, TokenKind::Plain, chars[start..i].iter().collect());
            continue;
        }
        if ch == '#' {
            push_tok(out, TokenKind::Comment, chars[i..].iter().collect());
            break;
        }
        if ch == '"' || ch == '\'' {
            let delim = ch;
            let start = i;
            i += 1;
            while i < chars.len() {
                if chars[i] == '\\' && delim == '"' && i + 1 < chars.len() {
                    i += 2;
                    continue;
                }
                if chars[i] == delim {
                    i += 1;
                    break;
                }
                i += 1;
            }
            push_tok(out, TokenKind::String, chars[start..i].iter().collect());
            continue;
        }
        if ch == '&' || ch == '*' {
            let start = i;
            i += 1;
            while i < chars.len() && !chars[i].is_whitespace() {
                i += 1;
            }
            push_tok(out, TokenKind::Type, chars[start..i].iter().collect());
            continue;
        }
        if matches!(ch, '[' | ']' | '{' | '}' | ',' | '|' | '>') {
            push_tok(out, TokenKind::Punctuation, ch.to_string());
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len()
            && !chars[i].is_whitespace()
            && !matches!(chars[i], '#' | ',' | ']' | '}')
        {
            i += 1;
        }
        let tok: String = chars[start..i].iter().collect();
        let kind = if matches!(tok.as_str(), "true" | "false" | "null" | "~") {
            TokenKind::Keyword
        } else if tok.parse::<f64>().is_ok() {
            TokenKind::Number
        } else {
            TokenKind::String
        };
        push_tok(out, kind, tok);
    }
}

fn tokenize_general_line(lang: SyntaxLang, line: &str) -> Vec<(TokenKind, String)> {
    let chars: Vec<char> = line.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;

    let supports_slash_comment = matches!(
        lang,
        SyntaxLang::Rust | SyntaxLang::TypeScript | SyntaxLang::Go | SyntaxLang::Kd | SyntaxLang::Plain
    );
    let supports_hash_comment = matches!(
        lang,
        SyntaxLang::Python | SyntaxLang::Bash | SyntaxLang::Kd
    );
    let supports_dash_comment = matches!(lang, SyntaxLang::Sql);

    while i < chars.len() {
        let ch = chars[i];

        // Whitespace
        if ch.is_whitespace() {
            let start = i;
            while i < chars.len() && chars[i].is_whitespace() {
                i += 1;
            }
            push_tok(&mut out, TokenKind::Plain, chars[start..i].iter().collect());
            continue;
        }

        // Line comments
        if (supports_slash_comment && ch == '/' && i + 1 < chars.len() && chars[i + 1] == '/')
            || (supports_hash_comment && ch == '#')
            || (supports_dash_comment && ch == '-' && i + 1 < chars.len() && chars[i + 1] == '-')
        {
            push_tok(&mut out, TokenKind::Comment, chars[i..].iter().collect());
            break;
        }

        // Inline block comment `/* ... */`
        if supports_slash_comment && ch == '/' && i + 1 < chars.len() && chars[i + 1] == '*' {
            let start = i;
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(chars.len());
            push_tok(&mut out, TokenKind::Comment, chars[start..i].iter().collect());
            continue;
        }

        // Rust attribute `#[...]` or Python decorator `@ident`
        if lang == SyntaxLang::Rust && ch == '#' && i + 1 < chars.len() && chars[i + 1] == '[' {
            let start = i;
            while i < chars.len() && chars[i] != ']' {
                i += 1;
            }
            if i < chars.len() {
                i += 1;
            }
            push_tok(&mut out, TokenKind::Type, chars[start..i].iter().collect());
            continue;
        }
        if lang == SyntaxLang::Python && ch == '@' {
            let start = i;
            i += 1;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || matches!(chars[i], '_' | '.')) {
                i += 1;
            }
            push_tok(&mut out, TokenKind::Type, chars[start..i].iter().collect());
            continue;
        }

        // Bash `$VAR` / `${VAR}` or `--flag`
        if lang == SyntaxLang::Bash && ch == '$' {
            let start = i;
            i += 1;
            if i < chars.len() && chars[i] == '{' {
                while i < chars.len() && chars[i] != '}' {
                    i += 1;
                }
                if i < chars.len() {
                    i += 1;
                }
            } else {
                while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
            }
            push_tok(&mut out, TokenKind::Type, chars[start..i].iter().collect());
            continue;
        }
        if lang == SyntaxLang::Bash
            && ch == '-'
            && i + 1 < chars.len()
            && (chars[i + 1] == '-' || chars[i + 1].is_ascii_alphabetic())
        {
            let start = i;
            i += 1;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || matches!(chars[i], '-' | '_')) {
                i += 1;
            }
            push_tok(&mut out, TokenKind::Type, chars[start..i].iter().collect());
            continue;
        }

        // Strings: `"..."`, backtick `` `...` `` (TS/Go/Bash), or `'...'` (excluding Rust lifetimes like `'a`)
        let is_single_quote_str = ch == '\''
            && (lang != SyntaxLang::Rust
                || chars[i + 1..]
                    .iter()
                    .position(|&c| c == '\'')
                    .is_some_and(|d| d == 1 || d == 2));
        let is_backtick_str = ch == '`' && matches!(lang, SyntaxLang::TypeScript | SyntaxLang::Go | SyntaxLang::Bash);
        if ch == '"' || is_single_quote_str || is_backtick_str {
            let delim = ch;
            let start = i;
            i += 1;
            while i < chars.len() {
                if chars[i] == '\\' && delim != '`' && i + 1 < chars.len() {
                    i += 2;
                    continue;
                }
                if chars[i] == delim {
                    i += 1;
                    break;
                }
                i += 1;
            }
            push_tok(&mut out, TokenKind::String, chars[start..i].iter().collect());
            continue;
        }

        // Rust lifetime `'a` / `'static`
        if lang == SyntaxLang::Rust
            && ch == '\''
            && i + 1 < chars.len()
            && (chars[i + 1].is_ascii_alphabetic() || chars[i + 1] == '_')
        {
            let start = i;
            i += 1;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            push_tok(&mut out, TokenKind::Type, chars[start..i].iter().collect());
            continue;
        }

        // Numbers (decimal, hex `0x...`, underscores `1_000`)
        if ch.is_ascii_digit() {
            let start = i;
            if ch == '0' && i + 1 < chars.len() && matches!(chars[i + 1], 'x' | 'X' | 'b' | 'B') {
                i += 2;
                while i < chars.len() && (chars[i].is_ascii_hexdigit() || chars[i] == '_') {
                    i += 1;
                }
            } else {
                while i < chars.len()
                    && (chars[i].is_ascii_digit()
                        || chars[i] == '_'
                        || (chars[i] == '.'
                            && i + 1 < chars.len()
                            && chars[i + 1].is_ascii_digit()))
                {
                    i += 1;
                }
                // Optional Rust/TS numeric suffix (`u32`, `f64`, `ms`, `n`)
                if lang == SyntaxLang::Rust
                    && i < chars.len()
                    && matches!(chars[i], 'u' | 'i' | 'f')
                {
                    while i < chars.len() && chars[i].is_ascii_alphanumeric() {
                        i += 1;
                    }
                }
            }
            push_tok(&mut out, TokenKind::Number, chars[start..i].iter().collect());
            continue;
        }

        // Identifiers, keywords, types, Rust macros
        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            // Rust macro invocation `println!` / `vec!`
            if lang == SyntaxLang::Rust && i < chars.len() && chars[i] == '!' {
                i += 1;
                push_tok(&mut out, TokenKind::Keyword, chars[start..i].iter().collect());
                continue;
            }
            let word: String = chars[start..i].iter().collect();
            let kind = classify_ident(lang, &word);
            push_tok(&mut out, kind, word);
            continue;
        }

        // Punctuation & operators
        if matches!(
            ch,
            '{' | '}' | '[' | ']' | '(' | ')' | ':' | ';' | ',' | '.' | '=' | '+' | '-' | '*' | '/' | '<' | '>' | '&' | '|' | '!' | '?'
        ) {
            push_tok(&mut out, TokenKind::Punctuation, ch.to_string());
        } else {
            push_tok(&mut out, TokenKind::Plain, ch.to_string());
        }
        i += 1;
    }

    out
}

fn classify_ident(lang: SyntaxLang, word: &str) -> TokenKind {
    match lang {
        SyntaxLang::Rust => {
            if matches!(
                word,
                "fn" | "pub" | "let" | "mut" | "const" | "static" | "struct" | "enum" | "impl"
                    | "trait" | "type" | "where" | "return" | "for" | "in" | "while" | "loop"
                    | "if" | "else" | "match" | "break" | "continue" | "async" | "await" | "use"
                    | "mod" | "crate" | "self" | "super" | "as" | "ref" | "move" | "unsafe"
                    | "extern" | "dyn" | "true" | "false"
            ) {
                TokenKind::Keyword
            } else if matches!(
                word,
                "u8" | "u16" | "u32" | "u64" | "u128" | "usize" | "i8" | "i16" | "i32" | "i64"
                    | "i128" | "isize" | "f32" | "f64" | "bool" | "str" | "char" | "Self"
            ) || is_pascal_type(word)
            {
                TokenKind::Type
            } else {
                TokenKind::Plain
            }
        }
        SyntaxLang::Python => {
            if matches!(
                word,
                "def" | "class" | "import" | "from" | "as" | "return" | "yield" | "for" | "in"
                    | "while" | "if" | "elif" | "else" | "try" | "except" | "finally" | "with"
                    | "async" | "await" | "lambda" | "pass" | "break" | "continue" | "raise"
                    | "and" | "or" | "not" | "is" | "None" | "True" | "False" | "self"
            ) {
                TokenKind::Keyword
            } else if matches!(
                word,
                "int" | "float" | "str" | "bool" | "list" | "dict" | "tuple" | "set" | "bytes"
            ) || is_pascal_type(word)
            {
                TokenKind::Type
            } else {
                TokenKind::Plain
            }
        }
        SyntaxLang::TypeScript => {
            if matches!(
                word,
                "const" | "let" | "var" | "function" | "class" | "interface" | "type" | "enum"
                    | "export" | "import" | "from" | "default" | "return" | "async" | "await"
                    | "if" | "else" | "for" | "of" | "in" | "while" | "switch" | "case" | "break"
                    | "new" | "this" | "try" | "catch" | "throw" | "typeof" | "keyof"
                    | "readonly" | "extends" | "implements" | "as" | "true" | "false" | "null"
                    | "undefined"
            ) {
                TokenKind::Keyword
            } else if matches!(
                word,
                "string" | "number" | "boolean" | "void" | "any" | "unknown" | "never"
            ) || is_pascal_type(word)
            {
                TokenKind::Type
            } else {
                TokenKind::Plain
            }
        }
        SyntaxLang::Go => {
            if matches!(
                word,
                "func" | "package" | "import" | "type" | "struct" | "interface" | "map" | "chan"
                    | "go" | "defer" | "return" | "var" | "const" | "if" | "else" | "for"
                    | "range" | "switch" | "case" | "default" | "select" | "break" | "continue"
                    | "true" | "false" | "nil" | "make" | "len" | "cap" | "append"
            ) {
                TokenKind::Keyword
            } else if matches!(
                word,
                "int" | "int32" | "int64" | "uint" | "uint32" | "uint64" | "float32" | "float64"
                    | "string" | "bool" | "byte" | "rune" | "error" | "any"
            ) || is_pascal_type(word)
            {
                TokenKind::Type
            } else {
                TokenKind::Plain
            }
        }
        SyntaxLang::Sql => {
            let up = word.to_ascii_uppercase();
            if matches!(
                up.as_str(),
                "SELECT" | "FROM" | "WHERE" | "JOIN" | "LEFT" | "RIGHT" | "INNER" | "OUTER"
                    | "ON" | "GROUP" | "ORDER" | "BY" | "HAVING" | "LIMIT" | "OFFSET" | "AS"
                    | "AND" | "OR" | "NOT" | "IN" | "IS" | "NULL" | "TRUE" | "FALSE" | "INSERT"
                    | "INTO" | "VALUES" | "UPDATE" | "SET" | "DELETE" | "CREATE" | "TABLE"
                    | "INDEX" | "VIEW" | "WITH" | "UNION" | "ALL" | "DISTINCT" | "CASE" | "WHEN"
                    | "THEN" | "ELSE" | "END" | "ASC" | "DESC" | "OVER" | "PARTITION"
            ) {
                TokenKind::Keyword
            } else if matches!(
                up.as_str(),
                "COUNT" | "SUM" | "AVG" | "MIN" | "MAX" | "COALESCE" | "ROUND" | "CAST"
                    | "INT" | "BIGINT" | "TEXT" | "VARCHAR" | "NUMERIC" | "TIMESTAMP"
                    | "BOOLEAN" | "JSONB" | "DATE"
            ) {
                TokenKind::Type
            } else {
                TokenKind::Plain
            }
        }
        SyntaxLang::Bash => {
            if matches!(
                word,
                "if" | "then" | "else" | "elif" | "fi" | "for" | "do" | "done" | "while" | "case"
                    | "esac" | "in" | "function" | "export" | "local" | "readonly" | "return"
                    | "exit" | "set" | "echo" | "printf" | "cd" | "curl" | "tar" | "git"
                    | "cargo" | "docker" | "kubectl" | "sudo" | "true" | "false" | "kerndeck"
            ) {
                TokenKind::Keyword
            } else {
                TokenKind::Plain
            }
        }
        SyntaxLang::Kd => {
            if matches!(
                word,
                "doc" | "slide" | "page" | "pages" | "row" | "col" | "grid" | "card" | "kpi"
                    | "chart" | "table" | "matrix" | "timeline" | "flow" | "gantt" | "progress"
                    | "code" | "bullets" | "callout" | "quote" | "image" | "svg" | "text"
                    | "footnote" | "badge" | "divider" | "spacer" | "true" | "false"
            ) {
                TokenKind::Keyword
            } else {
                TokenKind::Plain
            }
        }
        SyntaxLang::Json | SyntaxLang::Yaml | SyntaxLang::Plain => TokenKind::Plain,
    }
}

fn is_pascal_type(word: &str) -> bool {
    let mut chars = word.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_uppercase() && chars.any(|c| c.is_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizes_all_eight_languages_cleanly() {
        let cases = [
            ("rust", "pub fn run(n: usize) -> Result<String> { 42 } // fast", TokenKind::Keyword, TokenKind::Type, TokenKind::Number, TokenKind::Comment),
            ("python", "async def build(deck: Deck) -> int: return 100 # ok", TokenKind::Keyword, TokenKind::Type, TokenKind::Number, TokenKind::Comment),
            ("ts", "export const run = (x: number): Promise<void> => 7; // ts", TokenKind::Keyword, TokenKind::Type, TokenKind::Number, TokenKind::Comment),
            ("go", "func Serve(port int) error { return nil } // go", TokenKind::Keyword, TokenKind::Type, TokenKind::Keyword, TokenKind::Comment),
            ("sql", "SELECT COUNT(id) FROM metrics WHERE latency < 20 -- p99", TokenKind::Keyword, TokenKind::Type, TokenKind::Number, TokenKind::Comment),
            ("bash", "cargo build --profile release-lite && echo $HOME # sh", TokenKind::Keyword, TokenKind::Type, TokenKind::Punctuation, TokenKind::Comment),
            ("json", r#"  "version": "6.2.0", // release"#, TokenKind::Keyword, TokenKind::String, TokenKind::Punctuation, TokenKind::Comment),
            ("yaml", "theme: keynote-dark # primary", TokenKind::Keyword, TokenKind::String, TokenKind::Punctuation, TokenKind::Comment),
        ];

        for (lang, line, k1, k2, k3, k4) in cases {
            let toks = tokenize_line(lang, line);
            assert!(toks.iter().any(|(k, _)| *k == k1), "{lang}: missing {k1:?} in {toks:?}");
            assert!(toks.iter().any(|(k, _)| *k == k2), "{lang}: missing {k2:?} in {toks:?}");
            assert!(toks.iter().any(|(k, _)| *k == k3), "{lang}: missing {k3:?} in {toks:?}");
            assert!(toks.iter().any(|(k, _)| *k == k4), "{lang}: missing {k4:?} in {toks:?}");
        }
    }

    #[test]
    fn dark_and_light_code_palettes_pass_wcag_aa_contrast() {
        for theme in crate::ThemeCatalog::all() {
            for tone in [Tone::Default, Tone::Soft] {
                let pal = CodePalette::for_theme(&theme, tone);
                for fg in [
                    pal.ink,
                    pal.keyword,
                    pal.string,
                    pal.number,
                    pal.comment,
                    pal.ty,
                    pal.punctuation,
                    pal.gutter_ink,
                    pal.highlight_bar,
                ] {
                    assert!(
                        Color::contrast_ratio(fg, pal.bg) >= 4.5,
                        "theme {} tone {:?} token {} failed contrast on bg {}",
                        theme.name,
                        tone,
                        fg.to_hex_string(),
                        pal.bg.to_hex_string()
                    );
                    assert!(
                        Color::contrast_ratio(fg, pal.highlight_bg) >= 4.5,
                        "theme {} tone {:?} token {} failed contrast on highlight_bg {}",
                        theme.name,
                        tone,
                        fg.to_hex_string(),
                        pal.highlight_bg.to_hex_string()
                    );
                }
            }
        }
    }
}
