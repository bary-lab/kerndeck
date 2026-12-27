# KernDeck

[![CI](https://github.com/bary-lab/kerndeck/actions/workflows/ci.yml/badge.svg)](https://github.com/bary-lab/kerndeck/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/bary-lab/kerndeck)](https://github.com/bary-lab/kerndeck/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**A sub-1 MB, pure-Rust, AI-native commercial presentation (`.pptx`) and research report (`.pdf`) typesetting engine.**

[English](README.md) · [简体中文](README_ZH.md) · [DSL Reference](DSL_REFERENCE.md) · [A/B Benchmark](BENCHMARK_REPORT.md) · [50-Prompt Commercial Suite](GENERAL_BENCHMARK_REPORT.md) · [Competitor Analysis](COMPETITOR_ANALYSIS.md) · [Iteration Log](ITERATION_LOG.md)

---

> **End AI slide text overflow, overlapping shapes, and 400 MB+ Chromium / LibreOffice export pipelines forever.**
>
> Write **standard Markdown (`.md`)** (with GFM tables, CSV charts & LaTeX math) **or** KernDeck's compact `< 1,000`-token `.kd` DSL — even inherit any existing **corporate `.pptx` brand template** (`--brand corp.pptx`) or reverse-import existing `.pptx` decks (`import-pptx`) — and compile deterministically via **real TrueType glyph metrics** into **5 native targets**:
> 1. **Native Editable `.pptx` (ISO/IEC 29500 OOXML)** — editable text runs (`<a:latin>` + `<a:ea>` CJK), native `<a:tbl>` tables, `--native-charts` DrawingML `<c:chartSpace>` backed by **real embedded Excel `.xlsx` workbooks** (`Edit Data in Excel`), editable Mermaid flowchart shapes, deduplicated PNG/JPEG `<p:pic>` images, dynamically synced `theme1.xml`, hyperlinks, transitions & speaker notes.
> 2. **Print-Grade Vector `.pdf` (PDF 1.7 + A4 `--handout`)** — pure-Rust subsetted TrueType `CIDFontType2` + `ToUnicode` CMap (`< 200 KB` bilingual CJK+Latin), portrait A4 Form XObject speaker-notes handout PDF, native JPEG/PNG `/XObject` + `/SMask`, clickable `/Link` TOC & URLs, shadings, bookmarks & `/Info` metadata.
> 3. **Standalone Interactive HTML5 Deck (`-f html`)** — zero-CDN single-file offline Reveal-style vector SVG presentation with keyboard/touch nav, Presenter Speaker-Notes mode (`S` + live timer + next slide), Slide Overview Grid (`G`), Laser Pointer (`L`), Fullscreen (`F`) & CSS transitions.
> 4. **Multi-Core Parallel `.png` Review Renders** — work-stealing SDF + TTF rasterizer (12× 1080p slides + `.pptx` + `.pdf` in **161 ms** — **3.5× faster than Chrome Headless producing `.pdf` alone**).
> 5. **Lossless Vector `.svg`, Parallel `mailmerge` & Browser Live Studio** — `kerndeck build -f svg`, multi-core CSV/JSON `kerndeck mailmerge` batch automation, zero-dependency `kerndeck serve` web IDE, `kerndeck-wasm` & **Python / Node.js SDKs**!

![KernDeck 7 Built-In Consulting, Financial, and Keynote Themes](assets/themes_gallery.png)

---

## Why KernDeck? (Measured Same-Machine Results — Apple M5, macOS 26.3.1)

![KernDeck Same-Machine A/B Benchmark](assets/benchmark_comparison.png)

| Dimension | **KernDeck (`release-lite`)** | `python-pptx 1.0.2` | `ReportLab 5.2.0` | `Chrome 159 Headless` |
| :--- | :--- | :--- | :--- | :--- |
| **Single Binary / Runtime Footprint** | **0.80 MB** full (**0.75 MB** lite) | 90.9 MB (114×) | 74.7 MB (94×) | 1,504.4 MB (1,888×) |
| **External Dependencies** | **0** (only 2 Rust crates: `ttf-parser`, `miniz_oxide`) | Python + lxml + Pillow | Python + Pillow | Full Chromium / Blink |
| **CLI Cold Start (15-run median)** | **1.72 ms** | 64.1 ms (37×) | 36.4 ms (21×) | 512.8 ms (298×) |
| **12-Page Pitch Deck (`.pptx` + `.pdf`)** | **28.9 ms** `.pptx` · **31.3 ms** `.pdf` · **38.4 ms** **both** | 94.7 ms (`.pptx` only) | N/A | 568.0 ms (`.pdf` only) |
| **12-Page Pitch Deck (All-3 incl. 12× 1080p PNG)** | **160.7 ms** (`.pptx` + `.pdf` + 12× PNG) | N/A | N/A | N/A |
| **6-Page A4 Research Report** | **32.3 ms** `.pdf` · **35.5 ms** **`.pptx + .pdf`** | N/A | 188.3 ms (`.pdf` only) | 594.7 ms (`.pdf` only) |
| **12-Case AI Chaos Zero-Defect Rate** | **12 / 12 (100.0%)** in 3.3–16.8 ms | **0 / 12 (0.0%)** | N/A | **0 / 12 (0.0%)** |
| **50-Prompt General-Domain Suite (10 Categories)** | **50 / 50 (100.0%)** · **12.7 ms** median · **20 live `.xlsx` charts** · **3.92× fewer tokens** | — | — | — |

Full reproducible suites: [`BENCHMARK_REPORT.md`](BENCHMARK_REPORT.md) · [`GENERAL_BENCHMARK_REPORT.md`](GENERAL_BENCHMARK_REPORT.md).

![KernDeck 50-Prompt General-Domain Commercial Benchmark](assets/general_domain_benchmark.png)

---

## Killer Feature: Deterministic `eval --autofix` & Aesthetic Telemetry

Unlike `python-pptx` (blind coordinate placement) or HTML-to-PDF (silent `overflow: hidden` clipping), KernDeck evaluates every semantic box against **exact TrueType glyph bounding boxes**, **WCAG 2.1 AA luminance ratios**, and **48×27 visual whitespace occupancy telemetry**:

- **`text_overflow`** — detects text exceeding its allocated container horizontally or vertically.
- **`element_overlap`** — detects sibling bounding-box collisions across columns, cards, headers, charts, and callouts.
- **`margin_violation`** — prevents content from breaching safe margins or colliding with the footer/page-number band.
- **`font_too_small`** — enforces boardroom readability floors (`>= 10.0pt` body on decks, `>= 8.5pt` on A4 reports).
- **`wcag_contrast`** — enforces exact WCAG 2.1 AA contrast (`>= 4.5:1` body, `>= 3.0:1` large/bold) with automatic polarity repair.
- **`composition`** — reports per-page `whitespace_pct`, bilingual `word_count`, `element_count`, `has_visual_anchor`, and layout density advice in `eval --json` and MCP `eval_layout`.

Running `--autofix` iteratively repairs WCAG contrast, enforces font floors, compacts spacing, and performs **weight-aware semantic slide splitting** (bullets, tables with repeated headers, card grids, progress trackers, code blocks, timelines, and long prose) until **`0` defects (100/100 score)** remain.

![KernDeck eval --autofix Before and After](assets/autofix_before_after.png)

---

## Commercial Showcase Outputs (11 Files · 55 Pages · All 0 Defects)

All commercial documents ship in [`examples/`](examples/) and pass `kerndeck eval` with **0 defects (100/100)**, strict OOXML OPC validation (`kerndeck inspect` / `kerndeck inspect-pptx`), and Poppler CJK+Latin PDF verification:

| Showcase | Source | Pages | Highlights | Theme |
| :--- | :--- | :-: | :--- | :--- |
| **1. AI Infrastructure Series B Pitch Deck (Bilingual EN/ZH)** | [`examples/01_ai_infra_pitch_deck.kd`](examples/01_ai_infra_pitch_deck.kd) | 12 | `54.4 KB` `.pptx` · `176.2 KB` `.pdf` · Sparkline KPIs, 7 charts, code, notes | `executive` |
| **2. Distributed AI Architecture & Financial Research Report (A4)** | [`examples/02_tech_financial_research_report.kd`](examples/02_tech_financial_research_report.kd) | 6 | `188.3 KB` `.pdf` · `35.8 KB` `.pptx` · Institutional footnotes, DCF matrix | `editorial` |
| **3. Minimalist Dark Hardware Launch Keynote (`NOVA-X1`)** | [`examples/03_dark_product_launch_keynote.kd`](examples/03_dark_product_launch_keynote.kd) | 8 | `31.9 KB` `.pptx` · `151.3 KB` `.pdf` · Radial glow dark hero, hardware matrix | `keynote-dark` |
| **4. Institutional Strategy & EBITDA Value Bridge Packet** | [`examples/06_consulting_strategy_bridge.kd`](examples/06_consulting_strategy_bridge.kd) | 8 | Clickable `toc`, `waterfall`, `scatter` bubble frontier, `progress`, `quote`, `image`, SQL+Rust `code`, `link` | `financial` |
| **5. Direct Markdown Pitch Deck (Zero DSL)** | [`examples/08_markdown_pitch.md`](examples/08_markdown_pitch.md) | 4 | Pure `.md` frontmatter, GFM table, CSV bar chart, LaTeX math (`$...$` / `$$...$$`), GitHub alerts | `executive` |
| **6. Mainstream Infographics, SVG & Hero Cover** | [`examples/09_infographics_svg_hero.kd`](examples/09_infographics_svg_hero.kd) | 4 | Full-bleed `bg_image` cover, `funnel`, `radar`, `gantt`, inline `svg` vector diagram, 18-icon pack | `executive` |
| **7. Developer Keynote: Mermaid Diagrams, Multi-Column & 8-Lang Code** | [`examples/10_dev_keynote_code.md`](examples/10_dev_keynote_code.md) | 5 | Native editable ` ```mermaid ` flowcharts (`<p:sp>` + connectors), `::: columns`, 8-lang code + focus bands, OOXML `<p:transition>` | `keynote-dark` |
| **8. Enterprise QBR Parallel Mail-Merge Template + CSV Dataset** | [`examples/11_qbr_mailmerge_template.kd`](examples/11_qbr_mailmerge_template.kd) + [`enterprise_qbr_accounts.csv`](examples/data/enterprise_qbr_accounts.csv) | 2 | Parallel multi-account `{{placeholder}}` CSV/JSON mail-merge -> `.pptx` + `.pdf` + interactive `-f html` player | `executive` |
| **9. Theme Showcases — Venture, Ivory & Swiss Bauhaus** | [`04_theme_venture.kd`](examples/04_theme_venture.kd), [`05_theme_ivory.kd`](examples/05_theme_ivory.kd), [`07_theme_swiss.kd`](examples/07_theme_swiss.kd) | 2+2+2 | Full 7-theme WCAG verification across PPTX + PDF + HTML5 + PNG + SVG | `venture`, `ivory`, `swiss` |

<table>
  <tr>
    <td width="50%"><img src="assets/showcase_dev_mermaid_p03.png" alt="Native Editable Mermaid Flowchart Architecture" /><br/><sub><b>Showcase 7 (p3):</b> Zero-Dep Native Editable <code>mermaid</code> Flowchart (Sugiyama + Subgraphs + Cycles, <code>keynote-dark</code>)</sub></td>
    <td width="50%"><img src="assets/showcase_dev_code_p02.png" alt="Developer Keynote Multi-Column Syntax-Highlighted Code" /><br/><sub><b>Showcase 7 (p2):</b> Multi-Column Markdown + Rust/Python Focus-Band Syntax Code (<code>keynote-dark</code>)</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/showcase_pitch_p01.png" alt="Bilingual Pitch Deck Cover" /><br/><sub><b>Showcase 1 (p1):</b> Bilingual Series B Cover (<code>executive</code>)</sub></td>
    <td width="50%"><img src="assets/showcase_pitch_p04.png" alt="Architecture Flow and Rust Code" /><br/><sub><b>Showcase 1 (p4):</b> Disaggregated Flow + Syntax-Highlighted Rust (<code>executive</code>)</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/showcase_strategy_p03.png" alt="EBITDA Waterfall Bridge and Peer Multiples" /><br/><sub><b>Showcase 4 (p3):</b> Adjusted EBITDA Waterfall Bridge + Multiples Table (<code>financial</code>)</sub></td>
    <td width="50%"><img src="assets/showcase_strategy_p04.png" alt="Bubble Efficiency Frontier and OKRs" /><br/><sub><b>Showcase 4 (p4):</b> Bubble Frontier + OKR Progress Bars + Pull-Quote (<code>financial</code>)</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/showcase_infographics_p02.png" alt="Conversion Funnel and 6-Axis Capability Radar" /><br/><sub><b>Showcase 6 (p2):</b> GTM Conversion Funnel + 6-Axis Capability Radar (<code>executive</code>)</sub></td>
    <td width="50%"><img src="assets/showcase_keynote_p02.png" alt="Dark Launch Keynote Hero" /><br/><sub><b>Showcase 3 (p2):</b> Radial-Glow Dark Keynote Hero (<code>keynote-dark</code>)</sub></td>
  </tr>
</table>

<p align="center">
  <img src="assets/showcase_mailmerge_html5_v65.png" alt="Parallel Data-Driven Mail-Merge and Standalone Interactive HTML5 Presentation Player" width="96%" /><br/>
  <sub><b>v6.5.0 Parallel Mail-Merge &amp; 5th Native Target (<code>-f html</code>):</b> Batch-compile personalized enterprise QBR decks from CSV/JSON across all CPU cores (<code>4/4</code> zero-defect in ~100 ms) into <code>.pptx</code>, <code>.pdf</code>, and zero-CDN offline interactive HTML5 decks with Presenter Notes (<code>S</code>), Overview Grid (<code>G</code>), Laser Pointer (<code>L</code>) &amp; CSS transitions.</sub>
</p>

<p align="center">
  <img src="assets/showcase_import_restyle_v64.png" alt="Corporate PPTX Reverse-Import, Theme Restyle, and A4 Speaker-Notes Handout PDF" width="96%" /><br/>
  <sub><b>v6.4.0 Round-Trip &amp; Presenter Handout Pipeline:</b> Reverse-import any corporate <code>.pptx</code> via <code>kerndeck import-pptx --theme keynote-dark</code> (0 defects) and export print-grade portrait A4 Speaker-Notes Handout PDFs via <code>--handout</code>.</sub>
</p>

<p align="center">
  <img src="assets/showcase_report_p05.png" alt="A4 Equity Research Financial Model" width="58%" /><br/>
  <sub><b>Showcase 2 (p5):</b> Institutional A4 Equity Research Financial Model, DCF Matrix & Source Footnote (<code>editorial</code> serif CJK+Latin)</sub>
</p>

---

## Quick Start

### 1. One-Command Verified Install (macOS / Linux / Windows)
Install the latest SHA-256 verified prebuilt binary from [GitHub Releases](https://github.com/bary-lab/kerndeck/releases) in one line (`~/.local/bin` by default; override via `KERNDECK_INSTALL_DIR` or `KERNDECK_VERSION`):

```bash
# macOS (Apple Silicon arm64) & Linux (x86_64) — auto-detects OS/arch & verifies SHA256SUMS.txt
curl -fsSL https://raw.githubusercontent.com/bary-lab/kerndeck/main/install.sh | sh
```

```powershell
# Windows (x86_64 PowerShell) — downloads .zip, verifies SHA-256 & installs to %USERPROFILE%\.local\bin
irm https://raw.githubusercontent.com/bary-lab/kerndeck/main/install.ps1 | iex
```

Or build from source with Cargo:
```bash
# Full tier (1.04 MB / 1,060 KB): All 5 targets (PPTX + PDF/Handout + HTML5 + SVG + PNG) + Mail-Merge + import-pptx + Mermaid + Studio + MCP
cargo build --profile release-lite -p kerndeck-cli

# Lite tier (0.99 MB / 1,011 KB): PPTX + PDF/Handout + HTML5 + SVG + Mail-Merge + import-pptx + Mermaid + MCP (no PNG)
cargo build --profile release-lite -p kerndeck-cli --no-default-features
```

### 2. Author, Build, Audit, Diff, Watch, and Inspect
```bash
# Scaffold a production-ready starter deck (deck | report | keynote | strategy)
./target/release-lite/kerndeck init strategy my_board_deck.kd

# Compile standard Markdown (.md) or .kd to all 5 native targets (PPTX + PDF + Interactive HTML5 + PNG + SVG)
./target/release-lite/kerndeck build examples/10_dev_keynote_code.md -o out/dev_keynote -f pptx,pdf,html,png,svg

# Parallel data-driven Mail-Merge from CSV or JSON (auto-autofix + 100% zero-defect across CPU cores)
./target/release-lite/kerndeck mailmerge examples/11_qbr_mailmerge_template.kd \
  --data examples/data/enterprise_qbr_accounts.csv -o out/qbr -f pptx,pdf,html --name-col account_name

# Reverse-import ANY corporate .pptx into editable .kd or .md, restyle & re-export!
./target/release-lite/kerndeck import-pptx company_deck.pptx -o restyled.kd --theme keynote-dark
./target/release-lite/kerndeck import-pptx company_deck.pptx -o restyled.md --format md

# Export print-grade portrait A4 Speaker-Notes Handout PDF (<stem>_handout.pdf)
./target/release-lite/kerndeck build examples/01_ai_infra_pitch_deck.kd -o out/handout -f pdf --handout

# Extract corporate brand colors/fonts/logo from any existing .pptx and re-skin live!
./target/release-lite/kerndeck theme import company_template.pptx -o brand.kdtheme
./target/release-lite/kerndeck build examples/01_ai_infra_pitch_deck.kd --brand company_template.pptx -o out/branded

# Export PPTX with native Excel-backed (<c:chartSpace> + embedded .xlsx) charts
./target/release-lite/kerndeck build examples/01_ai_infra_pitch_deck.kd -o out/pitch -f pptx --native-charts

# Launch zero-dependency Typst-style Browser Live Studio (live SVG preview + 1-click export)
./target/release-lite/kerndeck serve examples/08_markdown_pitch.md --port 4173

# Python & Node.js / TypeScript Drop-In SDKs (3 lines to replace python-pptx / PptxGenJS)
# Python: bindings/python/kerndeck/   |   Node/TS: bindings/node/   |   WASM: crates/kerndeck-wasm/

# Audit layout + aesthetic composition telemetry (overflow, overlap, margins, fonts, WCAG, whitespace)
./target/release-lite/kerndeck eval examples/06_consulting_strategy_bridge.kd --json

# Auto-repair any chaotic AI draft until 0 defects remain
./target/release-lite/kerndeck eval benchmarks/chaos_demo.kd --autofix --write fixed.kd

# Compare two .kd revisions for QA regressions, whitespace deltas, and bounding-box shifts
./target/release-lite/kerndeck diff old.kd new.kd --strict

# Canonical formatting & sub-40ms live-reload authoring watcher
./target/release-lite/kerndeck fmt my_board_deck.kd --write
./target/release-lite/kerndeck watch my_board_deck.kd -o out/live -f png

# Validate generated OOXML .pptx / PDF 1.7 or deep-audit any third-party corporate .pptx
./target/release-lite/kerndeck inspect out/pitch/01_ai_infra_pitch_deck.pptx
./target/release-lite/kerndeck inspect-pptx out/pitch/01_ai_infra_pitch_deck.pptx --json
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
Verifies: `RUSTFLAGS="-D warnings" cargo test --workspace` (83 unit, standalone interactive HTML5 deck, parallel CSV/JSON mail-merge, corporate `.pptx` reverse-import round-trip, portrait A4 Speaker-Notes Handout PDF, Mermaid diagram, OOXML transitions, `inspect-pptx`, 8-lang syntax highlighting, multi-column Markdown, OOXML, native-charts, Poppler PDF, 40/100/200-slide stress, adversarial chaos, headless fontless portability, and MCP E2E tests), `clippy --all-targets -D warnings`, LITE `<= 1.2 MB`, FULL `<= 2.5 MB`, cold start `< 20 ms`, `sh -n install.sh`, `init` + `fmt --check`, `import-pptx` + `--handout` + `-f html` + `mailmerge`, 0-defect `eval` across all 11 showcases (55 pages), plus Python and Node.js SDK E2E suites.

---

## Architecture (11-Crate Pure-Rust Workspace)

```text
  .kd DSL Source ──▶ kerndeck-dsl (hand-written parser + canonical formatter + <1k-token spec)
                           │
                           ▼
                    kerndeck-layout ◀── kerndeck-font (lazy system TTF/TTC, CJK kinsoku,
                    (Flexbox, Grid,                    optical balancing, non-breaking units,
                     7 Themes, 9 Charts,               kerning cache, pure-Rust TTF subsetter)
                     TOC, Images, Widgets)
                           │
                           ▼
                    Unified DisplayList (`Scene` + `SemanticBox` + `NativeChart` + `PageAnnotation`)
                     ├──▶ kerndeck-eval   (collision/overflow/WCAG + whitespace telemetry + --autofix)
                     ├──▶ kerndeck-pptx   (OOXML <a:tbl>/<c:chartSpace>/<p:pic>/theme1.xml + verifier)
                     ├──▶ kerndeck-pdf    (PDF 1.7 CIDFontType2 + ToUnicode + /Link + /XObject + verifier)
                     └──▶ kerndeck-png    (multi-core parallel SDF + TTF rasterizer + RGB8/RGBA8 PNG)
                           │
                     kerndeck-cli & kerndeck-mcp (single 0.80 MB binary)
```

| Crate | Role | External Deps |
| :--- | :--- | :--- |
| `kerndeck-core` | RGBA & WCAG 2.1 math, `Scene`/`NativeChart`, pure-Rust PNG/JPEG decoder, JSON, CRC32, Deflate/Zlib, XML validator | `miniz_oxide` |
| `kerndeck-font` | Lazy macOS/Linux/Win/headless TTF/TTC loader, CJK kinsoku, optical headline balancing, `**bold**`/`*italic*`/`` `code` ``, TTF subsetter | `ttf-parser` |
| `kerndeck-dsl` | Recursive-descent `.kd` parser, AST, canonical serializer (`fmt` & `--autofix`), `< 1,000`-token spec | — |
| `kerndeck-layout` | Two-pass Flexbox/Grid engine, auto-paginated reports, 7 WCAG themes, 9 chart types, TOC/quote/progress/image/code widgets | — |
| `kerndeck-eval` | Geometric/typographic/WCAG detector, 48×27 composition telemetry, iterative weight-aware `--autofix` solver | — |
| `kerndeck-pptx` | Native ISO/IEC 29500 OOXML compiler (`<a:tbl>`, `<c:chartSpace>`, `<p:grpSp>`, `<p:pic>`, dynamic `theme1.xml`, links, notes) + OPC verifier | — |
| `kerndeck-pdf` | Vector PDF 1.7 compiler (subsetted `CIDFontType2`, `ToUnicode`, clickable `/Link` TOC/URI, JPEG/PNG `/XObject`, `/Outlines`, `/Info`) + verifier | — |
| `kerndeck-png` | Multi-core `std::thread::scope` work-stealing SDF + TTF scanline rasterizer + adaptive RGB8/RGBA8 PNG encoder | — |
| `kerndeck-mcp` | Slim 5-tool MCP JSON-RPC 2.0 stdio server (`native_charts`, `autofix`, composition telemetry) | — |
| `kerndeck-cli` | Single binary (`build`, `mailmerge`, `eval`, `diff`, `inspect`, `inspect-pptx`, `import-pptx`, `init`, `fmt`, `watch`, `serve`, `spec`, `themes`, `theme import`, `mcp`) | — |
| `kerndeck-wasm` | Zero-filesystem in-memory SVG/autofix/PPTX library crate targeting browser & embedded WASM runtimes | — |
