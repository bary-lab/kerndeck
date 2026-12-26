# Competitor Analysis & Architectural Differentiation — KernDeck

> **Prepared:** December 2026 | **Product:** `kerndeck` (Pure-Rust AI-Native Commercial Presentation & Research Report Typesetting Engine)

---

## 1. Executive Summary

AI coding and productivity agents generate millions of business pitch decks, product keynotes, and technical/financial research reports every day — yet the underlying document generation stack remains fractured across two broken extremes:

1. **Coordinate-blind OOXML builders** (`python-pptx`, `PptxGenJS`, early Rust PPTX crates) that emit editable `.pptx` files but have **no typography metrics, no layout engine, and no PDF/PNG renderer**. LLMs must guess box heights by character counts, resulting in rampant text overflow, clipped CJK paragraphs, colliding elements, and requiring a 500 MB–1 GB LibreOffice installation just to preview or export a PDF.
2. **Heavy browser or academic stacks** (`Puppeteer`/`Playwright`, `Marp`, `Slidev`, `WeasyPrint`, `Typst`, `Gamma`) that either ship **300–600 MB headless Chromium runtimes** with 1–3 s cold starts and brittle rasterized `.pptx` conversions, or—in the case of **Typst**—excel at academic/LaTeX-grade PDF papers while lacking native editable `.pptx` output, business chart primitives, and an AI-native layout QA/auto-repair loop.

