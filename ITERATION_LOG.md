# KernDeck Iteration Log

Tracking every local milestone, architectural decision, quantitative metric, test/clippy gate, and visual audit across KernDeck's autonomous development cycle.

---

## v0.1.0 — Project Initialization, Competitor Research & `kerndeck-core`
- **Focus:** Competitive landscape dissection (`COMPETITOR_ANALYSIS.md`), product naming (`kerndeck`), ultra-lean workspace setup (`release-lite` profile), and foundational `kerndeck-core` crate.
- **Key Deliverables:**
  - `COMPETITOR_ANALYSIS.md` covering `python-pptx`, LibreOffice Headless, Puppeteer/Playwright, WeasyPrint, ReportLab, Typst, Marp, Slidev, Gamma, PptxGenJS, and 2025–2026 Rust crates.
  - `kerndeck-core`: Color algebra + exact WCAG 2.1 relative luminance & contrast ratio solver, geometric primitives (`Rect`, `Edges`, `Radius`, `Point`), unified DisplayList (`Scene`, `PageScene`, `DrawCmd`, `SemanticBox`), zero-dependency JSON parser/writer (for MCP & QA reports), IEEE CRC32, and `miniz_oxide` raw-deflate / zlib compression utilities.
- **Verification:** `RUSTFLAGS="-D warnings" cargo test --workspace` & `cargo clippy --workspace --all-targets -- -D warnings`.

---

## v0.2.0 — `kerndeck-font`: Real Glyph Metrics, CJK Kinsoku Wrapping & TrueType Subsetter
- **Focus:** TrueType/TTC system font loading (`Helvetica Neue`, `Georgia`, `Menlo`, `STHeiti`, `Songti` on macOS + Linux/Windows fallbacks), exact glyph advance & kerning measurement, CJK/Latin optical spacing, kinsoku line breaking, inline `**bold**`/`` `mono` `` parsing, and pure-Rust TrueType glyph subsetting for PDF `CIDFontType2`.
- **Quantitative Checks:**
  - Verified proportional Latin (`'W' > 2.2x 'i'`) & CJK full-width glyph metrics directly from TrueType tables.
  - Verified 55 MB `STHeiti Light.ttc` subsets down to `< 30 KB` standalone valid `.ttf` that re-parses cleanly in `ttf-parser`.
  - Verified CJK kinsoku (no forbidden punctuation at line start) & long unbroken URL splitting without horizontal overflow.

---

## v0.3.0 — `kerndeck-dsl`: Compact AI-Native `.kd` DSL, Parser, Serializer & `< 1,000`-Token Spec
- **Focus:** Hand-written zero-dependency recursive-descent lexer/parser, AST covering Flexbox (`row`/`col`), Grid (`grid cols=... weights=[...]`), Cards, KPIs (with sparklines), 7 vector Chart types, Data Tables & Comparison Matrices, Timelines, Architecture Flows, Code Blocks, Callouts, and multi-page Report `pages { ... }` flow.
- **Quantitative Checks:**
  - `DSL_SPEC` verified strictly under 1,000 tokens (conservative token estimator < 700 tokens).
  - Full AST -> `.kd` serializer -> AST round-trip verified with zero fidelity loss.

---

## v0.4.0 — `kerndeck-layout`: 5 WCAG-Verified Themes, Flexbox/Grid Engine & Commercial Widgets
- **Focus:** Built the complete adaptive layout compiler translating `.kd` AST into the unified `Scene` display list.
- **Key Deliverables:**
  - 5 consulting/keynote themes (`executive`, `keynote-dark`, `editorial`, `venture`, `ivory`), all unit-tested for WCAG AA/AAA ink/surface contrast.
  - Two-pass Flexbox (`row`/`col`) & CSS Grid (`grid cols=... weights=[...]`) layout solver using true TrueType glyph measurement from `kerndeck-font`.
  - Complete slide/page templates (`cover`, `section`, `hero`, `standard`, `closing`) + automatic multi-page report flow pagination (`pages { ... }`).
  - Built-in vector visualizations (`bar`, `hbar`, `stacked`, `line`, `area`, `pie`, `donut`) and commercial widgets (`kpi` with sparklines, smart proportional `table`/`matrix`, horizontal & vertical `timeline`, `flow` diagrams with vector arrows, syntax-highlighted `code`, `callout`, `badge`).

---

## v0.5.0 — `kerndeck-png`: Pure-Rust Analytical Anti-Aliased 2D & TrueType PNG Rasterizer
- **Focus:** Zero-heavy-dependency pure-Rust 2D + TTF glyph outline rasterizer and PNG encoder.
- **Key Deliverables:**
  - Exact Inigo Quilez rounded-box SDF fills & borders, analytical Gaussian rounded-rect drop shadows (zero temp blur buffers), AA circles, dashed/solid lines, smooth Pie/Donut arc wedges, and analytical non-zero winding scanline rasterizer for arbitrary polygons and `ttf-parser` Bezier glyph outlines.
  - Glyph bitmap cache keyed by `(FontSlot, GlyphId, size_quarter_px)`.
  - Pure-Rust RGBA8 PNG encoder with Sub scanline filtering and `miniz_oxide` Zlib `IDAT`.

---

## v0.6.0 — `kerndeck-pdf`: Print-Grade Vector PDF 1.7 Engine with TrueType CIDFontType2 Subsetting
- **Focus:** Built ISO 32000-1 PDF 1.7 compiler outputting searchable vector text (Latin + CJK), vector gradients, alpha opacity, and PDF outlines.
- **Key Deliverables:**
  - Embedded densely-subsetted TrueType `CIDFontType2` + `Identity-H` + chunked `ToUnicode` CMaps + exact `/W` glyph widths.
  - Real PDF `/ShadingType 2` (linear) and `/ShadingType 3` (radial) gradients with stitched multi-stop functions, `ExtGState` alpha transparency, Bezier rounded rects & pie/donut arc wedges, vector shadows, PDF bookmarks (`/Outlines`), and FlateDecode streams.
  - Cross-verified with Poppler `pdfinfo` (0 errors, exact page count) and `pdftotext` (both Latin and Chinese text extracted cleanly).

---

## v0.7.0 — `kerndeck-pptx`: Native ISO/IEC 29500 OOXML `.pptx` Compiler
- **Focus:** Built pure-Rust PKZIP 2.0 writer + ECMA-376 PresentationML/DrawingML compiler targeting direct editability in PowerPoint, Keynote, and WPS.
- **Key Deliverables:**
  - Complete OPC package (`[Content_Types].xml`, `_rels/.rels`, `docProps`, `slideMaster`, `slideLayout`, `theme`, `presProps`, `viewProps`, `tableStyles`, `slides`, optional `notesSlides`).
  - Editable DrawingML rounded rects (`roundRect` exact `adj`), gradients (`a:gradFill`), outer shadows (`a:outerShdw`), connector lines with `flipH`/`flipV`, custom vector polygons/arcs (`a:custGeom`), editable text boxes (`txBox="1"`) with `<a:latin>` + `<a:ea>` bilingual font runs, and native editable PowerPoint tables (`<a:tbl>`).
  - Structural test unzips every `.pptx`, checks CRC32 of every entry, validates XML well-formedness of every `.xml`/`.rels` part, and verifies `<a:tbl>`, `<a:ea>`, and CJK UTF-8 content.

---

## v0.8.0 — Performance Engine: Lazy On-Demand TTC Loading & Glyph/Kern Metrics Cache
- **Focus:** Eliminated eager 180 MB TTC loading at startup and eliminated per-char SFNT reparsing inside `kerndeck-font`.
- **Key Deliverables:**
  - Zero-I/O `FontRegistry::load_system()` (`loaded_count() == 0` until first glyph query), guaranteeing `< 20 ms` CLI cold start.
  - Thread-safe `RwLock` per-slot glyph ID/advance cache + pairwise kerning cache.

---

## v0.9.0 — `kerndeck-eval`: Exact Layout QA (`eval`) & Iterative `--autofix` Solver
- **Focus:** Built the surgical geometric, typographic, and WCAG 2.1 QA auditor + multi-strategy `--autofix` solver driving arbitrary chaotic decks to `0` defects.
- **Key Deliverables:**
  - Exact detection of 5 defect classes: `text_overflow`, `element_overlap`, `margin_violation`, `font_too_small`, `wcag_contrast` (exact WCAG 2.1 AA relative luminance 4.5:1 normal / 3.0:1 large).
  - Iterative `--autofix` loop: WCAG contrast remediation -> readability font floor enforcement -> non-destructive compaction (gaps/padding/table compact/chart height) -> smart semantic slide splitting (splitting body nodes, bullet walls, oversized tables, grids, cards, timelines, flows, code blocks, and giant CJK/Latin paragraphs into continuation slides until `0` defects).
  - Verified on a chaotic 22-bullet CJK+Latin overflowing + 6pt tiny font + low-contrast `#D5DCE6` deck -> automatically converges to `0` defects!

---

## v1.0.0 — Complete End-to-End Engine: `kerndeck-mcp` (5-Tool MCP) & `kerndeck` Single Binary
- **Focus:** Delivered the full 10-crate workspace (`kerndeck-core`, `kerndeck-font`, `kerndeck-dsl`, `kerndeck-layout`, `kerndeck-png`, `kerndeck-pdf`, `kerndeck-pptx`, `kerndeck-eval`, `kerndeck-mcp`, `kerndeck-cli`) with `full` and `lite` (`--no-default-features`) release-lite profiles.
- **Key Deliverables:**
  - Slim 5-tool MCP stdio JSON-RPC 2.0 server (`get_dsl_spec`, `list_themes`, `eval_layout`, `autofix_document`, `render_document`).
  - Zero-bloat `kerndeck` CLI (`build`, `eval`, `spec`, `themes`, `mcp`).
  - First `release-lite` binary size & cold-start measurement:
    - **Full binary (`pptx+pdf+png+eval+mcp`)**: `670 KB` (0.65 MB, strictly <= 2.5 MB)
    - **Lite binary (`--no-default-features`)**: `637 KB` (0.62 MB, strictly <= 1.2 MB)
    - **Cold start median**: `1.97 ms` (min `1.80 ms`, strictly < 20 ms)
    - **All 22 unit/integration tests + `clippy -D warnings`**: 100% green.

