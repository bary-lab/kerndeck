# KernDeck DSL (`.kd`) & Tooling Reference

> **AI Token Budget:** Run `kerndeck spec` (or call MCP tool `get_dsl_spec`) to retrieve the ultra-compact `< 1,000`-token system prompt spec. This document provides the full human & agent reference for every syntax element, widget, theme, CLI flag, and MCP method.

---

## 1. Document Header (`doc { ... }`)

```kd
doc {
  kind: deck                  // deck | report
  theme: executive            // executive | keynote-dark | editorial | venture | ivory
  size: 16:9                  // 16:9 | 4:3 | a4 | letter
  title: "Series B Deck"
  subtitle: "Optional Subtitle"
  author: "Helios AI · Q4 2026"
  footer: "CONFIDENTIAL"
  font_scale: 1.0             // optional global typographic scale (0.65..1.5)
}
```

### Built-In Consulting & Keynote Themes
| Theme Slug | Aesthetic Profile | Best For |
| :--- | :--- | :--- |
| `executive` | Crisp Alabaster + Deep Navy (`#0B1E3F`) + Sapphire (`#1D4ED8`) | Board decks, Series A–C fundraising, McKinsey-style strategy |
| `keynote-dark` | Obsidian (`#090D18`) + Electric Cyan (`#38BDF8`) + Violet Glow | Hardware launches, AI developer keynotes, dark-room demos |
| `editorial` | Clean White + Georgia / Songti SC Serif + Ink Navy (`#1E3A8A`) | Equity research reports, A4 whitepapers, technical briefings |
| `venture` | Deep Indigo (`#1E1B4B`) + Venture Violet (`#6366F1`) + Cyan | High-growth startup narratives, product vision decks |
| `ivory` | Warm Ivory (`#FAF8F3`) + Forest Emerald (`#14332A`) + Amber | Sovereign funds, private equity, luxury strategy reviews |

---

## 2. Slides, Pages & Auto-Paginated Reports

### Deck Slides
- **Cover:** `slide cover { kicker: "..." title: "..." subtitle: "..." meta: "..." }`
- **Section Divider:** `slide section { kicker: "01" title: "Section Title" subtitle: "..." }`
- **Hero Showcase:** `slide hero { kicker: "..." title: "..." subtitle: "..." ...children }`
- **Standard Slide:** `slide "Slide Title" { kicker: "02 · TOPIC" subtitle: "..." notes: "Speaker notes..." ...children }`
- **Closing / CTA:** `slide closing { kicker: "..." title: "..." subtitle: "..." meta: "..." ...children }`

### Report Pages
- **Explicit Page:** `page "Page Title" { kicker: "SECTION 1" subtitle: "..." ...children }`
- **Auto-Paginated Flow:** `pages { ...blocks }` — KernDeck measures every block's exact rendered height and automatically inserts page breaks with running headers and page numbers.

---

## 3. Flexbox & Grid Layout Containers

Never hardcode `x, y, width, height` pixels. Compose responsive structures with:

```kd
row gap=14 align=stretch grow=1 {
  col gap=10 grow=1 { ... }
  card title="Overview" subtitle="Q4 2026" tag="LIVE" tone=default padding=14 grow=1 { ... }
}

grid cols=3 weights=[1.2, 1, 1] gap=14 grow=1 {
  card title="Left" { ... }
  card title="Middle" { ... }
  card title="Right" { ... }
}
```
- `align`: `stretch` (default) | `start` | `center` | `end`
- `tone` (cards/callouts/badges/KPIs): `default` | `accent` | `soft` | `dark` | `outline` | `positive` | `warning` | `danger` | `neutral`

---

## 4. Typography, Bullets, Callouts & Badges

Inline formatting is supported inside `text`, `bullets`, and `callout`:
- `**bold phrase**` renders in semi-bold/bold weight.
- `` `inline_code()` `` renders in monospace with subtle tint pill.

```kd
h1 "Section Headline"
h2 "Subsection Heading"
h3 "Card Group Heading"
text "Body copy with **bold emphasis** and `zero_copy()` inline code." size=12.5 color="#0F172A" bold=false muted=false align=left

bullets ordered=false size=12.5 gap=6 {
  - "**Point One:** Full bilingual 中英混排自动断行 with CJK kinsoku rules."
  - "**Point Two:** Measured strictly from TrueType glyph advances and kerning."
}

callout title="Key Takeaway" tone=accent "Deterministic multi-target compilation guarantees parity across PPTX, PDF, and PNG."
badge "ZERO OVERFLOW" tone=positive
divider
spacer size=10
```

---

## 5. Data Visualization & Commercial Widgets

