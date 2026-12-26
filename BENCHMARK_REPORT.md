# KernDeck Same-Machine A/B Benchmark Report

> **Reproducible Local Benchmark (v4.7 / v5.0 Engine)** — Executed on the exact same machine comparing **KernDeck (`release-lite`, pure Rust with multi-core parallel PNG rasterization)** head-to-head against **`python-pptx 1.0.2`**, **`ReportLab 5.2.0`**, and **`Google Chrome 159 Headless` (`--print-to-pdf`)**.
>
> Re-run everything locally via `python benchmarks/run_ab_benchmark.py` (raw JSON persisted in [`benchmarks/results.json`](benchmarks/results.json)).

![KernDeck Same-Machine A/B Benchmark Comparison](assets/benchmark_comparison.png)

---

## 1. Test Environment & Methodology

| Parameter | Value |
| :--- | :--- |
| **Hardware** | Apple M5 (10-core CPU, 24 GB Unified Memory, `arm64`) |
| **Operating System** | macOS 26.3.1 (`arm64`) |
| **Rust Toolchain** | `rustc 1.101.0 (4fe83d837 2026-12-22)` · Profile `release-lite` (`opt-level="z"`, `lto="fat"`, `codegen-units=1`, `strip="symbols"`, `panic="abort"`) |
| **Python Baseline** | Python 3.14.3 (`python-pptx 1.0.2`, `lxml 6.2.1`, `reportlab 5.2.0`, `pillow 13.0.0`) |
| **Browser Baseline** | Google Chrome `159.0.8154.113` (`--headless --disable-gpu --print-to-pdf`) |
| **Measurement Protocol** | Full cold-process CLI invocations (`subprocess.run`) after warmup; medians over 15 runs (cold start), 7 runs (PPTX/PDF), and 5 runs (All-3 including 12× 1080p PNG). |

> **Scope Note:** LibreOffice Headless (`soffice`) and Typst were not installed on this benchmark host; their documented container/runtime footprints (~400–650 MB for LibreOffice Headless, ~35–40 MB for Typst with no `.pptx` output) are cited separately in [`COMPETITOR_ANALYSIS.md`](COMPETITOR_ANALYSIS.md) and clearly distinguished from same-machine measurements below.

---

## 2. Runtime & Binary Footprint on Disk

| Engine / Toolchain | Disk Footprint | Relative to KernDeck Full | External Runtimes Required |
| :--- | ---: | ---: | :--- |
| **KernDeck LITE** (`--no-default-features`: PPTX + PDF + Eval + Diff + MCP) | **0.75 MB** (`785,248 B`) | **0.94×** | **None** (single static-deps native binary) |
| **KernDeck FULL** (`default`: PPTX + Native Charts + PDF + Parallel PNG + Eval + MCP) | **0.80 MB** (`835,504 B`) | **1.00×** | **None** (zero Python, zero Chromium, zero LibreOffice) |
| **ReportLab Stack** (Python 3.14 runtime `56.7 MB` + packages `17.9 MB`) | **74.7 MB** | **94× larger** | CPython + Pillow + ReportLab |
| **python-pptx Stack** (Python 3.14 runtime `56.7 MB` + packages `34.1 MB`) | **90.9 MB** | **114× larger** | CPython + lxml + Pillow + XlsxWriter |
| **Google Chrome** (`/Applications/Google Chrome.app`) | **1,504.4 MB** | **1,888× larger** | Full Blink/V8/Skia browser bundle |

**Hard Target Verification:**
- Full `release-lite` cap (`<= 2.50 MB`): **0.80 MB** (**68% below ceiling**, even with 7 themes, 9 chart types, native OOXML `<c:chartSpace>`, pure-Rust PNG/JPEG embedding, clickable TOC, and multi-core parallel PNG!).
- Lite `release-lite` cap (`<= 1.20 MB`): **0.75 MB** (**38% below ceiling**).

---

## 3. Cold-Start Latency (15-Run Median)