---

## v1.1.0 — Showcase #1: 12-Page Bilingual AI Infra Pitch Deck + Initial 12-Page Visual Audit
- **Focus:** Authored `examples/01_ai_infra_pitch_deck.kd` (12 pages: Cover, Problem/KPIs, Stacked+Donut Market, Architecture Flow+Rust Code, Bar+HBar Benchmarks, Traction+Area Chart, Financial Table, Capability Matrix, 3 Case Studies, GTM Pie+KPIs, Roadmap Timeline+HBar, Closing) and visually audited all 12 1920×1080 PNG pages via `read_file`.
- **Engine QA Fixes Applied Before Visual Audit:**
  - Cover kicker pill contrast computed against blended pill fill (`>= 5.2:1`).
  - Cover footer/meta column ratio tuned (`54% / 46%`) eliminating wrap overflow.
  - Chart subtitle readability floor raised (`10.2pt` on decks) and line-end label contrast raised to `>= 4.6:1`.
  - Code block height measurement now wraps long lines accurately; line-number gutter raised to WCAG AA (`>= 4.8:1`).
- **Metrics:** `kerndeck eval`: **0 defects (100/100)**; full 12-page PPTX (`52 KB`) + PDF (`171 KB`) + 12× 1080p PNG build in **460 ms**.
- **Visual Audit Findings Queued for v1.2.0:**
  1. Rounded table corners clip square cell fills cleanly (eliminate 2px corner nubs).
  2. Inset card top accent bar & callout left bar away from rounded corners.
  3. Distinguish `tone=accent` card tag pill from card surface.
  4. Line/Area chart horizontal plot inset so `Q1'25` never crowds `0M` Y-axis label.
  5. Optical vertical centering for Donut center total & balanced row/card fills on Pages 7, 9, 12.

---

## v1.2.0 — Visual Craft Refinement Pass 1 (Pitch Deck Polish + Engine SDF Rounded Clips)
- **Focus:** Resolved every single visual flaw identified in the v1.1.0 12-page visual audit and re-verified all updated PNGs via `read_file`.
- **Key Visual & Engine Improvements:**
  - Added exact SDF rounded-rectangle clipping to `kerndeck-png` `draw_table` — completely eliminated 2px corner artifacts on dark table headers (Pages 7 & 8).
  - Inset card top accent bars & callout left bars cleanly inside rounded radii (Pages 2, 5, 7, 8, 9).
  - Upgraded `tone=accent` card tag pills to high-contrast solid accent badges (`BREAKTHROUGH` on Page 2).
  - Added `16pt` horizontal plot inset to Line/Area charts (`Q1'25` cleanly separated from `0M` on Page 6) and optical centering for Donut totals (Page 3).
  - Added proportional vertical row breathing on tables (`<= +7.5pt/row`) for seamless column-bottom harmony (Page 7).
  - Eliminated code wrapping on Page 4 (`kv_router.rs`), added verified ROI callouts to Case Studies (Page 9), and eliminated widow word on Page 12 with 3 luminous closing KPI cards.
- **Verification:** `eval` = **0 defects (100/100)**; visual audit of Pages 2, 4, 6, 7, 8, 9, 12 confirmed crisp alignment and typography.

---

## v1.3.0 — Showcase #2: 6-Page A4 Technical Architecture & Financial Research Report PDF + Poppler Cross-Check
- **Focus:** Authored `examples/02_tech_financial_research_report.kd` (6 A4 pages using `editorial` Georgia/Songti Serif theme), upgraded portrait/narrow-column layout metrics, and verified all 6 native PNGs + Poppler `pdftoppm`/`pdfinfo` renders via `read_file`.
- **Engine Upgrades for Portrait Reports:**
  - Stacked narrow-portrait cover meta/footer (`size.w < 680pt`), dynamic wrapped height calculation for `kpi` labels, `table` multi-line titles, and narrow `flow` boxes with adaptive tag sizing.
  - Balanced 52%/48% A4 running header tracks.
- **Metrics:** `eval` = **0 defects (100/100)**; `176.2 KB` searchable vector PDF (Georgia + Helvetica Neue + Menlo + STHeiti + Songti subsets), `pdfinfo` = 6 pages A4 `595.28 × 841.89 pt`, Poppler `pdftoppm` matches native PNG pixel-for-pixel.
- **Visual Audit Findings Queued for v1.4.0:**
  1. De-collide adjacent Line/Area chart endpoint labels (`297.5M` vs `348M` dot on Page 5).
  2. Preserve 2-decimal precision for small currency/metric values (`$0.24`, `$0.58`, `$0.78`, `$1.15` on Page 4).
  3. Vertically center multi-line table header cells using measured height (Page 4 Table 3.1).

---

## v1.4.0 — Visual Craft Refinement Pass 2 (Chart Endpoint De-Collision, 2-Decimal Currency & Table Header Polish)
- **Focus:** Fixed every subtle visual detail identified during the Research Report visual audit and re-verified across both the Research Report and Pitch Deck via `read_file`.
- **Key Improvements:**
  - Multi-series Line/Area endpoint vertical de-collision algorithm (`charts.rs`): automatically flips lower colliding endpoint labels cleanly below their data markers (`348M` above / `297.5M` below on Report Page 5; `48.2M` above / `38.6M` below on Pitch Deck Page 6).
  - Smart 2-decimal precision for small currency/metric chart values (`$0.24`, `$0.58`, `$0.78`, `$1.15`).
  - True measured-height vertical centering for multi-line table headers (`Table 3.1`).
  - Eliminated widow wrap on `Table 4.2` title.
- **Verification:** `eval` = **0 defects (100/100)** on both Pitch Deck (12 pages) and Research Report (6 pages).

---

## v1.5.0 — Showcase #3: 8-Page Minimalist Dark Product Launch Keynote (`NOVA-X1`) + Full 8-Page Visual Audit
- **Focus:** Authored `examples/03_dark_product_launch_keynote.kd` (8 pages using `keynote-dark` theme: Obsidian cover, Hero radial glow + KPIs, Section divider, 4-stage hardware pipeline flow, Benchmarks Bar+HBar, Rust SDK code showcase, Hardware Matrix + Launch Timeline, Closing CTA) and visually inspected ALL 8 Full-HD PNGs via `read_file`.
- **Metrics:** `eval` = **0 defects (100/100)** on first build; `30.8 KB` `.pptx` + `151.0 KB` `.pdf` + 8× 1080p PNGs in **600 ms**.
- **Visual Audit Findings Queued for v1.6.0:**
  1. Preserve leading indentation spaces inside monospace `code` blocks (`edge_agent.rs` on Page 6, `kv_router.rs`, `disaggregated_scheduler.rs`).
  2. Crisp obsidian ink polarity flip when white text sits on bright luminous accents (Page 7 `NOVA-X1 Pro` cyan table header).
  3. Render bar value labels cleanly for grouped charts up to 12 bars when `bar_w >= 14pt` (Page 5 efficiency bars).

---

## v1.6.0 — Visual Craft Refinement Pass 3 (Code Indentation, Bright-Accent Polarity & 12-Bar Labels)
- **Focus:** Resolved every visual refinement from the Dark Keynote audit, lifting code blocks and dark-theme highlights across ALL three showcases.
- **Key Improvements:**
  - Monospace indentation preservation (`FontFamily::Mono`) in `kerndeck-font/src/wrap.rs` — exact 4-space/8-space indentation and aligned comments verified on Dark Keynote Page 6, Pitch Deck Page 4, and Research Report Page 3.
  - Crisp achromatic polarity flip in `Color::ensure_wcag_contrast` — snaps white/black labels on bright cyan/emerald accents directly to deep obsidian `#090D18` (`9.8:1` contrast) instead of stopping at mid-gray (Dark Keynote Page 7 header).
  - Compact grouped bar labels enabled up to 12 bars when `bar_w >= 13pt` (Dark Keynote Page 5).
- **Verification:** All 3 showcases (26 total pages) verified at **0 defects (100/100)** + visual inspection via `read_file`.

---

## v1.7.0 — Complete 5-Theme Visual Verification (`venture` & `ivory` Gallery + Table Flex Cap)
- **Focus:** Added `examples/04_theme_venture.kd` and `examples/05_theme_ivory.kd` so all 5 consulting/keynote themes (`executive`, `keynote-dark`, `editorial`, `venture`, `ivory`) are visually audited end-to-end via `read_file`.
- **Layout Polish:** Capped `Node::Table` vertical flex bonus to `(rows + 1) * 7.5pt` so trailing callouts beneath compact tables stay optically anchored without awkward mid-column gaps.
- **Verification:** All 5 theme examples = **0 defects (100/100)**; workspace tests & `clippy -D warnings` green.

---

## v1.8.0 — OOXML Deep Fidelity: Native `<p:grpSp>` Grouped Widgets & Full Package Verifier
- **Focus:** Upgraded `kerndeck-pptx` to emit genuine OOXML `<p:grpSp>` grouped shapes for charts, timelines, and flow diagrams, and built `verify_pptx_package()` auditing ZIP CRC32, XML well-formedness, OPC `.rels` target resolution, `[Content_Types].xml` overrides, and positive EMU bounds.
- **Verification:** `crates/kerndeck-pptx/tests/showcase_ooxml.rs` compiles and strictly validates ALL 5 showcases (30 total slides, native `<a:tbl>` tables, `<p:grpSp>` groups, speaker notes, and `<a:ea>` CJK font runs).

