# KernDeck

**A sub-1 MB, pure-Rust, AI-native commercial presentation (`.pptx`) and research report (`.pdf`) typesetting engine.**

[English](README.md) · [简体中文](README_ZH.md) · [DSL Reference](DSL_REFERENCE.md) · [A/B Benchmark Report](BENCHMARK_REPORT.md) · [Competitor Analysis](COMPETITOR_ANALYSIS.md) · [Iteration Log](ITERATION_LOG.md)

---

> **End AI slide text overflow, overlapping shapes, and 400 MB+ Chromium / LibreOffice export pipelines forever.**
>
> One compact declarative `.kd` script (< 1,000-token spec) compiles deterministically via **real TrueType glyph metrics** into:
> 1. **Native Editable `.pptx` (ISO/IEC 29500 OOXML)** — editable text runs (`<a:latin>` + `<a:ea>` CJK), native `<a:tbl>` tables, grouped `<p:grpSp>` charts/diagrams, and speaker notes compatible with PowerPoint, Keynote, and WPS.
> 2. **Print-Grade Vector `.pdf` (PDF 1.7)** — embedded densely subsetted TrueType `CIDFontType2` + `ToUnicode` CMap (< 200 KB even with bilingual CJK+Latin text), axial/radial shadings, and `/Outlines` bookmarks.
> 3. **High-DPI `.png` Review Renders** — built-in pure-Rust analytical anti-aliased SDF + TTF glyph rasterizer with 99.9%+ pixel parity against Poppler PDF renders.

![KernDeck 5 Built-In Consulting and Keynote Themes](assets/themes_gallery.png)

---

## Why KernDeck? (Measured Same-Machine Results — Apple M5, macOS 26.3.1)

![KernDeck Same-Machine A/B Benchmark](assets/benchmark_comparison.png)

| Dimension | **KernDeck (`release-lite`)** | `python-pptx 1.0.2` | `ReportLab 5.2.0` | `Chrome 159 Headless` |
| :--- | :--- | :--- | :--- | :--- |
| **Single Binary / Runtime Footprint** | **0.70 MB** full (**0.67 MB** lite) | 92.8 MB (132×) | 76.0 MB (108×) | 1,504.4 MB (2,146×) |
| **External Dependencies** | **0** (only 2 Rust crates: `ttf-parser`, `miniz_oxide`) | Python + lxml + Pillow | Python + Pillow | Full Chromium / Blink |
| **CLI Cold Start (median)** | **1.83–4.36 ms** | 127.1 ms | 110.1 ms | 734.7 ms (blank PDF) |
| **12-Page Bilingual Pitch Deck** | **32.2 ms** `.pptx` · **38.3 ms** `.pdf` · **47.2 ms** **both** | 139.9 ms (`.pptx` only) | N/A | 714.5 ms (`.pdf` only) |
| **6-Page A4 Research Report** | **38.5 ms** `.pdf` · **46.4 ms** **`.pptx + .pdf`** | N/A | 246.1 ms (`.pdf` only) | 716.5 ms (`.pdf` only) |
| **10-Case AI Chaos Zero-Defect Rate** | **10 / 10 (100.0%)** in 4.3–19.4 ms | **0 / 10 (0.0%)** | N/A | **0 / 10 (0.0%)** |

Full reproducible methodology & raw JSON: [`BENCHMARK_REPORT.md`](BENCHMARK_REPORT.md) · [`benchmarks/run_ab_benchmark.py`](benchmarks/run_ab_benchmark.py).

---

## Killer Feature: Deterministic `eval --autofix` (Zero-Overflow Guarantee)

Unlike `python-pptx` (blind coordinate placement) or HTML-to-PDF (silent `overflow: hidden` clipping), KernDeck evaluates every rendered semantic box against **exact TrueType glyph bounding boxes** and **WCAG 2.1 AA luminance ratios**:

- **`text_overflow`** — detects text exceeding its allocated container horizontally or vertically.
- **`element_overlap`** — detects sibling bounding-box collisions across columns, cards, headers, and callouts.
- **`margin_violation`** — prevents content from breaching safe margins or colliding with the footer/page-number band.
- **`font_too_small`** — enforces boardroom readability floors (`>= 10.0pt` body on decks, `>= 8.5pt` on A4 reports).
- **`wcag_contrast`** — enforces exact WCAG 2.1 AA contrast (`>= 4.5:1` body, `>= 3.0:1` large/bold) with crisp polarity flips on luminous accents.