| Engine / Invocation | Median | Min | P95 | Speedup vs KernDeck |
| :--- | ---: | ---: | ---: | :--- |
| **KernDeck CLI (`kerndeck --version`)** | **1.72 ms** | 1.52 ms | 2.35 ms | **Baseline** (11.6× below 20 ms cap) |
| **Chrome `--version` (metadata flag only)** | 13.41 ms | 12.43 ms | 14.73 ms | 7.8× slower |
| **ReportLab (`python -c "import reportlab.pdfgen.canvas"`)** | 36.37 ms | 34.79 ms | 37.85 ms | 21.1× slower |
| **python-pptx (`python -c "import pptx"`)** | 64.14 ms | 62.09 ms | 70.85 ms | 37.3× slower |
| **Chrome Headless Blank PDF Boot (`--print-to-pdf`)** | 512.78 ms | 444.43 ms | 531.85 ms | **298.1× slower** |

*Why KernDeck starts in < 2 ms:* System TrueType/TTC fonts are discovered and parsed **lazily on-demand** per glyph family with an in-memory `RwLock` advance/kerning cache — zero font files are touched at CLI boot.

---

## 4. End-to-End Document Build Throughput & Output Size

### Workload A — 12-Page Bilingual AI Infrastructure Pitch Deck (16:9 Widescreen)
Includes dark gradient cover, 4-KPI hero strips, native bar/hbar/stacked/line/area/donut charts, bilingual CJK+Latin typography, comparison tables, syntax-highlighted code block, timeline, and speaker notes.

| Pipeline | Output Format(s) | Median Build | Min | P95 | Output Size | Speedup |
| :--- | :--- | ---: | ---: | ---: | ---: | :--- |
| **KernDeck (`-f pptx`)** | Editable OOXML `.pptx` | **28.90 ms** | 27.74 ms | 39.96 ms | **54.4 KB** | **3.28× faster** than `python-pptx` |
| **KernDeck (`-f pdf`)** | Vector `.pdf` (subset TTF) | **31.29 ms** | 30.73 ms | 31.80 ms | **176.2 KB** | **18.15× faster** than Chrome PDF |
| **KernDeck (`-f pptx,pdf`)** | **Both `.pptx` + `.pdf`** | **38.37 ms** | 36.78 ms | 41.51 ms | **54.4 + 176.2 KB** | **14.80× faster** than Chrome PDF alone |
| **KernDeck (`-f pptx,pdf,png`)** | `.pptx` + `.pdf` + **12× 1080p Parallel PNG** | **160.67 ms** | 157.49 ms | 169.63 ms | All 3 formats | **3.54× faster than Chrome PDF alone** (5.3× faster than v3.0!) |
| `python-pptx 1.0.2` | `.pptx` only (no layout engine) | 94.67 ms | 92.15 ms | 98.14 ms | 62.3 KB | — |
| `Chrome Headless` | `.pdf` only (no editable PPTX) | 568.03 ms | 522.18 ms | 611.43 ms | 263.0 KB | — |

### Workload B — 6-Page A4 Technical Architecture & Financial Research Report
Includes serif bilingual CJK+Latin typography (Georgia + Songti SC), running headers, source footnotes, financial tables, KPI cards, and vector charts.

| Pipeline | Output Format(s) | Median Build | Min | P95 | Output Size | Speedup |
| :--- | :--- | ---: | ---: | ---: | ---: | :--- |
| **KernDeck (`-f pdf`)** | Vector A4 `.pdf` (subset TTF) | **32.32 ms** | 31.34 ms | 33.37 ms | **188.3 KB** | **5.83× faster** than ReportLab / **18.40×** vs Chrome |
| **KernDeck (`-f pptx,pdf`)** | **Both A4 `.pptx` + `.pdf`** | **35.48 ms** | 34.75 ms | 35.95 ms | **35.8 + 188.3 KB** | **5.31× faster** than ReportLab PDF alone |
| `ReportLab 5.2.0` | `.pdf` only | 188.29 ms | 185.16 ms | 196.42 ms | 122.8 KB | — |
| `Chrome Headless` | `.pdf` only | 594.69 ms | 528.01 ms | 649.25 ms | 149.3 KB | — |

---

## 5. 12-Case AI Chaos Zero-Overflow / Zero-Defect Reliability Benchmark