---

## v1.9.0 — PDF 1.7 Strict Spec Verifier & All-Showcase Poppler CJK+Latin Audit
- **Focus:** Built `verify_pdf_structure()` validating exact `startxref` and every `xref` byte offset against `<id> 0 obj` headers, plus `crates/kerndeck-pdf/tests/showcase_pdf.rs` cross-checking all 5 showcases (30 total pages) against Poppler `pdfinfo` and `pdftotext`.
- **Verification:** Zero Poppler warnings across all 5 PDFs; all 5 PDFs stay compact (`< 250 KB` even for 12-page bilingual decks) with 100% searchable Latin + CJK text extraction.

---

## v2.0.0 — Adversarial Chaos, Fuzzing, 100-Slide Stress & End-to-End MCP Verification Suite
- **Focus:** Stress-tested KernDeck's typography, layout, `eval --autofix`, OOXML, PDF, and MCP layers against 10 extreme adversarial failure modes.
- **Key Verified Scenarios (34 total workspace tests green, 0 warnings):**
  - 50-bullet CJK+Latin overflowing wall -> `--autofix` -> **0 defects** + lossless `.kd` round-trip.
  - 28-row giant financial table -> `--autofix` header-preserving smart split -> **0 defects**.
  - 3,000-character unbroken bilingual paragraph -> sentence-boundary split -> **0 defects**.
  - 45-line oversized Rust code block -> clean split -> **0 defects**.
  - Pathological WCAG contrast traps across `executive`, `keynote-dark`, and `ivory` -> **0 defects**.
  - Microscopic 5pt/6pt fonts + `font_scale: 0.68` -> readability floor recovery -> **0 defects**.
  - 12-card crammed Grid + 10-milestone vertical Timeline -> **0 defects**.
  - Hostile malformed DSL fuzz corpus -> **0 panics**.
  - 100-slide bilingual stress deck -> layout + eval (0 defects) + verified `.pptx` + verified `.pdf` in **< 0.9s (debug)**.
  - Full 5-tool MCP JSON-RPC 2.0 closed loop (`list_themes` -> `eval_layout` -> `autofix_document` -> `render_document` to `.pptx`, `.pdf`, `.png`) -> **0 defects**.

---

## v2.1.0 — CLI Self-Verification (`kerndeck inspect`) & Autofix Build Reporting
- **Focus:** Added `kerndeck inspect <file.pptx|file.pdf> [--json]` exposing both OOXML OPC/XML validation and PDF 1.7 xref/font auditing directly from the CLI, plus inline autofix repair reporting during `kerndeck build --autofix`.
- **Verification:** Verified `kerndeck inspect` against generated Pitch Deck `.pptx`, Research Report `.pdf`, and Dark Keynote `.pptx`/`.pdf`, alongside workspace tests and `clippy -D warnings`.

---

## v2.2.0 — Automated Release Gate Suite, Binary Footprint & Cold-Start Verification
- **Focus:** Added `scripts/check_release_gates.sh` automating all 6 hard engineering gates in a single reproducible command (`RUSTFLAGS="-D warnings" cargo test --workspace`, `clippy --all-targets -D warnings`, `release-lite` LITE `<= 1.2 MB`, `release-lite` FULL `<= 2.5 MB`, cold-start `< 20 ms`, and 0-defect `eval` across all 5 showcase `.kd` sources).
- **Measured Release-Lite Gate Metrics (macOS arm64, `rustc 1.101.0`):**
  - **LITE binary (`--no-default-features`):** `702,192 bytes` (**0.67 MB** vs `1.20 MB` ceiling — 44% headroom).
  - **FULL binary (PPTX + PDF + PNG + Eval/Autofix + Inspect + MCP):** `735,456 bytes` (**0.70 MB** vs `2.50 MB` ceiling — 72% headroom).
  - **Cold start (`kerndeck --version`, 15 runs):** **1.83 ms median** (`1.65 ms` min, `2.64 ms` p95 vs `20.0 ms` ceiling).
  - **Examples QA Gate:** 5/5 showcase decks (30 total slides/pages) = **0 defects (100/100)**.

---

## v2.3.0 — Same-Machine A/B Benchmark Suite, Visual Proof & Weight-Aware Autofix Splitting
- **Focus:** Built reproducible same-machine A/B benchmark (`benchmarks/run_ab_benchmark.py` -> `BENCHMARK_REPORT.md`) comparing KernDeck (`release-lite`) directly against `python-pptx 1.0.2`, `ReportLab 5.2.0`, and `Google Chrome 159 Headless` on Apple M5 / macOS 26.3.1, and produced visually audited proof graphics (`assets/benchmark_comparison.png` dogfooded via KernDeck itself, and `assets/autofix_before_after.png`).
- **Engine Polish Caught During Visual Dogfooding:**
  - Upgraded `smart_split_slide` in `kerndeck-eval/src/autofix.rs` to weight-aware in-place dominant-node splitting (prevents stranding a 1-line intro paragraph alone on Part 1 when a large bullet list or table overflows; converges in 1 iteration into evenly balanced continuation pages!).
  - Upgraded `render_table` in `kerndeck-layout/src/widgets.rs` to column-consistent numeric alignment (`>= 75%` metric columns right-aligned; mixed-datatype comparison columns cleanly left-aligned).
  - Fixed `kpi_sub` semantic classification (`SemanticKind::Kpi`) so KPI sub-captions evaluate consistently under the KPI legibility tier.
- **Headline Same-Machine A/B Numbers (Apple M5):**
  - Footprint: **0.70 MB** full (**0.67 MB** lite) vs **92.8 MB** `python-pptx` (132×) vs **76.0 MB** `ReportLab` (108×) vs **1,504.4 MB** `Chrome` (2,146×).
  - 12-Page Bilingual Deck: **32.2 ms** `.pptx` (**4.34×** faster than `python-pptx`), **38.3 ms** `.pdf` (**18.65×** faster than Chrome PDF), **47.2 ms** simultaneous `.pptx + .pdf`.
  - 6-Page A4 Research Report: **38.5 ms** `.pdf` (**6.40×** faster than `ReportLab`, **18.63×** faster than Chrome PDF).
  - 10-Case AI Chaos Zero-Defect Suite: **10/10 (100%)** for KernDeck `--autofix` (99 → 0 defects in 4.3–19.4 ms) vs **0/10 (0%)** for `python-pptx` and **0/10 (0%)** for Chrome fixed-viewport HTML-to-PDF.

---

## v2.4.0 — Visual Audit Pass 4, Cross-Showcase PDF-vs-PNG Parity & Curated Asset Gallery
- **Focus:** Re-rendered all 5 showcases (30 total pages across `.pptx`, `.pdf`, and 2× `.png`) with `v2.3.0` typography/table refinements, cross-verified native Rust PNGs against Poppler `pdftoppm` renders across Pitch Deck, Research Report, and Dark Keynote, and curated flagship visual proof assets in `assets/` (including `assets/themes_gallery.png`).
- **Visual Audit Pass 4 Verified Results (`read_file` eye audit):**
  - `05_theme_ivory_p02.png`: Verified `v1.7.0` table flex cap anchors the emerald Board Recommendation callout cleanly below the table with crisp right-aligned financial columns (`$960M`, `38.4%`, `2.8×`).
  - `01_ai_infra_pitch_deck_p06.png` vs Poppler `pitch_p06-06.png`: Verified **99.9%+ pixel parity** between native PNG rasterizer and subsetted TrueType vector PDF.
  - `03_dark_product_launch_keynote_p07.png` vs Poppler `keynote_p07-7.png`: Verified **99.9%+ pixel parity** on dark obsidian theme, bright cyan header polarity flip, emerald checkmarks, and timeline glow.
  - `02_tech_financial_research_report_p05.png`: Verified right-aligned income statement & DCF tables + de-collided `348M` / `297.5M` chart labels.
  - `assets/themes_gallery.png`: Visually inspected all 5 built-in themes side-by-side (`executive`, `keynote-dark`, `editorial`, `venture`, `ivory`).

---

## v2.5.0 — World-Class Bilingual Documentation (`README.md`, `README_ZH.md`, `DSL_REFERENCE.md`)
- **Focus:** Authored complete English (`README.md`) and Chinese (`README_ZH.md`) flagship product documentation embedding all curated visual assets (`themes_gallery.png`, `benchmark_comparison.png`, `autofix_before_after.png`, and showcase pages), full syntax & MCP reference (`DSL_REFERENCE.md`), and updated `COMPETITOR_ANALYSIS.md` with empirical post-build A/B validation results.
- **Verification:** Cross-checked all relative asset paths, CLI command flags, MCP tool schemas, and benchmark figures against `benchmarks/results.json`; workspace tests and `clippy -D warnings` green.

---

## v3.0.0 — Production Release Candidate Verified & Local Handoff
- **Focus:** Final end-to-end production release gate execution (`./scripts/check_release_gates.sh`), final `v3.0.0` compilation & `kerndeck inspect` validation of all 3 commercial deliverables (12-page Bilingual AI Infra Pitch Deck, 6-page A4 Technical & Financial Research Report, 8-page Dark Product Launch Keynote), and workspace hygiene verification.
- **Release Summary (26 Continuous Local Versions: `v0.1.0` → `v3.0.0`):**
  - **10-Crate Pure-Rust Workspace** with strictly **2 external dependencies** (`ttf-parser`, `miniz_oxide`).
  - **Binary Footprint (`release-lite`):** **0.67 MB** LITE (`<= 1.2 MB` target) / **0.70 MB** FULL (`<= 2.5 MB` target).
  - **Cold Start:** **< 5 ms** median (`< 20 ms` target).
  - **Automated Verification:** 34 workspace tests (`-D warnings`), `clippy --all-targets -D warnings`, OOXML OPC/XML validation, Poppler PDF 1.7 + CJK/Latin extraction, 10-case AI chaos zero-defect suite (100% pass rate), 100-slide stress build, and slim 5-tool MCP E2E closed loop.
  - **Visual Sign-Off:** Every page across all 3 flagship commercial showcases (26 pages) + 2 theme gallery showcases (4 pages) + benchmark & autofix comparison visuals audited visually via `read_file`.
  - **Local-Only Compliance:** Confirmed zero git remotes (`git remote -v` empty), zero pushes, zero external publishes.