Running `--autofix` iteratively repairs WCAG contrast, enforces font floors, compacts spacing, and performs **weight-aware semantic slide splitting** (splitting oversized bullet lists, tables with repeated headers, card grids, code blocks, timelines, and long prose) until **`0` defects (100/100 score)** remain.

![KernDeck eval --autofix Before and After](assets/autofix_before_after.png)

---

## Commercial Showcase Outputs

All three flagship commercial documents ship in [`examples/`](examples/) and pass `kerndeck eval` with **0 defects (100/100)**, strict OOXML validation (`kerndeck inspect`), and Poppler CJK+Latin PDF verification:

| Showcase | Source | Pages | Formats & Sizes | Theme |
| :--- | :--- | :-: | :--- | :--- |
| **1. AI Infrastructure Series B Pitch Deck (Bilingual EN/ZH)** | [`examples/01_ai_infra_pitch_deck.kd`](examples/01_ai_infra_pitch_deck.kd) | 12 | `53.8 KB` `.pptx` · `175.0 KB` `.pdf` · 12× 1080p PNG | `executive` |
| **2. Distributed AI Architecture & Financial Research Report (A4)** | [`examples/02_tech_financial_research_report.kd`](examples/02_tech_financial_research_report.kd) | 6 | `176.3 KB` `.pdf` · `34.9 KB` `.pptx` · 6× High-DPI PNG | `editorial` |
| **3. Minimalist Dark Hardware Launch Keynote (`NOVA-X1`)** | [`examples/03_dark_product_launch_keynote.kd`](examples/03_dark_product_launch_keynote.kd) | 8 | `31.4 KB` `.pptx` · `151.2 KB` `.pdf` · 8× 1080p PNG | `keynote-dark` |
| **4. Theme Gallery — Venture & Ivory** | [`examples/04_theme_venture.kd`](examples/04_theme_venture.kd), [`examples/05_theme_ivory.kd`](examples/05_theme_ivory.kd) | 2 + 2 | Native `.pptx` + `.pdf` + `.png` | `venture`, `ivory` |

<table>
  <tr>
    <td width="50%"><img src="assets/showcase_pitch_p01.png" alt="Bilingual Pitch Deck Cover" /><br/><sub><b>Showcase 1 (p1):</b> Bilingual Series B Cover (<code>executive</code>)</sub></td>
    <td width="50%"><img src="assets/showcase_pitch_p06.png" alt="Pitch Deck Traction KPIs and Chart" /><br/><sub><b>Showcase 1 (p6):</b> Sparkline KPIs + Area/Line Chart (<code>executive</code>)</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/showcase_keynote_p02.png" alt="Dark Launch Keynote Hero" /><br/><sub><b>Showcase 3 (p2):</b> Radial-Glow Dark Keynote Hero (<code>keynote-dark</code>)</sub></td>
    <td width="50%"><img src="assets/showcase_keynote_p07.png" alt="Dark Keynote Matrix and Timeline" /><br/><sub><b>Showcase 3 (p7):</b> Hardware Matrix + Launch Timeline (<code>keynote-dark</code>)</sub></td>
  </tr>
</table>

<p align="center">
  <img src="assets/showcase_report_p05.png" alt="A4 Equity Research Financial Model" width="58%" /><br/>
  <sub><b>Showcase 2 (p5):</b> Institutional A4 Equity Research Financial Model & DCF Matrix (<code>editorial</code> serif CJK+Latin)</sub>
</p>

---

## Quick Start

### 1. Build Ultra-Compact Release Binaries
```bash
# Full tier (0.70 MB): PPTX + Vector PDF + Native PNG + Eval/Autofix + Inspect + MCP
cargo build --profile release-lite -p kerndeck-cli

# Lite tier (0.67 MB): PPTX + Vector PDF + Eval/Autofix + Inspect + MCP (no PNG rasterizer)
cargo build --profile release-lite -p kerndeck-cli --no-default-features
```

