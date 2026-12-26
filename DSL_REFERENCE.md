# KernDeck DSL (`.kd`) & Tooling Reference

> **AI Token Budget:** Run `kerndeck spec` (or call MCP tool `get_dsl_spec`) to retrieve the ultra-compact `< 1,000`-token system prompt spec. This document provides the complete reference for every syntax block, chart type, widget, theme, CLI command, and MCP method.

---

## 1. Document Header (`doc { ... }`)

```kd
doc {
  kind: deck                  // deck | report
  theme: executive            // executive | keynote-dark | editorial | venture | ivory | swiss | financial
  size: 16:9                  // 16:9 | 4:3 | a4 | letter
  title: "Series B Deck"
  subtitle: "Optional Subtitle"
  author: "Helios AI · Q4 2026"
  subject: "Institutional Financing Presentation"     // embedded in PDF /Info & OOXML core.xml
  keywords: "AI Infra, KV-Cache, Series B"            // embedded in PDF /Info & OOXML core.xml
  footer: "CONFIDENTIAL"
  accent: "#1D4ED8"           // optional brand accent override (auto-enforces WCAG AA contrast!)
  font_scale: 1.0             // optional global typographic scale (0.65..1.5)
}
```

### 7 Built-In WCAG-Verified Themes
| Theme Slug | Aesthetic Profile | Best For |
| :--- | :--- | :--- |
| `executive` | Crisp Alabaster + Deep Navy (`#0B1E3F`) + Sapphire (`#1D4ED8`) | Board decks, Series A–C fundraising, McKinsey-style strategy |
| `keynote-dark` | Obsidian (`#090D18`) + Electric Cyan (`#38BDF8`) + Violet Glow | Hardware launches, AI developer keynotes, dark-room demos |
| `editorial` | Clean White + Georgia / Songti SC Serif + Ink Navy (`#1E3A5F`) | Equity research reports, A4 whitepapers, technical briefings |
| `venture` | Deep Indigo (`#1E1B4B`) + Venture Violet (`#6366F1`) + Cyan | High-growth startup narratives, product vision decks |
| `ivory` | Warm Ivory (`#FAF8F3`) + Forest Emerald (`#14332A`) + Amber | Sovereign funds, private equity, luxury strategy reviews |
| `swiss` | Pure White + Jet Black (`#0A0A0A`) + Vermilion (`#DC2626`), sharp 3pt radii, zero drop shadows | Bauhaus design reviews, architectural & engineering specs |
| `financial` | Warm Salmon-Parchment (`#FFF6EE`) + Deep Burgundy (`#881337`) + Oxford Navy + Serif Display | FT-grade institutional financial bridges, M&A memos, earnings decks |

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

Never hardcode pixel coordinates. Compose responsive structures with:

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
- `tone`: `default` | `accent` | `soft` | `dark` | `outline` | `positive` | `warning` | `danger` | `neutral`

---

## 4. Typography, Links, Footnotes, Pull-Quotes & Clickable TOC

Inline formatting is supported inside `text`, `bullets`, `callout`, and `quote`:
- `**bold**`, `*italic*`, `***bold italic***`, and `` `inline_code()` ``.
- Short unit slash expressions (`145 tok/s`, `384 GB/s`, `A/B`, `Q1/Q2`) never break mid-unit, and 2–4 line slide titles use optical line balancing to eliminate single-word orphans.

```kd
h1 "Section Headline"
h2 "Subsection Heading"
h3 "Card Group Heading"
text "Read the full benchmark at **kerndeck.dev**." link="https://kerndeck.dev" size=12 color="#1D4ED8"

bullets ordered=false size=12.5 gap=6 {
  - "**Point One:** Full bilingual 中英混排自动断行 with CJK kinsoku rules."
  - "**Point Two:** Measured strictly from TrueType glyph advances and kerning."
}

quote author="Dr. Elena Vance" role="VP AI Infrastructure, Global Tier-1 Bank" tone=accent "Helios cut our 128K reasoning P99 latency by **73%** while saving **$4.8M/yr** across our trading clusters."

toc title="Executive Agenda"

callout title="Key Takeaway" tone=accent "Deterministic multi-target compilation guarantees parity across PPTX, PDF, and PNG."
footnote "Source: Bloomberg consensus multiples, SEC 10-K filings, and Meridian Advisory DCF model (Dec 2026)."
badge "ZERO OVERFLOW" tone=positive
divider
spacer size=10
```
- `toc` auto-discovers document pages, renders dotted editorial leaders, and emits real clickable PDF `/Link /Dest` internal page jumps.
- `link="https://..."` emits clickable PDF `/URI` annotations and OOXML `<a:hlinkClick>` external relationships.

---

## 5. Native Images, KPIs, 9 Chart Types & Commercial Widgets

### Native PNG & JPEG Images (Zero-Crate Pure-Rust Pipeline)
```kd
image "assets/architecture.png" caption="Production Topology" fit=contain radius=10 height=240 grow=1
```
- `fit`: `contain` (letterbox preserving aspect ratio, tight caption snapping) | `cover` (center-cropped rounded frame).
- Embedded natively across PPTX (`ppt/media/imageN.*` + `<p:pic>` with `<a:srcRect>`), PDF (`/XObject /Image` + alpha `/SMask`), and PNG (bilinear RGBA compositor with SDF rounded clip).