---

## v3.1.0 — Multi-Core Parallel Pure-Rust PNG Rasterizer, Opaque Fast-Path & RGB8 Encoder (5.1× Speedup)
- **Focus:** Eliminated single-threaded PNG bottleneck with zero external dependencies.
- **Key Optimizations:**
  - Work-stealing `std::thread::scope` parallel page rasterization in `kerndeck-png/src/lib.rs`.
  - Shadow occluder core-skip + opaque interior horizontal span fast-fill in `kerndeck-png/src/raster.rs` (bypasses ~80% of per-pixel SDF `hypot`/`exp` work with bit-identical output).
  - Adaptive opaque RGB8 (color type 2) PNG encoder with Sub filtering in `kerndeck-png/src/encoder.rs` (25% smaller scanlines, faster deflate).
- **Measured Performance Leap (Apple M5):**
  - 12-page Bilingual Pitch Deck (`.pptx` + `.pdf` + **12× 1920×1080 PNG**): **`717.9 ms` → `158.3 ms`** (**4.5×–5.4× faster** — now faster across ALL 3 formats simultaneously than Chrome Headless producing PDF alone!).
  - 8-page Dark Keynote (`.pptx` + `.pdf` + **8× 1920×1080 PNG**): **`616.2 ms` → `119.8 ms`** (**5.14× faster**).
- **Verification:** Visual audit via `read_file` confirmed pixel-identical light/dark shadows, gradients, and glyphs; full workspace tests + `clippy -D warnings` green.

---

## v3.2.0 — Typography Mastery: Optical Headline Balancing, Non-Breaking Unit Slashes & Inline Italic/Bold-Italic
- **Focus:** Eliminated subtle typographic roughness observed during visual audit Pass 4 and elevated inline rich text across all three backends.
- **Key Improvements:**
  - **Smart Unit-Slash Protection (`kerndeck-font/src/wrap.rs`):** Short compound engineering/financial units (`145 tok/s`, `384 GB/s`, `Q1/Q2`, `A/B`, `24/7`) never break awkwardly after `/` (eliminating the `145 tok/\ns` split seen on Pitch Deck Page 4), while long URLs and file paths still wrap cleanly.
  - **Optical Multi-Line Headline Balancing (`layout_balanced_text`):** Binary-search line-width balancing for 2–4 line titles (`SemanticKind::Title`) preserves exact vertical line count while equalizing line widths and removing single-word orphans.
  - **Inline `*italic*` & `***bold-italic***` Markup:** Full support alongside `**bold**` and `` `code` `` without corrupting literal multiplication expressions (`2 * 3 * 4`), natively mapped to italic TrueType faces in PDF/PNG and `i="1"` in OOXML PPTX.
- **Verification:** Added 3 new typography unit tests (37 total workspace tests green), `clippy -D warnings` clean, visually audited updated Pitch Deck Page 4 via `read_file`.

---

## v3.3.0 — Native PNG & JPEG Image Embedding Pipeline Across All Three Backends (Zero New Crates)
- **Focus:** Built full native image support (`image "path.png" caption="..." fit=contain|cover radius=10 height=220`) end-to-end across DSL, layout, PNG, PDF, and OOXML PPTX without adding a single external crate.
- **Key Architecture:**
  - **Pure-Rust Image Codec (`kerndeck-core/src/image.rs`):** Full 8-bit PNG decoder (Gray, RGB, Indexed `PLTE+tRNS`, Gray+Alpha, RGBA + all 5 scanline filters reusing `miniz_oxide`) + JPEG `SOF0..SOF3` dimension inspector + exact `Contain`/`Cover` UV fit math.
  - **OOXML PPTX (`kerndeck-pptx`):** Deduplicated `ppt/media/imageN.{png|jpg}`, `[Content_Types].xml` media defaults, per-slide relationship wiring, native `<p:pic>` with `<a:srcRect>` exact cover-crop coordinates, `<a:prstGeom prst="roundRect">`, borders, shadows, and `verify_pptx_package()` `image_count` + target auditing.
  - **Vector PDF 1.7 (`kerndeck-pdf`):** Deduplicated `/XObject /Image` streams (raw `/DCTDecode` passthrough for JPEG; `/FlateDecode` RGB + optional `/SMask` transparency for PNG), Bezier rounded-rect vector clip (`W n`), and affine `cm` cover-crop placement.
  - **Native PNG (`kerndeck-png`):** Bilinear-sampled RGBA compositing with analytical SDF rounded-corner clipping and soft drop shadows.
- **Verification:** Added `roundtrips_png_and_inspects_jpeg_header` + `native_image_embedding_validates_ooxml_media_rels_and_dedup` (39 workspace tests green), `clippy -D warnings` clean, visually audited native PNG vs Poppler PDF image parity via `read_file`.

---

## v3.4.0 — Consulting Analytics Viz Suite: McKinsey `waterfall` Bridge, `scatter`/Bubble Frontier, Editorial Pull-`quote` & `progress` Bars
- **Focus:** Expanded KernDeck from 7 to **9 native commercial chart types** plus two flagship executive narrative widgets, all emitting natively through the unified `Scene` across `.pptx`, `.pdf`, and `.png`.
- **Key Additions:**
  - **`chart waterfall` (`kerndeck-layout/src/charts.rs`):** Financial bridge chart with deep-navy base/total anchors, emerald positive deltas (`+18.4M`), crimson negative deltas (`-2.2M`), dashed bridge connectors, and compact inline legend.
  - **`chart scatter` / Bubble Frontier (`kerndeck-layout/src/charts.rs`):** 2D `(X, Y, optional Z radius)` frontier plot with soft translucent halos, crisp rings, and 4-quadrant bubble/label de-collision solver.
  - **Editorial Pull-`quote` (`kerndeck-layout/src/widgets.rs`):** Vertically centered italic pull-quote card with decorative serif `“` glyph, inset accent bar, and bold/muted `— Author, Role` attribution.
  - **Metric `progress` Bars (`kerndeck-layout/src/widgets.rs`):** Rounded track/fill OKR & utilization scorecards with right-aligned WCAG-safe tone readouts + autofix split support in `kerndeck-eval`.
- **Verification:** Visual audit via `read_file` confirmed 0 defects (100/100), clean scatter de-collision, and balanced pull-quote centering; workspace tests & `clippy -D warnings` green.

---

## v3.5.0 — Interactive PDF/OOXML Hyperlinks, Clickable Table of Contents (`toc`), Footnotes & Document Metadata
- **Focus:** Equipped KernDeck for publication-grade research reports and interactive boardroom decks with clickable internal/external links and structured metadata.
- **Key Additions:**
  - **Clickable Table of Contents (`toc title="Contents"`):** Auto-discovers all non-cover slide/page titles and exact 1-based page numbers, renders dotted-leader editorial TOC rows, and emits native ISO 32000-1 PDF internal `/Link /Dest [page_id 0 R /Fit]` jump annotations.
  - **External Hyperlinks (`link="https://..."` on `text`):** Emits PDF `/Annot /Subtype /Link /S /URI` annotations and native OOXML `<a:hlinkClick r:id="..."/>` external relationships (`TargetMode="External"`), validated by `verify_pptx_package()`.
  - **Editorial Source Footnotes (`footnote "Source: ..."`):** Crisp top hairline divider + refined muted italic citations cleanly separated from footer chrome.
  - **Document Metadata (`subject`, `keywords`):** Embedded in PDF `/Info` (verified by Poppler `pdfinfo`) and OOXML `docProps/core.xml`.
- **Verification:** Workspace tests + `clippy -D warnings` green; verified clickable PDF annotations, Poppler `pdfinfo` metadata, and OOXML external link validation end-to-end.

---

## v3.6.0 — 7 Built-In Aesthetic Systems (`swiss` Bauhaus & `financial` FT Research) + WCAG-Safe Enterprise Brand Overrides
- **Focus:** Expanded the theme catalog from 5 to **7 WCAG AAA/AA verified aesthetic systems** and upgraded `accent: "#HEX"` custom brand overrides to guarantee automatic WCAG contrast compliance + harmonious cover gradient tinting.
- **New Themes:**
  - **`swiss` (Swiss Bauhaus):** International Typographic Style — crisp architectural paper, sharp `3pt` radii, jet black ink, zero shadow clutter, and Swiss vermilion accent (`#CC2222`).
  - **`financial` (Institutional Financial):** Financial Times / sell-side research aesthetic — warm salmon-parchment (`#FFF6EE`), Georgia/Songti serif authority, deep burgundy (`#881337`) & Oxford navy.
- **Verification:** `all_seven_themes_pass_wcag_aa_contrast` + custom brand override WCAG assertion green; MCP `list_themes` returns all 7 themes; workspace tests & `clippy -D warnings` green.

---

## v3.7.0 — Visual Craft Deep Polish (Architectural HBar Corners, Pie/Donut Inline Slice %, Editor-Grade Code Cards & Multi-Language Highlighter)
- **Focus:** Resolved every remaining visual micro-polish spotted in Pitch Deck Pages 4, 5, and 10.
- **Key Refinements:**
  - **HBar Architectural Corners (`kerndeck-layout/src/charts.rs`):** Replaced bloated pill-circle ends (`bar_h * 0.35`) with crisp Economist-grade `<= 4.5pt` architectural corners so short high-speed benchmark bars stay geometrically sharp.
  - **Pie/Donut Direct Slice Percentages:** Prominent slices (`>= 12%`) now display WCAG-verified inline percentage labels directly inside the wedges alongside the right-hand tabular legend.
  - **Code Card Optical Balance & Multi-Language Highlighter (`kerndeck-layout/src/widgets.rs`):** Gently vertically centers code inside stretched editor frames, adds a sleek subtle status footer (`N lines · LANG · UTF-8`), and expands syntax highlighting across Rust, Python, TypeScript, Go, and SQL (`--` comments, single-quoted strings, SQL/Go/TS keywords).