LLMs routinely emit overflowing bullet lists, giant tables, crowded OKR trackers, waterfall + commentary dumps, microscopic footnotes, and unreadable low-contrast text. We ran the exact same **12 adversarial AI payloads** (totaling **115 initial layout/accessibility defects**) across:
1. **`kerndeck eval --autofix --json`** (real `release-lite` binary)
2. **`python-pptx` fixed-box LLM placement** (no layout measurement, no contrast repair, no auto-split)
3. **`Chrome Headless` fixed `960×540` HTML slides** (audited live via Chromium `--dump-dom` measuring `scrollHeight > clientHeight`, computed `fontSize`, and WCAG 2.1 luminance ratio)

| # | Adversarial AI Payload | Initial Defects | KernDeck `--autofix` Result | Auto-Split Pages | Autofix Time | `python-pptx` | Chrome HTML-to-PDF |
| :-: | :--- | :-: | :--- | :-: | ---: | :-: | :-: |
| 1 | 50 Bilingual Bullets Overflow | 34 | **0 defects (100/100)** | 1 → 4 | 14.2 ms | ❌ Fail | ❌ Clipped (`1292px > 460px`) |
| 2 | 28-Row Giant Financial Table | 1 | **0 defects (100/100)** | 1 → 2 | 10.6 ms | ❌ Fail | ❌ Clipped (`880px > 460px`) |
| 3 | 3,000-Char CJK+Latin Wall | 1 | **0 defects (100/100)** | 1 → 2 | 14.6 ms | ❌ Fail | ❌ Clipped (`1086px > 460px`) |
| 4 | 45-Line Architecture Code Block | 19 | **0 defects (100/100)** | 1 → 2 | 8.4 ms | ❌ Fail | ❌ Clipped (`1163px > 460px`) |
| 5 | Low-Contrast Light WCAG Trap (`1.48:1`) | 1 | **0 defects (100/100)** | 1 → 1 | 3.9 ms | ❌ Fail | ❌ WCAG Fail (`1.48:1`) |
| 6 | Low-Contrast Dark WCAG Trap (`1.31:1`) | 1 | **0 defects (100/100)** | 1 → 1 | 3.3 ms | ❌ Fail | ❌ WCAG Fail (`1.31:1`) |
| 7 | Microscopic 5pt / 6pt Fonts (`scale 0.68`) | 2 | **0 defects (100/100)** | 1 → 1 | 3.5 ms | ❌ Fail | ❌ Tiny Font (`7px`) |
| 8 | 18-Card Crammed 3-Col Grid | 24 | **0 defects (100/100)** | 1 → 2 | 16.8 ms | ❌ Fail | ❌ Clipped (`1395px > 460px`) |
| 9 | 10-Milestone Vertical Timeline | 7 | **0 defects (100/100)** | 1 → 2 | 9.3 ms | ❌ Fail | ❌ Clipped (`777px > 460px`) |
| 10 | Multi-Defect Combo (Overflow + WCAG + 6pt) | 9 | **0 defects (100/100)** | 1 → 2 | 10.4 ms | ❌ Fail | ❌ Overflow + WCAG + Font |
| 11 | 16-Bar KPI Progress Overflow | 9 | **0 defects (100/100)** | 1 → 2 | 3.6 ms | ❌ Fail | ❌ Clipped (`828px > 460px`) |
| 12 | Waterfall + Dense Commentary Overflow | 7 | **0 defects (100/100)** | 1 → 2 | 4.6 ms | ❌ Fail | ❌ Clipped (`674px > 460px`) |
| | **TOTAL ZERO-DEFECT PASS RATE** | **115 → 0** | **12 / 12 (100.0%)** | — | **3.3–16.8 ms** | **0 / 12 (0.0%)** | **0 / 12 (0.0%)** |

### Visual Proof: `kerndeck eval --autofix` Before vs. After

![KernDeck Autofix Before and After Visual Comparison](assets/autofix_before_after.png)

*In a single `< 10 ms` pass, KernDeck detects the 1.42:1 pale-gray WCAG contrast failure, raises the 6pt disclaimer above the 10pt boardroom floor, and performs weight-aware semantic splitting so Part 1 keeps the repaired disclaimer + bullets 1–5 while Part 2 carries bullets 6–10 with balanced whitespace and zero footer collision.*