**KernDeck's Breakthrough:** A single, sub-2.5 MB pure-Rust binary (and sub-1.2 MB `lite` tier) with **zero Python, zero Chromium, zero LibreOffice**, cold start **< 20 ms**, combining:
- **Real TrueType/OpenType glyph measurement** (Latin + CJK mixed typography, kerning, UAX #14 + CJK kinsoku line breaking)
- **Deterministic Flexbox & Grid layout** over a unified Display List
- **Lossless 3-target native compilation** from one compact `< 1,000`-token declarative DSL:
  1. Native editable **OOXML `.pptx`** (PowerPoint / Keynote / WPS)
  2. Print-grade vector **`.pdf`** with embedded subsetted TrueType CIDFonts (full searchable CJK + Latin)
  3. High-resolution **`.png`** review renders via an embedded analytical anti-aliased 2D + TTF outline rasterizer
- **AI-Native Closed Loop**: Slim 5-tool MCP stdio server + exact geometric/WCAG `eval --autofix` solver that guarantees **0 layout defects** (auto-remediating overflow, overlaps, margin violations, illegible font sizes, WCAG contrast failures, and smart multi-page/slide splitting).

---

## 2. Deep Competitor Breakdown

### 2.1 Legacy & Server-Side Document Engines

| Tool | Language / Runtime | Native `.pptx` | Native `.pdf` | Native `.png` | Text Metrics & Auto-Layout | Cold Start | Footprint / Runtime | Key Pain Points for AI Decks & Reports |
| :--- | :--- | :---: | :---: | :---: | :--- | :---: | :---: | :--- |
| **python-pptx** | Python + lxml | Yes (Editable) | **No** | **No** | **None** — manual absolute inches/EMU | ~40–80 ms (+ Python) | ~80–150 MB (Python + deps) | Zero font measurement; LLM text overflows boxes constantly; needs LibreOffice (~700 MB+) for PDF/PNG preview. |
| **LibreOffice Headless** | C++ Office Suite | Convert only | Convert only | Via PDF+poppler | Full suite (non-deterministic across fonts) | **1,500–5,000 ms** | **500 MB – 1.2 GB** | Massive container bloat, 200–400 MB RAM per process, single-instance lock hazards, font substitution drift. |
| **Puppeteer / Playwright** | Node/Python + Chromium | **No** | Yes (Print-to-PDF) | Yes | Full CSS Flexbox/Grid + JS | **1,000–3,000 ms** | **350–650 MB** | Huge Chromium binary, 200–400+ MB RAM, cannot output native editable `.pptx`, complex pagination rules for decks. |
| **WeasyPrint** | Python + Cairo + Pango | **No** | Yes | Via Cairo/Poppler | CSS Paged Media (`@page`) | ~150–300 ms | ~120–220 MB (native libs) | PDF only (no `.pptx`), heavy C library chain (`libpango`, `libcairo`, `glib`), slow on large reports, no slide QA loop. |
| **ReportLab** | Python (+ C accel) | **No** | Yes | Optional | Platypus flowables (imperative) | ~20–60 ms | ~60–120 MB | PDF only, imperative verbose Python code (high LLM token cost), clunky CJK setup, dated aesthetics out of the box. |

### 2.2 Modern Presentation & Typesetting Competitors

| Tool | Architecture | Native `.pptx` | Native `.pdf` | Native `.png` | Overflow / QA Engine | Binary / Install Size | Key Limitations |
| :--- | :--- | :---: | :---: | :---: | :--- | :---: | :--- |
| **Typst** (+ Touying / Polylux) | Rust markup compiler | **No** | **Yes (Best-in-class)** | Yes | Compiler warnings; manual redesign required | ~15–20 MB binary | Academic/paper-first; **no native editable `.pptx`** (executives & clients demand `.pptx`), no commercial chart widgets or WCAG/overlap `--autofix`. |
| **Marp** (`marp-cli`) | Node.js + Markdown + Chromium | Via Chromium conversion | Via Chromium | Via Chromium | CSS clipping; no collision detection | ~350–500 MB (w/ Chrome) | PPTX export frequently rasterizes CSS grids/shadows or shifts alignments; relies on external Chromium. |
| **Slidev** | Node.js + Vue + Vite + Playwright | Snapshot / partial | Via Playwright | Via Playwright | Manual CSS/Vue tuning | ~400–700 MB (`node_modules` + browser) | Full web dev project per deck; heavy runtime; poor native PowerPoint editability. |
| **Gamma** | SaaS Web App (fluid cards) | Lossy export | Yes (Cloud) | Cloud | Responsive web cards; **high PPTX overflow risk** | Cloud SaaS (Closed) | Not local/offline/deterministic; responsive web cards break, clip, or flatten into images when mapped to static 16:9 `.pptx` slides. |
| **PptxGenJS** | JavaScript / Node.js | Yes (Editable) | **No** | **No** | Manual coordinate math | ~40–100 MB (Node runtime) | Same blind-placement problem as `python-pptx`; no real glyph measurement, no PDF/PNG preview, no collision detection. |

### 2.3 Emerging Rust Ecosystem Crates (2025–2026)

| Crate / Project | Focus | Gaps Filled by KernDeck |
| :--- | :--- | :--- |
| **`ppt-rs` / `pptxboss`** | Pure-Rust OOXML `.pptx` read/write | Low-level/Markdown OOXML builders without unified Flexbox/Grid layout, print-grade CJK PDF subsetting, native PNG rasterizer, or iterative WCAG/collision `--autofix`. |
| **`krilla` / `printpdf` / `prismpdf`** | Pure-Rust PDF generation | PDF-only; cannot emit native editable `.pptx` decks or perform cross-format slide QA. |
| **`deckwright` / `deckcraft`** | PPTX editing / MCP tooling | Heavier dependency footprints or focused on manual/imperative slide manipulation rather than a sub-2.5 MB unified deck + research-report typesetting compiler with deterministic 0-overflow guarantees. |

---

## 3. Why AI-Generated Decks Fail Today (Root Cause Analysis)

When an LLM generates a presentation via `python-pptx`, `PptxGenJS`, or HTML/CSS:
1. **The Blind-Height Fallacy:** LLMs estimate line wrapping as `chars / 40`, ignoring proportional Latin widths (`i` vs `W`), CJK full-width glyphs (2× Latin width), font weight expansion (Bold is 8–12% wider), kerning, and CJK line-break prohibitions (kinsoku: never start a line with `，。！？）】`).
2. **Silent Overlap & Margin Creep:** Absolute coordinates `(x, y, w, h)` never reflow when a bullet expands from 2 lines to 4 lines — cards collide with footers, chart legends overlap axis ticks, and tables spill off the slide edge.
3. **The Preview Bottleneck:** Without a built-in rasterizer, an AI agent cannot *see* or *measure* the rendered result without spinning up Chromium or LibreOffice (350–900 MB, 2–5 s per render).
4. **Editability vs. Fidelity Trap:** HTML-to-PDF looks great but cannot be handed to an investment committee or VP as an editable `.pptx`; raw OOXML is editable but looks ugly and broken.

---

## 4. KernDeck's Differentiation Matrix

| Capability | Legacy Stack (`python-pptx` + LibreOffice) | Browser Stack (Playwright / Marp / Slidev) | Academic Stack (Typst) | **KernDeck (Pure Rust)** |
| :--- | :--- | :--- | :--- | :--- |
| **Single Binary Size** | ~800 MB+ stack | ~450 MB+ stack | ~15–20 MB | **<= 2.5 MB full / <= 1.2 MB lite** |
| **Cold Start** | 1,500–5,000 ms | 1,000–3,000 ms | ~20–40 ms | **< 20 ms (target ~3–8 ms)** |
| **Editable Native `.pptx`** | Yes | Lossy / Rasterized | **No** | **Yes (Native OOXML shapes, tables, Latin+EA runs)** |
| **Vector Print `.pdf` (CJK+Latin)** | Via LibreOffice | Yes | **Yes** | **Yes (Embedded subsetted TrueType CIDFontType2)** |
| **Built-in `.png` Audit Render** | Via LibreOffice + Poppler | Yes | Yes | **Yes (Pure-Rust analytical AA + TTF rasterizer)** |
| **True Glyph Metrics & Auto-Layout** | **No** | Yes (CSS) | Yes | **Yes (Flexbox + Grid + ttf-parser + CJK kinsoku)** |
| **Built-in Business Charts & Widgets** | Manual XML | Needs JS libs | Community pkgs | **Native vector charts, KPI, matrix, timeline, code** |
| **AI Layout QA + `--autofix` (0 Defects)** | **No** | **No** | Warnings only | **Yes (Overflow, overlap, margin, font floor, WCAG, smart split)** |
| **AI DSL Token Budget** | Verbose Python (~3k+ spec) | HTML/CSS/Vue | Medium | **< 1,000-token compact DSL + Slim 5-tool MCP** |

---

## 5. Strategic Design Principles for KernDeck

1. **Two-Dependency Discipline:** Rely solely on `ttf-parser` (font parsing & vector outlines) and `miniz_oxide` (Deflate/Zlib for ZIP, PDF, and PNG). Hand-craft the DSL parser, JSON codec, Flexbox/Grid solver, TrueType subsetter, OOXML compiler, PDF writer, and analytical AA rasterizer in idiomatic safe Rust.
2. **Single Source of Geometric Truth:** All three backends (`.pptx`, `.pdf`, `.png`) render the **exact same** laid-out `Scene` (`Rect`, positioned lines, vector paths, charts, theme tokens) measured with the **exact same** font engine.
3. **Zero-Defect Guarantee:** Every deck or report can pass through `kerndeck eval --autofix`, which detects every geometric, typographic, and WCAG defect and deterministically repairs it (contrast adjustment → typographic/gap tuning → grid reflow → smart slide/page splitting) until `defects == 0`.
4. **Designer-First Aesthetics:** Ship 5 consulting-grade and Silicon Valley keynote themes (`executive`, `keynote-dark`, `editorial`, `venture`, `ivory`) with optical whitespace, crisp typographic hierarchy, subtle elevation shadows, and publication-grade data visualization.

---

## 6. Post-Build Empirical Validation (Same-Machine A/B Confirmation)

Following full implementation through `v2.4.0`, every differentiation hypothesis above was verified empirically on **Apple M5 (macOS 26.3.1)** (see [`BENCHMARK_REPORT.md`](BENCHMARK_REPORT.md) for raw data and reproducible scripts):

- **Binary Size Target (`<= 2.5 MB` full / `<= 1.2 MB` lite):** Achieved **`0.70 MB`** (`735,456 B`) full and **`0.67 MB`** (`702,192 B`) lite — **132× smaller** than `python-pptx` (`92.8 MB` runtime stack) and **2,146× smaller** than Chrome (`1,504.4 MB`).
- **Cold-Start Target (`< 20 ms`):** Achieved **`1.83 ms`** isolated median (**`4.36 ms`** full-suite median) vs `127.1 ms` (`python-pptx`) and `734.7 ms` (Chrome Headless blank PDF boot).
- **Throughput & Dual-Output Advantage:** Compiles a 12-page bilingual Pitch Deck to **both** editable `.pptx` (`53.8 KB`) and subsetted CJK+Latin vector `.pdf` (`175.0 KB`) simultaneously in **`47.2 ms`** (`32.2 ms` `.pptx` only — **4.34× faster** than `python-pptx`; `38.3 ms` `.pdf` only — **18.65× faster** than Chrome PDF).
- **Zero-Overflow AI Reliability:** Achieved **10 / 10 (100.0%)** zero-defect convergence across 10 adversarial AI failure cases (`99 → 0` defects in `4.3–19.4 ms`) vs **0 / 10 (0.0%)** for both fixed-box `python-pptx` and fixed-viewport Chrome HTML-to-PDF.