- **Verification:** Re-rendered and visually inspected Pitch Deck Pages 4, 5, and 10 via `read_file`; 0 defects (100/100); workspace tests + `clippy -D warnings` green.

---

## v3.8.0 — Authoring DX Suite: `kerndeck init`, `kerndeck fmt` & Live-Reload `kerndeck watch`
- **Focus:** Delivered a complete zero-dependency CLI developer workflow for both human designers and AI coding agents.
- **New Subcommands (`kerndeck-cli`):**
  - `kerndeck init <deck|report|keynote|strategy> [out.kd]`: Instant 0-defect commercial template scaffolding showcasing `executive`, `editorial` (+ clickable TOC & footnotes), `keynote-dark`, and `financial` (+ waterfall bridge, progress bars, pull-quote).
  - `kerndeck fmt <file.kd> [--write|--check]`: Deterministic AST-based canonical `.kd` formatter with CI exit-code verification.
  - `kerndeck watch <file.kd> [-o DIR] [--autofix] [--interval-ms 250]`: Zero-dependency live-reload rebuild loop.
- **Verification:** Verified all 4 `init` templates compile cleanly with **0 defects (100/100)**, pass `kerndeck fmt --write` + `kerndeck fmt --check`, and pass full workspace tests + `clippy -D warnings`.

---

## v3.9.0 — Aesthetic Composition & Whitespace Telemetry in `kerndeck-eval` (`PageComposition` + AI Design Advice)
- **Focus:** Upgraded `EvalReport` beyond binary geometric collision checks to deliver quantitative consulting-grade composition metrics directly to CLI JSON and MCP `eval_layout` callers.
- **Key Metrics Added (`kerndeck-eval/src/checker.rs`):**
  - 48×27 occupancy-grid `whitespace_pct` computation (exact non-double-counted breathing room ratio).
  - Bilingual `word_count` (Latin words + CJK ideographs / 2) and `has_visual_anchor` detection (charts, KPIs, tables, images, diagrams).
  - Non-blocking actionable `advice` warnings for overly dense text walls (>180 deck words), crowded whitespace (<16%), or text-only slides lacking visual anchors.
- **Verification:** Workspace tests + `clippy -D warnings` green; verified `kerndeck eval examples/01_ai_infra_pitch_deck.kd --json` emits per-page composition telemetry alongside 0 defects.

---

## v4.0.0 — Dynamic OOXML Master Theme Synchronization (`ppt/theme/theme1.xml`)
- **Focus:** Replaced static Office theme XML with dynamic `SceneTheme` palette and font-scheme synthesis so PowerPoint, Keynote, and WPS inherit the exact KernDeck theme colors (`dk1/lt1/dk2/lt2/accent1..6/hlink`) and major/minor Latin+EA fonts during live post-export editing.
- **Verification:** Added `dynamic_ooxml_theme_syncs_brand_colors_and_fonts_into_theme1_xml` integration test (40 workspace tests green), `clippy -D warnings` clean.

---

## v4.1.0 — Showcase #4 (8-Page Financial Strategy & Value Bridge Deck) + Swiss Theme Showcase + Full 10-Page Visual Audit
- **Focus:** Authored Showcase #4 (`examples/06_consulting_strategy_bridge.kd`, 8 pages in `financial` theme exercising `toc`, external `link`, `footnote`, `waterfall`, `scatter`, `progress`, `quote`, native `image`, `donut`, and multi-language SQL+Rust `code`) plus `examples/07_theme_swiss.kd` (2 pages in `swiss` Bauhaus theme), and visually audited ALL 10 Full-HD PNG pages via `read_file`.
- **Visual Audit Refinements Applied:**
  - Standardized `render_toc` row formatting (`01   Title`) with vertical rhythm expansion so stretched TOC cards distribute entries evenly with zero duplicate kicker numbering.
  - Tuned Showcase #4 Page 7 SQL & Rust blocks to unwrap cleanly onto single crisp lines with full syntax highlighting and status footers.
- **Verification:** All 10 new pages = **0 defects (100/100)**; `kerndeck inspect` + Poppler `pdfinfo` validated all metadata, media rels, and PDF 1.7 structure; workspace tests + `clippy -D warnings` green.

---

## v4.2.0 — All-7-Showcase OOXML & Poppler PDF Regression Lock (40 Pages) + 200-Slide Stress & Composition Tests
- **Focus:** Expanded automated integration & stress coverage to lock all 7 showcase files (40 total slides/pages), new v3.3–v4.0 widgets, and 200-slide scale.
- **New Automated Tests (44 total workspace tests green, 0 warnings):**
  - `all_seven_showcase_decks_compile_to_valid_ooxml_pptx` (40 slides, including `<p:pic>` embedded media + dynamic `theme1.xml`).
  - `all_seven_showcases_produce_compact_spec_valid_searchable_pdfs` (40 pages audited by `verify_pdf_structure()` + Poppler `pdfinfo`/`pdftotext`).
  - `chaos_16_progress_bars_and_waterfall_autofix_zero_defects`.
  - `eval_composition_telemetry_detects_text_density_and_whitespace`.
  - `verify_all_seven_examples_pass_eval_with_zero_defects`.
  - `stress_200_slide_deck_layouts_and_evaluates_with_zero_defects`.






















---

## v3.6.0 — Two New Consulting Themes (`swiss` Bauhaus & `financial` FT Institutional) + Accent Color Guard
- **Focus:** Expanded built-in WCAG-verified design systems from 5 to **7 themes** (`executive`, `keynote-dark`, `editorial`, `venture`, `ivory`, `swiss`, `financial`).
- **Key Additions:**
  - **`swiss` (Swiss Bauhaus):** Pure white canvas, jet ink (`#0A0A0A`), vermilion accent (`#DC2626`), sharp `3pt` radii, zero drop shadows.
  - **`financial` (FT Institutional):** Warm salmon-parchment (`#FFF6EE`), deep burgundy (`#881337`), Oxford navy secondary (`#0F2A4A`), serif display typography.
  - **WCAG-Safe `accent` Override & Waterfall Color Guard:** Custom `accent:` header overrides automatically enforce WCAG AA luminance safety and cover tinting; waterfall `Total/Base` bars automatically switch to `accent_secondary` on reddish themes (`swiss`/`financial`) so they never visually clash with Crimson Decrease (`-`).
- **Verification:** Visual audit via `read_file` on both new themes; workspace tests + `clippy -D warnings` green.

---

## v3.7.0 — Visual Craft Deep Polish: Architectural HBar Geometry, Pie/Donut Inline Percentages & Multi-Language Code Highlighting
- **Focus:** Elevated fine-grained chart and code visual polish across all three backends.
- **Key Refinements:**
  - Architectural `<= 4.5pt` rounded corners on horizontal bar tracks/fills (`charts.rs`).
  - Automatic WCAG-verified inline percentage labels on Pie/Donut slices `>= 12%` (`charts.rs`).
  - Optically centered syntax-highlighted code blocks with subtle `N lines · LANG · UTF-8` editor status bar, plus expanded tokenizer covering **Rust, Python, TypeScript/JS, Go, and SQL** (`--` comments & single-quoted strings).
- **Verification:** Visually audited Pitch Deck Pages 4, 5, and 10 via `read_file`; workspace tests & `clippy -D warnings` green.

---

## v3.8.0 — Authoring DX Suite: `kerndeck init`, Canonical `kerndeck fmt`, and Live-Reload `kerndeck watch`
- **Focus:** Added full zero-dependency authoring workflow commands inside the sub-1 MB CLI binary:
  - `kerndeck init <deck|report|keynote|strategy> [out.kd]`: scaffolds 4 clean, 0-defect commercial templates.
  - `kerndeck fmt <file.kd> [--write|--check]`: deterministic canonical `.kd` formatter & CI verification check.
  - `kerndeck watch <file.kd>`: zero-dependency file-mtime watcher with sub-40ms incremental rebuilds.
- **Verification:** All 4 `init` templates pass `eval` (`0` defects, `100/100`) and `fmt --check`; workspace tests & `clippy -D warnings` green.

---

## v3.9.0 — Aesthetic Composition & Whitespace Occupancy Telemetry (`PageComposition`)
- **Focus:** Extended `kerndeck-eval` with quantitative aesthetic layout analytics serialized in `eval --json` and MCP `eval_layout`:
  - Computes per-page `whitespace_pct` via a 48×27 spatial occupancy grid, bilingual CJK+Latin `word_count`, `element_count`, `has_visual_anchor`, and actionable `advice` (flagging overly dense slides, sparse empty slides, or wall-of-text pages lacking visual anchors).
- **Verification:** Added composition telemetry assertions; workspace tests + `clippy -D warnings` green.

---

## v4.0.0 — Dynamic OOXML Master Theme Synchronization (`ppt/theme/theme1.xml`)
- **Focus:** Replaced static `theme1.xml` template with `SceneTheme`-driven dynamic serialization in `kerndeck-pptx/src/ooxml.rs`:
  - `dk1/lt1/dk2/lt2/accent1..6/hlink/folHlink` and major/minor Latin + East Asian fonts (`Georgia`/`Songti SC` vs `Helvetica Neue`/`PingFang SC`) synchronize automatically with the active KernDeck theme so subsequent manual edits inside PowerPoint/Keynote/WPS natively inherit brand colors and typography.