### KPI Cards (with Optional Vector Sparklines)
```kd
kpi "$48.2M" label="Annualized ARR" delta="+380% YoY" sub="Q4 2026" tone=positive spark=[8.4, 13.2, 19.8, 28.5, 38.4, 48.2]
```

### 7 Native Vector Chart Types (`bar | hbar | stacked | line | area | pie | donut`)
```kd
chart area title="Quarterly ARR Velocity ($M)" subtitle="Q1'25 – Q4'26" unit="M" legend=true height=220 grow=1 {
  labels: ["Q1'25", "Q2'25", "Q3'25", "Q4'25", "Q1'26", "Q2'26"]
  series "Total ARR" color="#1D4ED8": [8.4, 13.2, 19.8, 28.5, 38.4, 48.2]
  series "On-Prem" color="#0F766E": [5.2, 8.9, 13.4, 19.8, 28.1, 38.6]
}
```
- **Automatic smart formatting:** preserves 2-decimal precision for small values (`$0.24`, `$1.15`), vertical endpoint de-collision on multi-series line/area charts, and grouped bar value labels.

### Tables & Comparison Matrices
```kd
table title="Five-Year Financial Model ($M)" highlight_col=3 compact=false {
  headers: ["Metric", "FY25A", "FY26A", "FY27E", "FY28E"]
  row: ["Ending ARR", "$20.2", "$48.2", "$115.0", "$238.0"]
  row: ["Gross Margin", "71.2%", "78.4%", "82.0%", "84.5%"]
}

matrix title="Capability Matrix" highlight_col=1 {
  headers: ["Capability", "KernDeck", "python-pptx", "Chrome PDF"]
  row: ["Editable OOXML .pptx", "✓ Native", "✓ Native", "✕ None"]
  row: ["Zero-Overflow Autofix", "✓ 100%", "✕ None", "✕ None"]
}
```
- Columns with `>= 75%` numeric values right-align automatically; mixed comparison columns left-align cleanly; `✓` / `✕` / `◐` receive semantic color badges.

### Timelines, Architecture Flows & Syntax-Highlighted Code
```kd
timeline title="2026–2027 Roadmap" direction=horizontal {
  item "Q4 2026" title="SDK Preview" desc="Rust + Python SDK release" status=done
  item "Q1 2027" title="Pre-Orders" desc="Global online store opens" status=active
  item "Q2 2027" title="Mass Shipping" desc="Volume appliance rollout" status=next
}

flow title="Inference Pipeline" direction=horizontal {
  step "01" title="Ingest" desc="Zero-copy RPC" tag="0.2ms" tone=accent
  step "02" title="KV Route" desc="RDMA prefix hit" tag="1.1ms" tone=positive
  step "03" title="Decode" desc="FP8 tensor core" tag="68 tok/s" tone=default
}

code lang="rust" title="router.rs" size=10 """
pub fn route_zero_copy(req: &Request) -> ClusterId {
    let prefix_hash = req.kv_prefix_hash();
    RING.lookup_rdma_owner(prefix_hash)
}
"""
```

---

## 6. CLI Command Reference

| Command | Purpose |
| :--- | :--- |
| `kerndeck build <in.kd> [-o DIR] [-f pptx,pdf,png] [-s 2.0] [--autofix] [--json]` | Compile `.kd` into one or all three targets |
| `kerndeck eval <in.kd> [--autofix] [--write fixed.kd] [--json]` | Run layout & WCAG QA (`exit 0` iff `0` defects) |
| `kerndeck inspect <file.pptx\|file.pdf> [--json]` | Validate OOXML OPC/XML or PDF 1.7 xref/font structure |
| `kerndeck spec` | Print `< 1,000`-token AI DSL specification |
| `kerndeck themes [--json]` | List all 5 themes with palette metadata |
| `kerndeck mcp` | Run slim 5-tool MCP JSON-RPC 2.0 stdio server |

---

## 7. Slim 5-Tool MCP Server Protocol

KernDeck communicates over standard newline-delimited JSON-RPC 2.0 (`stdin`/`stdout`). Exposed tools:

1. **`get_dsl_spec`** — Returns the `< 1,000`-token `.kd` syntax reference.
2. **`list_themes`** — Returns all 5 themes with dark/light flags and hex color tokens.
3. **`eval_layout`** (`{ "dsl": "..." }`) — Parses, lays out, and returns structured defect telemetry + QA score (`0..100`).
4. **`autofix_document`** (`{ "dsl": "..." }`) — Runs iterative `--autofix` and returns repaired `dsl` + final `0`-defect QA report.
5. **`render_document`** (`{ "dsl": "...", "out_dir": "...", "stem": "...", "formats": ["pptx","pdf","png"], "scale": 2.0, "autofix": true }`) — Compiles directly to disk and returns output file paths, byte sizes, and QA metrics.
