//! Compact AI-native DSL specification strictly under 1,000 tokens for LLM prompt injection & MCP.

pub const DSL_SPEC: &str = r##"# KernDeck DSL (.kd) — Compact AI Specification

## Document Header
```kd
doc {
  kind: deck            // deck | report
  theme: executive      // executive | keynote-dark | editorial | venture | ivory | swiss | financial
  accent: "#1D4ED8"     // optional WCAG-safe enterprise brand accent override
  size: 16:9            // 16:9 | 4:3 | a4 | letter
  title: "Deck Title"
  subtitle: "Optional Subtitle"
  author: "Author · Date"
  footer: "CONFIDENTIAL"
  font_scale: 1.0       // optional global scale (0.65..1.5)
}
```

## Slides & Pages
- `slide cover { kicker: "..." title: "..." subtitle: "..." meta: "..." }`
- `slide section { kicker: "01" title: "Section Name" subtitle: "..." }`
- `slide hero { kicker: "..." title: "..." subtitle: "..." ... }`
- `slide closing { kicker: "..." title: "..." subtitle: "..." meta: "..." }`
- `slide "Slide Title" { kicker: "01 · TOPIC" subtitle: "..." ... }`
- For reports: use `page "Page Title" { ... }` or `pages { ... }` (auto-paginated A4/Letter flow).

## Flexbox & Grid Containers
- `row gap=14 align=stretch|start|center|end grow=1 { ... }`
- `col gap=10 align=stretch|start|center|end grow=1 { ... }`
- `grid cols=3 weights=[1.2, 1, 1] gap=14 grow=1 { ... }`
- `card title="..." subtitle="..." tag="..." tone=default|accent|soft|dark|outline padding=14 grow=1 { ... }`

## Typography & Callouts (Inline `**bold**` & `` `code` `` supported)
- `h1`..`h3` / `text "..." size=13 color="#..." bold=true italic=true link="https://..."`
- `bullets ordered=false size=13 gap=6 { - "**Lead:** detail..." }`
- `callout title="Insight" tone=accent|positive|warning|danger "Takeaway..."`
- `quote "..." author="Name" role="CTO" tone=accent` | `toc title="Contents"` | `footnote "Source: ..."`
- `badge "NEW" tone=accent|positive|warning|danger|neutral` | `divider` | `spacer size=12`

## Data Visualization & Commercial Widgets
- `kpi "$48M" label="ARR" delta="+380% YoY" sub="Q4 2026" tone=positive spark=[10,18,29,48]`
- `chart bar|hbar|stacked|line|area|pie|donut|waterfall|scatter title="..." unit="M" legend=true height=220 grow=1 {`
  `  labels: ["Q1", "Q2", "Q3", "Q4"]`
  `  series "Enterprise" color="#1D4ED8": [12, 19, 28, 41]`
  `}`
- `table title="..." highlight_col=1 compact=false { headers: ["Col1","Col2"] row: ["A","1"] }`
- `matrix title="..." highlight_col=1 { headers: ["Feature","Us","Legacy"] row: ["Auto-Layout","✓","✕"] }`
- `timeline title="..." direction=horizontal|vertical { item "Q1" title="..." desc="..." status=done|active|next }`
- `flow title="..." direction=horizontal|vertical { step "01" title="..." desc="..." tag="2ms" tone=accent }`
- `code lang="rust" title="example.rs" size=10 """ ... """`
- `progress title="..." { item "GPU Util" value=84 max=100 display="84%" tone=positive }`
- `image "path.png" caption="..." fit=contain|cover radius=8 height=200 grow=1`

## Layout Rules
- Never hardcode pixel coordinates; use `row`, `col`, `grid`, and `grow`.
- Run `kerndeck eval --autofix` to guarantee 0 overflow, 0 overlap, and WCAG AA contrast.
"##;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{parse_document, serialize_document};

    #[test]
    fn spec_is_strictly_under_1000_tokens() {
        // Conservative BPE token estimate (~1.35 tokens per whitespace-delimited word, or chars / 3.5).
        let words = DSL_SPEC.split_whitespace().count();
        let est_tokens = ((words as f32 * 1.45).max(DSL_SPEC.len() as f32 / 3.5)) as usize;
        assert!(
            est_tokens < 1000,
            "DSL_SPEC exceeded 1,000 token budget! words={words}, chars={}, est_tokens={est_tokens}",
            DSL_SPEC.len()
        );
    }

    #[test]
    fn parses_and_roundtrips_rich_document() {
        let src = r##"
doc {
  kind: deck
  theme: executive
  size: 16:9
  title: "Test Deck"
  footer: "CONFIDENTIAL"
}

slide cover {
  kicker: "SERIES B"
  title: "AI Infra"
  subtitle: "零溢出引擎"
  meta: "2026"
}

slide "Traction" {
  kicker: "01 · METRICS"
  subtitle: "Strong YoY acceleration"
  grid cols=2 gap=14 {
    kpi "$48.2M" label="ARR" delta="+380%" tone=positive spark=[10, 20, 35, 48]
    card title="Highlights" tone=soft {
      bullets {
        - "**Fast:** < 20ms cold start"
        - "**精准:** Real TrueType glyph metrics"
      }
    }
  }
  row gap=16 {
    chart bar title="Revenue" unit="M" grow=1.2 {
      labels: ["Q1", "Q2", "Q3"]
      series "ARR" color="#1D4ED8": [12, 24, 48]
    }
    matrix title="Compare" highlight_col=1 grow=1 {
      headers: ["Feature", "KernDeck", "Legacy"]
      row: ["Native PPTX", "✓", "✕"]
    }
  }
  code lang="rust" title="main.rs" line_numbers=false highlight=[1, 3..4] start_line=10 tone=soft """
fn main() {
    let x = 42;
    println!("hello {x}");
}
"""
}
"##;
        let doc1 = parse_document(src).expect("initial parse");
        assert_eq!(doc1.slides.len(), 2);
        let serialized = serialize_document(&doc1);
        let doc2 = parse_document(&serialized).expect("roundtrip parse");
        assert_eq!(doc1, doc2);
    }
}