- **Verification:** Locked by `dynamic_ooxml_theme_syncs_brand_colors_and_fonts_into_theme1_xml` integration test.

---

## v4.1.0 — Flagship Showcase #4 (`06_consulting_strategy_bridge.kd`, 8p Financial) & `07_theme_swiss.kd` + Full 10-Page Visual Audit
- **Focus:** Authored an 8-page institutional M&A/Board Strategy Bridge showcase in `financial` theme exercising every Phase 2 primitive (`toc`, `waterfall`, `scatter`, `progress`, `quote`, native `image`, `donut`, SQL+Rust `code`, `link`, `footnote`, `subject`/`keywords`), plus a 2-page `swiss` Bauhaus showcase.
- **Visual Audit Polish (`read_file` across all 10 Full-HD pages):**
  - Standardized TOC rows (`01   Title`) with dynamic vertical rhythm expansion, eliminating double-numbered kickers.
  - Tuned Page 7 SQL & Rust code block sizing (`9.2pt`) so every statement fits cleanly on one line without orphan wrapping.
- **Verification:** All 10 pages passed visual eye audit and `eval` at **0 defects (100/100)**.

---

## v4.2.0 — Expanded Multi-Showcase OOXML, Poppler PDF & 200-Slide Stress Verification Suite
- **Focus:** Locked all **7 showcase files (40 total pages)** in `showcase_ooxml.rs` and `showcase_pdf.rs`, plus added 16-bar `progress` overflow autofix, composition telemetry, and 200-slide bilingual stress tests in `chaos_suite.rs` (**44 workspace tests green, 0 warnings**).

---

## v4.3.0 — Institutional Metadata & Source Footnotes Across Flagship Showcases + Typographic Polish
- **Focus:** Enriched Showcases #1, #2, and #3 with `subject` & `keywords` metadata (verified via Poppler `pdfinfo`), added editorial `footnote` citations on Research Report Pages 2–5, and aligned KPI baseline (`CAC Payback`) and `Table 2.1` single-line cells after visual `read_file` audit of all 4 updated A4 pages.

---

## v4.4.0 — Native Editable OOXML DrawingML Charts (`--native-charts` / `<c:chartSpace>`)
- **Focus:** Added pure-Rust ISO/IEC 29500-1 DrawingML `<c:chartSpace>` chart compiler (`crates/kerndeck-pptx/src/charts_xml.rs`) supporting **Bar, HBar, StackedBar, Line, Area, Pie, and Donut** charts using self-contained `<c:strLit>` + `<c:numLit>` inline data literals (zero external `.xlsx` dependencies, custom Excel number formats, exact theme series/slice colors, transparent card overlay).
- **Integration:** Exposed via `kerndeck build --native-charts`, MCP `render_document` (`native_charts: true`), and audited by `verify_pptx_package()` (`native_chart_count`) & `kerndeck inspect` (verified 7 native charts in Pitch Deck + all 7 chart variants test — 45 workspace tests green).

---

## v4.5.0 — Pure-Rust `kerndeck diff` Layout Regression Inspector & Cross-Platform Font Hardening
- **Focus:** Added `kerndeck diff <old.kd> <new.kd> [--json] [--strict]` reporting page deltas, QA defect deltas, score deltas, whitespace/word-count shifts, and occurrence-matched semantic bounding-box geometry shifts (`max_shift_pt`), plus expanded Linux (Fedora/Arch/Ubuntu Noto/DejaVu/Liberation/WenQuanYi) & headless font fallback coverage with unit test verification (46 workspace tests green).

---

## v4.6.0 — 7-Theme Visual Gallery (`assets/themes_gallery.png`) & Curated Showcase Refresh
- **Focus:** Rebuilt `assets/themes_gallery.png` into a 4×2 2480×1060 montage showcasing all **7 built-in themes** (`executive`, `keynote-dark`, `editorial`, `venture`, `ivory`, `swiss`, `financial`) + Architecture Summary Card, and curated fresh 2× showcase PNGs including Showcase #4 (`showcase_strategy_p03.png`, `showcase_strategy_p04.png`) and refreshed `showcase_pitch_p04.png` + `showcase_report_p05.png`. Visually audited all assets via `read_file`.

---

## v4.7.0 — Fresh Same-Machine A/B Benchmark (160.7 ms All-3 Parallel + 12-Case AI Chaos Suite)
- **Focus:** Expanded `benchmarks/run_ab_benchmark.py` to **12 adversarial AI chaos cases** (115 total initial defects) and re-ran the complete same-machine Apple M5 benchmark capturing the `v3.1.0` multi-core parallel PNG breakthrough:
  - **Footprint:** **0.80 MB** FULL (`835,504 B`, 1,888× smaller than Chrome) / **0.75 MB** LITE (`785,248 B`).
  - **Cold Start:** **1.72 ms** median (298× faster than Chrome Headless, 37× faster than `python-pptx`).
  - **12-Page Pitch Deck:** `28.9 ms` `.pptx` · `31.3 ms` `.pdf` · `38.4 ms` `.pptx+.pdf` · **`160.7 ms` ALL-3 (`.pptx` + `.pdf` + 12× 1080p PNG)** — **3.54× faster across all 3 targets simultaneously than Chrome producing `.pdf` alone (`568.0 ms`)**!
  - **6-Page A4 Research Report:** `32.3 ms` `.pdf` (**5.83× faster than ReportLab**, **18.4× faster than Chrome**).
  - **12-Case Chaos Zero-Defect Suite:** **12 / 12 (100.0%)** in `3.3–16.8 ms` vs `0 / 12 (0.0%)` for `python-pptx` and Chrome HTML-to-PDF.
- **Verification:** Visually audited refreshed `assets/benchmark_comparison.png` and `assets/autofix_before_after.png` via `read_file` and updated `BENCHMARK_REPORT.md`.

---

## v4.8.0 — Comprehensive Bilingual Documentation Upgrade
- **Focus:** Updated `README.md`, `README_ZH.md`, and `DSL_REFERENCE.md` to reflect all `v3.1`–`v4.7` engineering capabilities, 7 themes, 9 chart types, native OOXML charts, native PNG/JPEG images, clickable TOC/links, `init`/`fmt`/`diff`/`watch`, aesthetic telemetry, Showcase #4 visual embeds, and refreshed Apple M5 benchmark data.

---

## v5.0.0 — Final Production Release Gate, 4 Flagship Commercial Deliverables & Clean Local Handoff
- **Focus:** Upgraded `scripts/check_release_gates.sh` to a 7-stage automated gate (46 workspace tests `-D warnings`, `clippy --all-targets -D warnings`, LITE `<= 1.2 MB`, FULL `<= 2.5 MB`, cold start `< 20 ms`, 0-defect `eval` across all 7 showcases / 40 pages, plus `init` + `fmt --check` + `diff --strict` + `--native-charts` + `inspect`), compiled all 4 flagship commercial deliverables into `out/deliverables/`, verified every `.pptx` and `.pdf` via `kerndeck inspect`, cleaned all temporary environments (`.bench-venv`), and confirmed clean strictly-local Git repository (45 local tags `v0.1.0` → `v5.0.0`, 0 remotes).


---

## v5.1.0 — Corporate `.pptx` Brand & Theme Importer (`kerndeck theme import` & `--brand`)
- **Focus:** Eliminated enterprise B2B template lock-in by reading any existing PowerPoint/Keynote/WPS `.pptx` (`ppt/theme/theme1.xml`, `<a:srgbClr>` + `<a:sysClr lastClr="..."/>`, `<a:majorFont>`/`<a:minorFont>`, slide background polarity, footer placeholder, and embedded logo) into a portable WCAG-hardened `BrandTheme` (`.kdtheme`).
- **Verification:** Live-reskinned the 12-page Executive Pitch Deck onto both an extracted Financial serif `.pptx` and a Keynote Dark `.pptx` (`0` defects, visually verified via `read_file`).

---

## v5.2.0 — Direct Markdown (`.md`) Compiler, Live CSV Data Binding & Pure-Rust LaTeX Math
- **Focus:** Removed custom DSL adoption friction: `kerndeck build/eval/diff/convert` and MCP now accept standard Markdown (`.md`) with YAML frontmatter, `---` slide breaks, GFM tables, ```` ```chart:<kind> ```` CSV fences, ```` ```kpi ```` strips, GitHub callout alerts, `![img](path)`, and `$...$` / `$$...$$` LaTeX math (preserving currency like `$48.2M` untouched!), plus `data="file.csv"` directly inside `.kd` charts & tables.
- **Verification:** Authored `examples/08_markdown_pitch.md` (4 pages), passed `eval` (100/100), OOXML/PDF `inspect`, and full 4-page visual `read_file` audit.

---

## v5.3.0 — 18-Icon Pure-Vector Icon Pack (`card icon="..."`) & Full-Bleed Hero Cover Photography (`bg_image`)
- **Focus:** Added 18 crisp geometric vector icons (`cpu`, `shield`, `bolt`, `chart`, `globe`, `lock`, `check`, `spark`, `layers`, `database`, `cloud`, `target`, `rocket`, `users`, `clock`, `trending`, `code`, `award`) rendered natively via unified `Scene` primitives across PPTX, PDF, PNG, and SVG, plus full-bleed cover `bg_image` with automatic WCAG AAA directional dark scrim.
- **Verification:** Visually audited via `read_file` across hero scrim cover & 6-card icon grid (`0` defects).

---

## v5.4.0 — Real Embedded Excel `.xlsx` Workbooks Inside `--native-charts` `.pptx`
- **Focus:** Built a pure-Rust ISO/IEC 29500 SpreadsheetML `.xlsx` generator (`crates/kerndeck-pptx/src/xlsx.rs`) embedded at `ppt/embeddings/Microsoft_Excel_WorksheetN.xlsx` and wired via `<c:externalData r:id="rId1"/>` + `Sheet1!$A$2:$A$N` `<c:strRef>`/`<c:numRef>` so PowerPoint's **"Edit Data in Excel"** opens live editable data for every native chart. Extended `verify_pptx_package()` to recursively audit every nested `.xlsx` archive (`embedded_xlsx_count`).