### 2. Build, Audit, Autofix, and Inspect Documents
```bash
# Compile one .kd source into editable .pptx, vector .pdf, and 1920x1080 .png slides
./target/release-lite/kerndeck build examples/01_ai_infra_pitch_deck.kd -o out/pitch -s 2.0

# Audit layout for overflow, overlap, margin breaches, font floors, and WCAG contrast
./target/release-lite/kerndeck eval benchmarks/chaos_demo.kd

# Auto-repair any chaotic AI draft until 0 defects remain, writing clean .kd back
./target/release-lite/kerndeck eval benchmarks/chaos_demo.kd --autofix --write fixed.kd

# Build with inline --autofix safety gate enabled
./target/release-lite/kerndeck build benchmarks/chaos_demo.kd --autofix -o out/fixed

# Validate generated OOXML .pptx or PDF 1.7 compliance directly from the CLI
./target/release-lite/kerndeck inspect out/pitch/01_ai_infra_pitch_deck.pptx
./target/release-lite/kerndeck inspect out/pitch/01_ai_infra_pitch_deck.pdf
```

### 3. AI Agent Integration via Slim 5-Tool MCP Server
KernDeck ships a zero-dependency **MCP stdio JSON-RPC 2.0 server** exposing exactly **5 slim tools** (`get_dsl_spec`, `list_themes`, `eval_layout`, `autofix_document`, `render_document`):

```json
{
  "mcpServers": {
    "kerndeck": {
      "command": "/path/to/kerndeck/target/release-lite/kerndeck",
      "args": ["mcp"]
    }
  }
}
```

### 4. Run All Release Verification Gates
```bash
./scripts/check_release_gates.sh
```
Verifies: `RUSTFLAGS="-D warnings" cargo test --workspace` (34 unit, OOXML, Poppler PDF, 100-slide stress, chaos, and MCP E2E tests), `clippy --all-targets -D warnings`, LITE `<= 1.2 MB`, FULL `<= 2.5 MB`, cold start `< 20 ms`, and 0-defect `eval` across all examples.

---

## Architecture (10-Crate Pure-Rust Workspace)

```text
  .kd DSL Source ──▶ kerndeck-dsl (hand-written parser + serializer + <1k-token spec)
                           │
                           ▼
                    kerndeck-layout ◀── kerndeck-font (lazy system TTF/TTC, CJK kinsoku,
                    (Flexbox, Grid,                    kerning cache, pure-Rust TTF subsetter)
                     5 Themes, 7 Charts,
                     Commercial Widgets)
                           │
                           ▼
                    Unified DisplayList (`Scene` + `SemanticBox` geometry)
                     ├──▶ kerndeck-eval   (exact collision/overflow/WCAG audit + --autofix)
                     ├──▶ kerndeck-pptx   (native ISO/IEC 29500 OOXML + PKZIP + validator)
                     ├──▶ kerndeck-pdf    (PDF 1.7 vector + CIDFontType2 + ToUnicode + validator)
                     └──▶ kerndeck-png    (analytical AA SDF + TTF scanline rasterizer + PNG)
                           │
                     kerndeck-cli & kerndeck-mcp (single 0.70 MB binary)
```

| Crate | Role | External Deps |
| :--- | :--- | :--- |
| `kerndeck-core` | RGBA & WCAG 2.1 math, `Rect`/`Scene` DisplayList, JSON codec, CRC32, Deflate/Zlib, XML validator | `miniz_oxide` |
| `kerndeck-font` | Lazy macOS/Linux/Win TTF/TTC loader, CJK kinsoku wrapper, inline `**bold**`/`` `code` ``, TrueType subsetter | `ttf-parser` |
| `kerndeck-dsl` | Recursive-descent `.kd` parser, AST, deterministic serializer (for `--autofix` rewrite), `< 1,000`-token spec | — |
| `kerndeck-layout` | Two-pass Flexbox/Grid engine, auto-paginated reports, 5 themes, 7 vector charts, commercial widgets | — |
| `kerndeck-eval` | Geometric/typographic/WCAG detector + iterative weight-aware `--autofix` solver | — |
| `kerndeck-pptx` | Native OOXML `.pptx` compiler (`<a:tbl>`, `<p:grpSp>`, `<a:ea>` CJK, speaker notes) + OPC verifier | — |
| `kerndeck-pdf` | Vector PDF 1.7 compiler (subsetted `CIDFontType2`, `Identity-H`, `ToUnicode`, `/Shading`, `/Outlines`) + verifier | — |
| `kerndeck-png` | Pure-Rust analytical AA rounded-rect SDF, Gaussian shadows, scanline TTF rasterizer, PNG encoder | — |
| `kerndeck-mcp` | Slim 5-tool MCP JSON-RPC 2.0 stdio server | — |
| `kerndeck-cli` | Single binary (`build`, `eval`, `inspect`, `spec`, `themes`, `mcp`) with `full` & `lite` Cargo features | — |
