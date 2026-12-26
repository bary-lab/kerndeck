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