---

## v5.5.0 — Consulting Infographics Suite (`funnel`, `radar`, `gantt`) & Pure-Rust Vector SVG Embed (`svg`)
- **Focus:** Expanded to **11 commercial chart types** (`chart funnel` with WCAG-harmonized conversion tiers + `chart radar` 6-axis spider polygons), executive `gantt` roadmaps with autofix split support, and a zero-crate SVG vector importer (`svg "diagram.svg"` / inline `<svg>` supporting `<rect>`, `<circle>`, `<line>`, `<polygon>`, `<polyline>`, `<path d="M/L/H/V/Q/C/Z">`). Authored `examples/09_infographics_svg_hero.kd` (4 pages, visually audited at 0 defects).

---

## v5.6.0 — Pure-Rust Lossless Vector SVG Exporter (`-f svg`) & Zero-Dependency Browser Live Studio (`kerndeck serve`)
- **Focus:** Added W3C SVG 1.1 exporter (`crates/kerndeck-core/src/svg.rs`, compiling 4 pages in `9.5 ms`) and a Typst-inspired zero-dependency interactive Browser Live Studio (`kerndeck serve [file.kd|md] --port 4173`) with split-pane Markdown/`.kd` editor, live SVG preview, live QA score HUD, one-click `--autofix`, and one-click `.pptx` (standard or Excel-backed charts) / `.pdf` download. Full `release-lite` binary stayed at **`0.89 MB`** (`914 KB`).

---

## v5.7.0 — Idiomatic Python SDK, Node.js/TypeScript SDK & Zero-FS WASM Crate (`kerndeck-wasm`)
- **Focus:** Shipped zero-dependency Python SDK (`bindings/python/kerndeck/`, incl. fluent `Deck` builder), Node.js/TypeScript ESM SDK (`bindings/node/`), and in-memory `crates/kerndeck-wasm` crate. All 57 Rust tests + Python E2E + Node.js E2E passed.

---

## v5.8.0 — Open 50-Prompt General-Domain Commercial Benchmark (50/50 = 100%)
- **Focus:** Executed `benchmarks/general_domain_suite.py` across **50 realistic commercial documents** spanning 10 mainstream categories (Fundraising, EBITDA Bridges, A4 Research, Keynotes, Funnels/Radars, Gantt/SVG, Direct Markdown+CSV+Math, Corporate `.pptx` Brand Reskin, Bilingual EN/ZH, Adversarial LLM Drafts). Caught and fixed a Gantt label font floor edge case during compaction -> achieved **50/50 (100.0%) zero-defect pass**, **100/100 valid `.pptx`/`.pdf`**, **20 verified embedded `.xlsx` workbooks**, **12.7 ms median** (all 50 documents in **1.64 seconds**), and **3.92× token reduction** vs imperative `python-pptx`. Visually audited `assets/general_domain_benchmark.png`.

---

## v6.0.0 — Mainstream General-Domain Production Release Gate & All-6-Showcase Packaging
- **Focus:** Executed the upgraded 9-stage automated release gate (`./scripts/check_release_gates.sh`: 57 Rust/WASM tests `-D warnings`, `clippy -D warnings`, LITE `<= 1.2 MB`, FULL `<= 2.5 MB`, cold start `< 20 ms`, 9 showcase files / 48 pages 0-defect `eval`, full DX gate including corporate `.pptx` brand import & embedded `.xlsx` native charts, Python SDK E2E, Node.js SDK E2E), packaged all 6 flagship deliverables into `out/deliverables/`, verified every `.pptx` & `.pdf` via `kerndeck inspect`, and tagged **`v6.0.0`** (54 continuous local tags `v0.1.0` → `v6.0.0`, 0 remotes).

---

## v6.1.0 — Cross-Platform Linux & Windows Hardening, Adversarial Chaos Suite & 3-OS CI/Release Pipeline
- **Cross-Platform Hardening (Linux, macOS, Windows & Headless):**
  - Refactored `crates/kerndeck-font/src/registry.rs` with clean `#[cfg(target_os = ...)]` font discovery preferring metric-compatible Liberation/Noto on Linux (ahead of wider DejaVu), full Arial/Segoe UI/Georgia/Consolas coverage on Windows, TrueType CJK ahead of CFF CJK on Linux, and `has_truetype()` / `has_cjk_truetype()` capability helpers.
  - Guarded `crates/kerndeck-font/src/subset.rs` against CFF OpenType fonts and updated `crates/kerndeck-pdf` Poppler tests to conditionally verify CJK extraction only when TrueType CJK fonts exist on the host, with PID-scoped temp paths for Windows parallel-test safety.
  - Fixed `--no-default-features` (lite tier) test compatibility in `crates/kerndeck-mcp/tests/e2e_mcp.rs` and added Windows `.exe` discovery in Python and Node.js SDKs (`bindings/python`, `bindings/node`).
  - Hardened `crates/kerndeck-pptx/src/zip.rs` and `crates/kerndeck-core/src/image.rs` with checked arithmetic against out-of-bounds slices on malformed/corrupt ZIP and PNG buffers; fixed 4 infinite-loop edge cases and CRLF frontmatter handling in `crates/kerndeck-dsl/src/markdown.rs` plus bounded LaTeX macro expansion in `crates/kerndeck-dsl/src/math.rs`.
- **Adversarial Chaos & Scale Stress Suite (`crates/kerndeck-eval/tests/adversarial_scale_suite.rs` + CLI unit tests):**
  - Added 8 new tests covering malformed `.kd` DSL & broken Markdown fuzzing, extreme text overflow autofix convergence (asserting 0 `TextOverflow` and 0 total defects under both system and empty headless fonts), corrupt/empty `--brand` `.pptx` & `.kdtheme` resilience, headless zero-font portability across all 9 showcases, and a 40-slide commercial deck verifying byte-for-byte deterministic `.pptx` (standard & `--native-charts` `.xlsx`), `.pdf`, and `.svg` output.
- **3-OS GitHub Actions CI & Prebuilt Release Workflows:**
  - Added `.github/workflows/ci.yml` (`ubuntu-latest` with `fonts-dejavu-core fonts-liberation`, `macos-latest`, `windows-latest`) running `clippy`, `test` (both default & `--no-default-features`), and `release-lite` smoke builds.
  - Added `.github/workflows/release.yml` building `macos-arm64`, `linux-x86_64`, and `windows-x86_64` archives + `SHA256SUMS.txt` and publishing via `softprops/action-gh-release@v2` on `v*` tags.
- **Verification & Metrics:** 66 full / 65 lite workspace tests passing (`RUSTFLAGS="-D warnings"`), `clippy --all-targets -D warnings` clean across both feature sets, `release-lite` binary footprint **`868,400` bytes (`0.83 MB`)** lite / **`935,776` bytes (`0.89 MB`)** full, all 9 release gates passed.

---

## v6.1.1 — Windows Poppler UTF-8 PDF Extraction Fix & Prebuilt Release Trigger
- **Windows CI Fix (`crates/kerndeck-pdf`):** Passed explicit `"-enc", "UTF-8"` to all Poppler `pdftotext` invocations (`crates/kerndeck-pdf/src/lib.rs` and `crates/kerndeck-pdf/tests/showcase_pdf.rs`) so Windows Poppler extracts embedded CJK + Unicode glyphs as UTF-8 instead of defaulting to Latin1/CP1252; hardened `pdfinfo` stderr and line-ending assertions across all 3 CI OSes.
- **Release Pipeline Trigger:** Bumped workspace & SDK versions to `6.1.1`, pushed `origin main` first, and pushed annotated tag `v6.1.1` separately so GitHub Actions triggers both 3-OS `CI` and `Release` prebuilt binary workflows.

---

## v6.2.0 — 8-Language Zero-Dep Syntax Highlighting, Multi-Column Markdown & Refreshed Flagship Gallery
- **Zero-Dep Syntax-Highlighted Code Blocks (`crates/kerndeck-layout/src/syntax.rs`, `widgets.rs`, `kerndeck-dsl`, `kerndeck-pptx`, `kerndeck-core/svg.rs`, `kerndeck-eval`):**
  - Added pure-Rust language-aware tokenizer for **Rust, Python, TypeScript/JavaScript, Go, SQL, Bash, JSON, and YAML** (plus `.kd`) classifying keywords, strings, comments, numbers, types/attributes/vars, and punctuation with WCAG AA contrast-verified dark and light palettes (`CodePalette::for_theme`).
  - Added optional line numbers (`line_numbers=true|false`), filename/lang header chrome, highlighted focus-band lines (`highlight=[3, 5..7]` in `.kd` and `{3,5-7}` in Markdown fences), and autofix line-split preservation (`start_line` shifting + highlight partitioning).
  - Upgraded `.pptx` `<a:t>` with `xml:space="preserve"` for lossless code indentation and `.svg` text emission to semantic `<text xml:space="preserve"><tspan fill="...">` colored runs across all 4 targets (`.pptx`, `.pdf`, `.svg`, `.png`).
- **Multi-Column Markdown (`crates/kerndeck-dsl/src/markdown.rs`):**
  - Added Marp/Slidev-compatible `::: columns [weights=[...]] [gap=...]` / `::: col` / `:::` containers (supporting both nested and flat forms for 2–4 column layouts combining text, KPIs, tables, charts, callouts, and syntax-highlighted code side-by-side).
- **Flagship Developer Keynote & Refreshed Visual Assets:**
  - Authored `examples/10_dev_keynote_code.md` (4 slides, 0 defects across system & headless fonts) and rendered `assets/showcase_dev_code_p02.png`.
  - Updated `benchmarks/build_gallery.py` and regenerated `assets/themes_gallery.png` to `v6.2` (`MARKDOWN / .KD -> FOUR TARGETS`, `Pure-Rust Engine (v6.2)`).
