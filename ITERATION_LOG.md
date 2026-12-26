# KernDeck Iteration Log

Tracking every local milestone, architectural decision, quantitative metric, test/clippy gate, and visual audit across KernDeck's autonomous development cycle.

---

## v0.1.0 — Project Initialization, Competitor Research & `kerndeck-core`
- **Focus:** Competitive landscape dissection (`COMPETITOR_ANALYSIS.md`), product naming (`kerndeck`), ultra-lean workspace setup (`release-lite` profile), and foundational `kerndeck-core` crate.
- **Key Deliverables:**
  - `COMPETITOR_ANALYSIS.md` covering `python-pptx`, LibreOffice Headless, Puppeteer/Playwright, WeasyPrint, ReportLab, Typst, Marp, Slidev, Gamma, PptxGenJS, and 2025–2026 Rust crates.
  - `kerndeck-core`: Color algebra + exact WCAG 2.1 relative luminance & contrast ratio solver, geometric primitives (`Rect`, `Edges`, `Radius`, `Point`), unified DisplayList (`Scene`, `PageScene`, `DrawCmd`, `SemanticBox`), zero-dependency JSON parser/writer (for MCP & QA reports), IEEE CRC32, and `miniz_oxide` raw-deflate / zlib compression utilities.
- **Verification:** `RUSTFLAGS="-D warnings" cargo test --workspace` & `cargo clippy --workspace --all-targets -- -D warnings`.