### KPI Cards & Metric Progress Bars
```kd
kpi "$48.2M" label="Annualized ARR" delta="+380% YoY" sub="Q4 2026" tone=positive spark=[8.4, 13.2, 19.8, 28.5, 38.4, 48.2]

progress title="Q4 2026 Operational OKRs" {
  bar "H200 Fleet Effective Utilization" value=81.4 max=100 display="81.4%" tone=positive
  bar "RDMA KV-Cache Prefix Hit Rate" value=93.2 max=100 display="93.2%" tone=accent
  bar "Sovereign Compliance Rollout" value=88 max=100 display="88%" tone=warning
}
```

### 9 Vector & Native OOXML Chart Types
Supported `chart <kind>`: `bar`, `hbar`, `stacked`, `line`, `area`, `pie`, `donut`, `waterfall`, `scatter`.

```kd
// McKinsey Financial Value Bridge (first & last bars anchor as Total/Base; intermediate bars float +/-)
chart waterfall title="Adjusted EBITDA Bridge ($M)" subtitle="FY25A -> FY26E" unit="M" height=240 grow=1 {
  labels: ["FY25 EBITDA", "Volume", "Pricing", "R&D OpEx", "FY26 EBITDA"]
  series "Bridge": [42, 28.5, 14.2, -11.7, 73]
}

// Multi-Dimensional Bubble / Scatter Frontier (points: [X, Y] or [X, Y, BubbleSize])
chart scatter title="Cost vs. P99 Throughput Frontier" subtitle="X: P99 TTFT (ms) · Y: Throughput (k tok/s)" height=240 grow=1 {
  series "Helios Fabric" color="#881337": [112, 182, 48]
  series "SGLang+IB" color="#0F2A4A": [248, 120, 26]
  series "vLLM Raw" color="#047857": [412, 94, 20]
}
```
- Pass `--native-charts` to `kerndeck build` (or `"native_charts": true` in MCP `render_document`) to emit native double-click-editable OOXML `<c:chartSpace>` charts for `bar`, `hbar`, `stacked`, `line`, `area`, `pie`, and `donut`!

### Tables, Comparison Matrices, Timelines, Flows & Multi-Language Code
```kd
table title="Five-Year Financial Model ($M)" highlight_col=3 compact=true {
  headers: ["Metric", "FY25A", "FY26A", "FY27E", "FY28E"]
  row: ["Ending ARR", "$20.2", "$48.2", "$115.0", "$238.0"]
  row: ["Gross Margin", "71.2%", "78.4%", "82.0%", "84.5%"]
}

code lang="sql" title="cohort_retention.sql" size=9.2 """
-- Enterprise net dollar retention rollup
SELECT cohort_qtr, ROUND(SUM(arr_now) / SUM(arr_base) * 100, 1) AS ndr_pct
FROM enterprise_arr WHERE arr_base >= 250000 GROUP BY 1;
"""
```
- Multi-language syntax highlighter covers **Rust**, **Python**, **TypeScript/JS**, **Go**, and **SQL** (`--` comments, single/double strings, keywords, types, numbers).

---

## 6. CLI Command Reference

| Command | Purpose |
| :--- | :--- |
| `kerndeck build <in.kd> [-o DIR] [-f pptx,pdf,png] [-s 2.0] [--autofix] [--native-charts] [--json]` | Compile `.kd` into one or all three targets |
| `kerndeck eval <in.kd> [--autofix] [--write fixed.kd] [--json]` | Run layout, WCAG QA & whitespace telemetry (`exit 0` iff `0` defects) |
| `kerndeck diff <old.kd> <new.kd> [--json] [--strict]` | Compare page deltas, QA defects, whitespace & geometric shifts |
| `kerndeck inspect <file.pptx\|file.pdf> [--json]` | Validate OOXML OPC/charts/media/XML or PDF 1.7 xref/font structure |
| `kerndeck init <deck\|report\|keynote\|strategy> [out.kd]` | Scaffold a clean, zero-defect commercial starter `.kd` file |
| `kerndeck fmt <in.kd> [--write\|--check]` | Canonically format `.kd` source or verify formatting in CI |
| `kerndeck watch <in.kd> [-o DIR] [-f pptx,pdf,png] [--interval-ms 250]` | Zero-dependency live-reload rebuild watcher |
| `kerndeck spec` | Print `< 1,000`-token AI DSL specification |
| `kerndeck themes [--json]` | List all 7 built-in themes with palette metadata |
| `kerndeck mcp` | Run slim 5-tool MCP JSON-RPC 2.0 stdio server |

---

## 7. Slim 5-Tool MCP Server Protocol

KernDeck communicates over newline-delimited JSON-RPC 2.0 (`stdin`/`stdout`). Exposed tools:

1. **`get_dsl_spec`** — Returns the `< 1,000`-token `.kd` syntax specification.
2. **`list_themes`** — Returns all 7 themes with dark/light flags and hex color tokens.
3. **`eval_layout`** (`{ "source": "..." }`) — Parses, lays out, and returns structured defect telemetry, QA score (`0..100`), and per-page `composition` whitespace/word-count analytics.
4. **`autofix_document`** (`{ "source": "..." }`) — Runs iterative `--autofix` and returns `fixed_source` + final `0`-defect QA report.
5. **`render_document`** (`{ "source": "...", "out_dir": "...", "stem": "...", "formats": ["pptx","pdf","png"], "scale": 2.0, "autofix": true, "native_charts": false }`) — Compiles directly to disk and returns output file paths, byte sizes, and QA metrics.