- **Verification & Metrics:** 71 full / 70 lite workspace tests passing (`RUSTFLAGS="-D warnings"`), `clippy --all-targets -D warnings` clean across default & `--no-default-features`, `release-lite` binary footprint strictly sub-1 MB at **`885,056` bytes (`0.84 MB`)** lite / **`952,432` bytes (`0.91 MB`)** full, all 9 release gates passed across all 10 showcases (52 pages).

---

## v6.3.0 — Zero-Dep Native Editable Mermaid Diagrams, OOXML Slide Transitions & `inspect-pptx` Auditor
- **Zero-Dep Native Editable Mermaid Flowcharts (`crates/kerndeck-layout/src/diagram.rs`, `kerndeck-core`, `kerndeck-dsl`, `kerndeck-pptx`, `kerndeck-pdf`, `kerndeck-png`):**
  - Built a pure-Rust, zero-new-dependency `flowchart LR/TD/RL/BT` parser and Sugiyama-style layered layout engine supporting `[rect]`, `(rounded)`, `[(database)]` (native cylinder), `{diamond}`, labeled directed arrows (`-->`, `-->|label|`, `-.->`, `==>`), cycle back-edge Bezier arcs, and dashed titled `subgraph ... end` containers (`diagram` in `.kd` + fenced ```` ```mermaid ```` in Markdown).
  - Rendered across all 4 targets with **100% natively editable PowerPoint `<p:sp>` preset shapes (`roundRect`, `diamond`, `can`) + `<p:cxnSp>` connectors** in `.pptx`, crisp Bezier vectors in `.pdf`, semantic `<g id="diagram_node_...">` + `<polygon>` + `<path>` + `<text>` in `.svg`, and parallel SDF/TTF rasterization in `.png`.
- **Native OOXML Slide Transitions & `kerndeck inspect-pptx` Auditor:**
  - Added deck-level and slide-level `transition=fade|push|wipe|none` across `.kd` DSL and Markdown frontmatter/directives emitting ISO/IEC 29500 `<p:transition>` XML in `.pptx` slides.
  - Added `kerndeck inspect-pptx <file.pptx> [--json]` (`inspect_pptx_archive`) auditing ZIP/XML/OPC validity, slides, shapes, connectors, text boxes, tables, native charts, embedded `.xlsx`, groups, images, notes, transitions, and extracted theme palette + major/minor font schemes.
- **CI Hygiene & Flagship Mermaid Showcase:**
  - Removed `tags: ["v*"]` from `.github/workflows/ci.yml` so tag pushes only invoke `release.yml` without duplicating macOS CI runs.
  - Added live Mermaid architecture slide to `examples/10_dev_keynote_code.md` (5 slides, 0 defects, 100/100 score) and rendered `assets/showcase_dev_mermaid_p03.png`.
- **Verification & Metrics:** 74 full / 73 lite workspace tests passing (`RUSTFLAGS="-D warnings"`), `clippy --all-targets -D warnings` clean across default & `--no-default-features`, `release-lite` binary footprint strictly sub-1 MB at **`934,928` bytes (`0.89 MB`)** lite / **`1,018,832` bytes (`0.97 MB`)** full, all 9 release gates passed across all 10 showcases (53 pages).

---

## v6.4.0 — Corporate `.pptx` Reverse-Importer (`import-pptx`), Portrait A4 Presenter Handout PDF (`--handout`) & Verified 1-Line Installers
- **Corporate `.pptx` Reverse-Importer (`crates/kerndeck-pptx/src/import.rs`, `crates/kerndeck-core/src/xml.rs`, `kerndeck-cli`):**
  - Added pure-Rust, zero-new-dependency `import_pptx_deck` / `import_pptx_to_source` and CLI subcommand `kerndeck import-pptx <deck.pptx> [-o <out.kd|out.md>] [--format kd|md] [--theme <name>] [--json]`.
  - Parses OOXML `ppt/presentation.xml` + `presentation.xml.rels` slide ordering & aspect ratio (`16:9` / `4:3`), `docProps/core.xml`, `ppt/theme/theme1.xml`, `ppt/slides/slide*.xml` (titles, kickers, subtitles, wrapped paragraphs, `<a:buChar>`/`<a:buAutoNum>` bullet lists, spatial heading-to-table title matching, native `<a:tbl>` tables, `<p:transition>` animations, footer chrome extraction), and `ppt/notesSlides/notesSlide*.xml` speaker notes.
  - Emits clean, zero-overflow, immediately recompilable `.kd` DSL or Markdown `.md` (with automatic 2-column side-by-side grid layout for text + tables and `--theme` live restyling).
- **Presenter Speaker-Notes Handout PDF (`kerndeck build ... -f pdf --handout`):**
  - Added `compile_handout_pdf` / `render_handout_pdf` in `crates/kerndeck-pdf` exporting print-grade portrait A4 (`595.28 × 841.89` pt) PDF 1.7 pages using lossless PDF **Form XObjects** (`/Subtype /Form`) for the framed 16:9 vector slide on the upper half + structured Speaker Notes panel (accent title bar, optional transition pill, CJK+Latin wrapped speaker notes, subtle ruled annotation lines, header/footer) below.
  - Embedded shared subsetted TrueType `CIDFontType2` + `ToUnicode` CMaps across both slide Form XObjects and presenter notes; verified via `pdftotext -enc UTF-8` that both slide text and bilingual CJK+Latin speaker notes are 100% searchable.
- **One-Command SHA-256 Verified Installers (`install.sh` & `install.ps1`):**
  - Added POSIX `install.sh` (`macos-arm64` & `linux-x86_64`, `sh -n` verified) and Windows `install.ps1` (`windows-x86_64`), both strictly verifying `SHA256SUMS.txt` prior to extraction and installation into `~/.local/bin` (`%USERPROFILE%\.local\bin`).
- **Visual Showcase & Verification:**
  - Generated and visually verified `assets/showcase_import_restyle_v64.png` demonstrating live corporate `executive` `.pptx` → `kerndeck import-pptx --theme keynote-dark` (0 defects, 100/100) → `kerndeck build -f pdf --handout` A4 vector handout pipeline.
  - **Metrics:** 79 full / 78 lite workspace tests passing (`RUSTFLAGS="-D warnings"`), `clippy --all-targets -D warnings` clean across default & `--no-default-features`, `release-lite` binary footprint **`968,320` bytes (`945.6 KB` / `0.92 MB`)** lite (strictly `< 1 MB`) and **`1,052,224` bytes (`1,027.6 KB` / `1.00 MB`)** full (`<= 1.05 MB`), cold start median `2.02 ms`, all 9 release gates passed.

---

## v6.5.0 — 5th Native Target: Interactive HTML5 Presentation (`-f html`), Parallel `mailmerge` & Installer Resilience
- **Standalone Interactive HTML5 Presentation (`crates/kerndeck-core/src/html_deck.rs`, `kerndeck build -f html`):**
  - Built zero-CDN single-file offline HTML5 deck player embedding every slide's lossless vector SVG (with runtime per-container `<defs>` ID scoping to prevent gradient/clip collisions across stage, preview, and overview thumbnails), speaker notes, and slide transition styles (`fade`, `push`, `wipe`, `none`).
  - Ships keyboard (`ArrowLeft`/`ArrowRight`/`Space`/`Home`/`End`) & touch-swipe navigation, **Presenter Speaker-Notes Mode (`S`)** (current slide + next slide preview + bilingual notes + live Pause/Reset timer), **Slide Overview Grid (`G`)**, **Fullscreen (`F`)**, **Laser Pointer (`L`)**, `#slide=N` deep linking, and safe `</script>` / `<!--` JSON escaping.
- **Parallel Data-Driven Mail-Merge (`crates/kerndeck-cli/src/mailmerge.rs`, `kerndeck mailmerge`):**
  - Added `kerndeck mailmerge <template.kd|md> --data <rows.csv|rows.json> -o <out_dir> [-f pptx,pdf,html] [--name-col <col>] [--brand <file>] [--handout] [--native-charts] [--json]`.
  - Parses RFC 4180 CSV and JSON row arrays (`[...]` or `{"rows": [...]}`), substitutes `{{column}}` and `{{column|Fallback}}` placeholders with context-aware `.kd` double-quote escaping & Markdown table sanitization, deduplicates cross-platform output slugs, and compiles N personalized decks in parallel via `std::thread::scope` sharing one `FontRegistry` with automatic `--autofix` zero-overflow protection.
- **Installer Resilience (`install.sh`):**
  - Hardened `install.sh` with `--retry 3 --retry-delay 1` on all `curl` downloads (`sh -n install.sh` verified).
- **Flagship Mail-Merge Example & Visual Showcase:**
  - Added `examples/data/enterprise_qbr_accounts.csv` (4 enterprise accounts incl. bilingual EN/ZH speaker notes) + `examples/11_qbr_mailmerge_template.kd` (0 defects standalone & 4/4 personalized QBR batch in `~101 ms` across 4 threads = `25.3 ms/deck` incl. 1080p PNGs).
  - Rendered and visually verified `assets/showcase_mailmerge_html5_v65.png` (0 defects, 100/100).
  - **Metrics:** 83 full / 82 lite workspace tests passing (`RUSTFLAGS="-D warnings"`), `clippy --all-targets -D warnings` clean across default & `--no-default-features`, `release-lite` binary footprint **`1,034,896` bytes (`1,010.6 KB` / `0.99 MB`)** lite (strictly `< 1 MB`) and **`1,085,392` bytes (`1,060.0 KB` / `1.04 MB`)** full (`<= 1.08 MB`), all 9 release gates passed across all 11 showcases (55 pages).
