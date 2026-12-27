//! Pure-Rust LaTeX math to publication-grade Unicode mathematical typography converter.
//!
//! Carefully distinguishes real LaTeX expressions (`$E = mc^2$`, `$\sum_{i=1}^n x_i$`) from
//! currency literals (`$48.2M`, `$1.15`, `$10M–$20M`).

/// Convert all inline `$...$` LaTeX math spans inside prose without touching currency `$48.2M`.
pub fn render_inline_math(input: &str) -> String {
    if !input.contains('$') {
        return input.to_string();
    }
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'$' {
            // Skip escaped `\$`
            if i > 0 && bytes[i - 1] == b'\\' {
                out.pop();
                out.push('$');
                i += 1;
                continue;
            }
            // Handle display `$$...$$` inline if encountered
            if i + 1 < bytes.len()
                && bytes[i + 1] == b'$'
                && let Some(rel_end) = input[i + 2..].find("$$")
            {
                let expr = &input[i + 2..i + 2 + rel_end];
                out.push_str(&render_latex_expr(expr));
                i += 4 + rel_end;
                continue;
            }
            // Inline `$...$` heuristic: must have closing `$` on the same line, non-empty,
            // no leading/trailing space inside `$`, and must NOT look like a price (`$48.2M`, `$100`).
            if let Some(rel_end) = input[i + 1..].find('$') {
                let expr = &input[i + 1..i + 1 + rel_end];
                if is_likely_math_span(expr) {
                    out.push_str(&render_latex_expr(expr));
                    i += 2 + rel_end;
                    continue;
                }
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn is_likely_math_span(expr: &str) -> bool {
    if expr.is_empty() || expr.contains('\n') {
        return false;
    }
    if expr.starts_with(' ') || expr.ends_with(' ') {
        return false;
    }
    // Prices like `$48.2M` followed later by `$12M` have text between them starting with digits
    // or containing prose words. Require math signal (`\`, `^`, `_`, `=`, `<`, `>`, `+`, `*`, `/`)
    // OR a short single mathematical variable/term (`x`, `n`, `k`).
    let first = expr.chars().next().unwrap();
    if first.is_ascii_digit() {
        // Only treat digit-leading span as math if it contains explicit LaTeX or equation operators
        // and no currency magnitude words.
        let has_math_op = expr.contains('\\')
            || expr.contains('^')
            || expr.contains('_')
            || expr.contains('=');
        return has_math_op && expr.len() <= 64;
    }
    let has_math_token = expr.contains('\\')
        || expr.contains('^')
        || expr.contains('_')
        || expr.contains('=')
        || expr.contains('<')
        || expr.contains('>')
        || expr.contains('+')
        || expr.contains('~');
    if has_math_token {
        return true;
    }
    // Short single symbol like `$x$`, `$N$`, `$O(n \log n)$`
    expr.len() <= 8 && expr.chars().all(|c| c.is_ascii_alphanumeric() || "()[]-,".contains(c))
}

/// Convert a LaTeX math expression (without outer `$` delimiters) into clean Unicode math typography.
pub fn render_latex_expr(raw: &str) -> String {
    let mut s = raw.trim().to_string();

    // Expand `\frac{a}{b}` and `\sqrt{a}` iteratively (handles nested braces cleanly).
    s = expand_frac(&s);
    s = expand_sqrt(&s);
    s = strip_wrapper_cmd(&s, "\\text");
    s = strip_wrapper_cmd(&s, "\\mathrm");
    s = strip_wrapper_cmd(&s, "\\mathbf");
    s = strip_wrapper_cmd(&s, "\\mathit");
    s = strip_wrapper_cmd(&s, "\\operatorname");

    // Replace LaTeX commands (longest first to avoid prefix collisions like `\leq` vs `\le`).
    const COMMANDS: &[(&str, &str)] = &[
        ("\\Longleftrightarrow", "⇔"),
        ("\\longrightarrow", "→"),
        ("\\longleftarrow", "←"),
        ("\\leftrightarrow", "↔"),
        ("\\Leftrightarrow", "⇔"),
        ("\\Rightarrow", "⇒"),
        ("\\Leftarrow", "⇐"),
        ("\\rightarrow", "→"),
        ("\\leftarrow", "←"),
        ("\\mapsto", "↦"),
        ("\\approx", "≈"),
        ("\\equiv", "≡"),
        ("\\propto", "∝"),
        ("\\subseteq", "⊆"),
        ("\\supseteq", "⊇"),
        ("\\subset", "⊂"),
        ("\\supset", "⊃"),
        ("\\notin", "∉"),
        ("\\forall", "∀"),
        ("\\exists", "∃"),
        ("\\partial", "∂"),
        ("\\nabla", "∇"),
        ("\\infty", "∞"),
        ("\\times", "×"),
        ("\\cdot", "·"),
        ("\\cdots", "⋯"),
        ("\\ldots", "…"),
        ("\\dots", "…"),
        ("\\prod", "∏"),
        ("\\sum", "∑"),
        ("\\int", "∫"),
        ("\\oint", "∮"),
        ("\\div", "÷"),
        ("\\neq", "≠"),
        ("\\leq", "≤"),
        ("\\geq", "≥"),
        ("\\ll", "≪"),
        ("\\gg", "≫"),
        ("\\le", "≤"),
        ("\\ge", "≥"),
        ("\\ne", "≠"),
        ("\\pm", "±"),
        ("\\mp", "∓"),
        ("\\to", "→"),
        ("\\in", "∈"),
        ("\\cup", "∪"),
        ("\\cap", "∩"),
        ("\\emptyset", "∅"),
        ("\\therefore", "∴"),
        ("\\because", "∵"),
        ("\\deg", "°"),
        ("\\angle", "∠"),
        ("\\perp", "⊥"),
        ("\\parallel", "∥"),
        ("\\sim", "∼"),
        ("\\simeq", "≃"),
        ("\\cong", "≅"),
        ("\\land", "∧"),
        ("\\lor", "∨"),
        ("\\neg", "¬"),
        // Greek uppercase
        ("\\Gamma", "Γ"),
        ("\\Delta", "Δ"),
        ("\\Theta", "Θ"),
        ("\\Lambda", "Λ"),
        ("\\Xi", "Ξ"),
        ("\\Pi", "Π"),
        ("\\Sigma", "Σ"),
        ("\\Phi", "Φ"),
        ("\\Psi", "Ψ"),
        ("\\Omega", "Ω"),
        // Greek lowercase
        ("\\varepsilon", "ε"),
        ("\\varphi", "φ"),
        ("\\alpha", "α"),
        ("\\beta", "β"),
        ("\\gamma", "γ"),
        ("\\delta", "δ"),
        ("\\epsilon", "ε"),
        ("\\zeta", "ζ"),
        ("\\eta", "η"),
        ("\\theta", "θ"),
        ("\\iota", "ι"),
        ("\\kappa", "κ"),
        ("\\lambda", "λ"),
        ("\\mu", "μ"),
        ("\\nu", "ν"),
        ("\\xi", "ξ"),
        ("\\pi", "π"),
        ("\\rho", "ρ"),
        ("\\sigma", "σ"),
        ("\\tau", "τ"),
        ("\\upsilon", "υ"),
        ("\\phi", "φ"),
        ("\\chi", "χ"),
        ("\\psi", "ψ"),
        ("\\omega", "ω"),
        // Blackboard bold
        ("\\mathbb{R}", "ℝ"),
        ("\\mathbb{N}", "ℕ"),
        ("\\mathbb{Z}", "ℤ"),
        ("\\mathbb{Q}", "ℚ"),
        ("\\mathbb{C}", "ℂ"),
        ("\\mathbb{E}", "𝔼"),
        ("\\mathbb{P}", "ℙ"),
        // Sizing / spacing directives
        ("\\left", ""),
        ("\\right", ""),
        ("\\quad", "  "),
        ("\\qquad", "    "),
        ("\\,", " "),
        ("\\;", " "),
        ("\\:", " "),
        ("\\!", ""),
        ("\\log", "log"),
        ("\\ln", "ln"),
        ("\\exp", "exp"),
        ("\\sin", "sin"),
        ("\\cos", "cos"),
        ("\\tan", "tan"),
        ("\\max", "max"),
        ("\\min", "min"),
        ("\\arg", "arg"),
        ("\\lim", "lim"),
        ("\\%", "%"),
    ];
    for &(pat, rep) in COMMANDS {
        if s.contains(pat) {
            s = s.replace(pat, rep);
        }
    }

    // Convert `^{...}` / `^x` and `_{...}` / `_x` into Unicode super/subscripts when representable.
    s = convert_scripts(&s);

    // Strip any leftover grouping braces `{` `}` and normalize spaces.
    let cleaned: String = s.chars().filter(|&c| c != '{' && c != '}').collect();
    let mut normalized = String::with_capacity(cleaned.len());
    let mut prev_space = false;
    for ch in cleaned.chars() {
        if ch == ' ' {
            if !prev_space {
                normalized.push(' ');
            }
            prev_space = true;
        } else {
            normalized.push(ch);
            prev_space = false;
        }
    }
    normalized.trim().to_string()
}

fn read_brace_group(s: &str, start: usize) -> Option<(String, usize)> {
    let bytes = s.as_bytes();
    let mut i = start;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    if i >= bytes.len() {
        return None;
    }
    if bytes[i] != b'{' {
        let ch = s[i..].chars().next()?;
        return Some((ch.to_string(), i + ch.len_utf8()));
    }
    let mut depth = 0usize;
    let mut j = i;
    while j < bytes.len() {
        match bytes[j] {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((s[i + 1..j].to_string(), j + 1));
                }
            }
            _ => {}
        }
        j += 1;
    }
    None
}

fn expand_frac(input: &str) -> String {
    let mut s = input.to_string();
    for _ in 0..64 {
        let Some(pos) = s.find("\\frac") else {
            break;
        };
        let after = pos + 5;
        if let Some((num, next)) = read_brace_group(&s, after)
            && let Some((den, end)) = read_brace_group(&s, next)
        {
            let fmt_part = |p: &str| {
                let t = p.trim();
                if t.contains(' ') || t.contains('+') || t.contains('-') {
                    format!("({t})")
                } else {
                    t.to_string()
                }
            };
            let rep = format!("{} / {}", fmt_part(&num), fmt_part(&den));
            s.replace_range(pos..end, &rep);
        } else {
            break;
        }
    }
    s
}

fn expand_sqrt(input: &str) -> String {
    let mut s = input.to_string();
    for _ in 0..64 {
        let Some(pos) = s.find("\\sqrt") else {
            break;
        };
        let after = pos + 5;
        if let Some((arg, end)) = read_brace_group(&s, after) {
            let t = arg.trim();
            let rep = if t.chars().count() == 1 {
                format!("√{t}")
            } else {
                format!("√({t})")
            };
            s.replace_range(pos..end, &rep);
        } else {
            break;
        }
    }
    s
}

fn strip_wrapper_cmd(input: &str, cmd: &str) -> String {
    let mut s = input.to_string();
    for _ in 0..64 {
        let Some(pos) = s.find(cmd) else {
            break;
        };
        let after = pos + cmd.len();
        if let Some((inner, end)) = read_brace_group(&s, after) {
            s.replace_range(pos..end, &inner);
        } else {
            break;
        }
    }
    s
}

fn convert_scripts(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if (b == b'^' || b == b'_') && i + 1 < bytes.len() {
            let is_sup = b == b'^';
            if let Some((grp, end)) = read_brace_group(input, i + 1) {
                let mapped: Option<String> = grp
                    .chars()
                    .map(|c| if is_sup { to_superscript(c) } else { to_subscript(c) })
                    .collect();
                if let Some(m) = mapped {
                    out.push_str(&m);
                } else if grp.chars().count() == 1 {
                    out.push(b as char);
                    out.push_str(&grp);
                } else {
                    out.push(b as char);
                    out.push('(');
                    out.push_str(&grp);
                    out.push(')');
                }
                i = end;
                continue;
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn to_superscript(c: char) -> Option<char> {
    Some(match c {
        '0' => '⁰',
        '1' => '¹',
        '2' => '²',
        '3' => '³',
        '4' => '⁴',
        '5' => '⁵',
        '6' => '⁶',
        '7' => '⁷',
        '8' => '⁸',
        '9' => '⁹',
        '+' => '⁺',
        '-' => '⁻',
        '=' => '⁼',
        '(' => '⁽',
        ')' => '⁾',
        'n' => 'ⁿ',
        'i' => 'ⁱ',
        'T' => 'ᵀ',
        _ => return None,
    })
}

fn to_subscript(c: char) -> Option<char> {
    Some(match c {
        '0' => '₀',
        '1' => '₁',
        '2' => '₂',
        '3' => '₃',
        '4' => '₄',
        '5' => '₅',
        '6' => '₆',
        '7' => '₇',
        '8' => '₈',
        '9' => '₉',
        '+' => '₊',
        '-' => '₋',
        '=' => '₌',
        '(' => '₍',
        ')' => '₎',
        'a' => 'ₐ',
        'e' => 'ₑ',
        'i' => 'ᵢ',
        'j' => 'ⱼ',
        'k' => 'ₖ',
        'n' => 'ₙ',
        'o' => 'ₒ',
        'r' => 'ᵣ',
        's' => 'ₛ',
        't' => 'ₜ',
        'x' => 'ₓ',
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_latex_equations_while_preserving_currency() {
        assert_eq!(render_latex_expr(r"E = mc^2"), "E = mc²");
        assert_eq!(
            render_latex_expr(r"\sum_{i=1}^{n} \frac{x_i}{n} \approx \mu"),
            "∑ᵢ₌₁ⁿ xᵢ / n ≈ μ"
        );
        assert_eq!(
            render_inline_math("ARR grew from $20.2M to $48.2M with complexity $O(n^2)$."),
            "ARR grew from $20.2M to $48.2M with complexity O(n²)."
        );
    }
}
