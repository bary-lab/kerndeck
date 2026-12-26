# KernDeck Same-Machine A/B Benchmark Report

> **Reproducible Local Benchmark** — Executed on the exact same machine comparing **KernDeck (`release-lite`, pure Rust)** head-to-head against **`python-pptx 1.0.2`**, **`ReportLab 5.2.0`**, and **`Google Chrome 159 Headless` (`--print-to-pdf`)**.
>
> Re-run everything locally via `.bench-venv/bin/python benchmarks/run_ab_benchmark.py` (raw JSON persisted in [`benchmarks/results.json`](benchmarks/results.json)).

![KernDeck Same-Machine A/B Benchmark Comparison](assets/benchmark_comparison.png)

---

## 1. Test Environment & Methodology

| Parameter | Value |
| :--- | :--- |
| **Hardware** | Apple M5 (10-core CPU, 24 GB Unified Memory, `arm64`) |
| **Operating System** | macOS 26.3.1 (`Build 25D2128`) |
| **Rust Toolchain** | `rustc 1.101.0 (4fe83d837 2026-12-22)` · Profile `release-lite` (`opt-level="z"`, `lto="fat"`, `codegen-units=1`, `strip="symbols"`, `panic="abort"`) |
| **Python Baseline** | Python 3.14.3 (`python-pptx 1.0.2`, `lxml 6.2.1`, `reportlab 5.2.0`, `pillow 13.0.0`) |
| **Browser Baseline** | Google Chrome `159.0.8154.113` (`--headless --disable-gpu --print-to-pdf`) |
| **Measurement Protocol** | Full cold-process CLI invocations (`subprocess.run`) after warmup; medians over 15 runs (cold start) and 7 runs (end-to-end builds). |

> **Scope Note:** LibreOffice Headless (`soffice`) and Typst were not installed on this benchmark host; their documented container/runtime footprints (~400–650 MB for LibreOffice Headless, ~35–40 MB for Typst with no `.pptx` output) are cited separately in [`COMPETITOR_ANALYSIS.md`](COMPETITOR_ANALYSIS.md) and clearly distinguished from same-machine measurements below.

---

## 2. Runtime & Binary Footprint on Disk

| Engine / Toolchain | Disk Footprint | Relative to KernDeck Full | External Runtimes Required |
| :--- | ---: | ---: | :--- |
| **KernDeck LITE** (`--no-default-features`: PPTX + PDF + Eval + MCP) | **0.67 MB** (`702,192 B`) | **0.95×** | **None** (single static-deps native binary) |
| **KernDeck FULL** (`default`: PPTX + PDF + PNG + Eval + Inspect + MCP) | **0.70 MB** (`735,456 B`) | **1.00×** | **None** (zero Python, zero Chromium, zero LibreOffice) |
| **ReportLab Stack** (Python 3.14 runtime `56.7 MB` + packages `19.2 MB`) | **76.0 MB** | **108× larger** | CPython + Pillow + ReportLab |
| **python-pptx Stack** (Python 3.14 runtime `56.7 MB` + packages `36.1 MB`) | **92.8 MB** | **132× larger** | CPython + lxml + Pillow + XlsxWriter |
| **Google Chrome** (`/Applications/Google Chrome.app`) | **1,504.4 MB** | **2,146× larger** | Full Blink/V8/Skia browser bundle |

**Hard Target Verification:**
- Full `release-lite` cap (`<= 2.50 MB`): **0.70 MB** (**72% below ceiling**).
- Lite `release-lite` cap (`<= 1.20 MB`): **0.67 MB** (**44% below ceiling**).

---

## 3. Cold-Start Latency (15-Run Median)

| Engine / Invocation | Median | Min | P95 | Speedup vs Baseline |
| :--- | ---: | ---: | ---: | :--- |
| **KernDeck CLI (`kerndeck --version`, isolated gate run)** | **1.83 ms** | 1.65 ms | 2.64 ms | **Baseline** (< 20 ms cap) |
| **KernDeck CLI (`kerndeck --version`, full suite run)** | **4.36 ms** | 4.08 ms | 5.47 ms | **Baseline** |
| **Chrome `--version` (metadata flag only)** | 40.94 ms | 29.14 ms | 117.70 ms | 9.4× slower |
| **ReportLab (`python -c "import reportlab.pdfgen.canvas"`)** | 110.07 ms | 59.38 ms | 360.65 ms | 25.2× slower |
| **python-pptx (`python -c "import pptx"`)** | 127.14 ms | 106.27 ms | 519.41 ms | 29.2× slower |
| **Chrome Headless Blank PDF Boot (`--print-to-pdf`)** | 734.72 ms | 577.71 ms | 1,657.20 ms | **168.5× slower** |

*Why KernDeck starts in < 5 ms:* System TrueType/TTC fonts are discovered and parsed **lazily on-demand** per glyph family with an in-memory `RwLock` advance/kerning cache — zero font files are read at CLI boot.

---

## 4. End-to-End Document Build Throughput & Output Size

### Workload A — 12-Page Bilingual AI Infrastructure Pitch Deck (16:9 Widescreen)
Includes dark gradient cover, 4-KPI hero strips, native bar/line/pie charts, bilingual CJK+Latin typography, comparison tables, code block, timeline, and speaker notes.

| Pipeline | Output Format(s) | Median Build | Min | P95 | Output Size | Speedup |
| :--- | :--- | ---: | ---: | ---: | ---: | :--- |
| **KernDeck (`-f pptx`)** | Editable OOXML `.pptx` | **32.23 ms** | 31.62 ms | 39.06 ms | **53.8 KB** | **4.34× faster** than `python-pptx` |
| **KernDeck (`-f pdf`)** | Vector `.pdf` (subset TTF) | **38.31 ms** | 37.75 ms | 38.84 ms | **175.0 KB** | **18.65× faster** than Chrome PDF |
| **KernDeck (`-f pptx,pdf`)** | **Both `.pptx` + `.pdf`** | **47.16 ms** | 45.19 ms | 50.06 ms | **53.8 + 175.0 KB** | **15.15× faster** than Chrome PDF alone |
| **KernDeck (`-f pptx,pdf,png`)** | `.pptx` + `.pdf` + **12× 1080p PNG** | **847.75 ms** | 817.99 ms | 850.87 ms | 3 formats total | Zero browser / zero Poppler needed |
| `python-pptx 1.0.2` | `.pptx` only (no layout engine) | 139.86 ms | 134.45 ms | 145.40 ms | 62.3 KB | — |
| `Chrome Headless` | `.pdf` only (no editable PPTX) | 714.46 ms | 659.10 ms | 822.87 ms | 263.0 KB | — |

### Workload B — 6-Page A4 Technical Architecture & Financial Research Report
Includes serif bilingual CJK+Latin typography (Georgia + Songti SC), running headers, financial tables, KPI cards, and vector charts.

| Pipeline | Output Format(s) | Median Build | Min | P95 | Output Size | Speedup |
| :--- | :--- | ---: | ---: | ---: | ---: | :--- |
| **KernDeck (`-f pdf`)** | Vector A4 `.pdf` (subset TTF) | **38.47 ms** | 35.55 ms | 44.21 ms | **176.3 KB** | **6.40× faster** than ReportLab / **18.63×** vs Chrome |
| **KernDeck (`-f pptx,pdf`)** | **Both A4 `.pptx` + `.pdf`** | **46.36 ms** | 45.19 ms | 47.52 ms | **34.9 + 176.3 KB** | **5.31× faster** than ReportLab PDF alone |
| `ReportLab 5.2.0` | `.pdf` only | 246.05 ms | 233.95 ms | 256.91 ms | 122.8 KB | — |
| `Chrome Headless` | `.pdf` only | 716.53 ms | 683.85 ms | 792.47 ms | 149.3 KB | — |

---

## 5. 10-Case AI Chaos Zero-Overflow / Zero-Defect Reliability Benchmark

LLMs routinely emit overflowing bullet lists, giant tables, microscopic footnotes, and unreadable low-contrast text. We ran the exact same **10 adversarial AI payloads** (totaling **99 initial layout/accessibility defects**) across:
1. **`kerndeck eval --autofix --json`** (real `release-lite` binary)
2. **`python-pptx` fixed-box LLM placement** (no layout measurement, no contrast repair, no auto-split)
3. **`Chrome Headless` fixed `960×540` HTML slides** (audited live via Chromium `--dump-dom` measuring `scrollHeight > clientHeight`, computed `fontSize`, and WCAG 2.1 luminance ratio)

| # | Adversarial AI Payload | Initial Defects | KernDeck `--autofix` Result | Auto-Split Pages | Autofix Time | `python-pptx` | Chrome HTML-to-PDF |
| :-: | :--- | :-: | :--- | :-: | ---: | :-: | :-: |
| 1 | 50 Bilingual Bullets Overflow | 34 | **0 defects (100/100)** | 1 → 4 | 19.4 ms | ❌ Fail | ❌ Clipped (`1292px > 460px`) |
| 2 | 28-Row Giant Financial Table | 1 | **0 defects (100/100)** | 1 → 2 | 13.8 ms | ❌ Fail | ❌ Clipped (`880px > 460px`) |
| 3 | 3,000-Char CJK+Latin Wall | 1 | **0 defects (100/100)** | 1 → 2 | 18.3 ms | ❌ Fail | ❌ Clipped (`1086px > 460px`) |
| 4 | 45-Line Architecture Code Block | 19 | **0 defects (100/100)** | 1 → 2 | 9.5 ms | ❌ Fail | ❌ Clipped (`1163px > 460px`) |
| 5 | Low-Contrast Light WCAG Trap (`1.48:1`) | 1 | **0 defects (100/100)** | 1 → 1 | 4.6 ms | ❌ Fail | ❌ WCAG Fail (`1.48:1`) |
| 6 | Low-Contrast Dark WCAG Trap (`1.31:1`) | 1 | **0 defects (100/100)** | 1 → 1 | 4.3 ms | ❌ Fail | ❌ WCAG Fail (`1.31:1`) |
| 7 | Microscopic 5pt / 6pt Fonts (`scale 0.68`) | 2 | **0 defects (100/100)** | 1 → 1 | 4.5 ms | ❌ Fail | ❌ Tiny Font (`7px`) |
| 8 | 18-Card Crammed 3-Col Grid | 24 | **0 defects (100/100)** | 1 → 2 | 18.3 ms | ❌ Fail | ❌ Clipped (`1395px > 460px`) |
| 9 | 10-Milestone Vertical Timeline | 7 | **0 defects (100/100)** | 1 → 2 | 11.4 ms | ❌ Fail | ❌ Clipped (`777px > 460px`) |
| 10 | Multi-Defect Combo (Overflow + WCAG + 6pt) | 9 | **0 defects (100/100)** | 1 → 3 | 10.6 ms | ❌ Fail | ❌ Overflow + WCAG + Font |
| | **TOTAL ZERO-DEFECT PASS RATE** | **99 → 0** | **10 / 10 (100.0%)** | — | **4.3–19.4 ms** | **0 / 10 (0.0%)** | **0 / 10 (0.0%)** |

### Visual Proof: `kerndeck eval --autofix` Before vs. After

![KernDeck Autofix Before and After Visual Comparison](assets/autofix_before_after.png)

*In a single `< 10 ms` pass, KernDeck detects the 1.42:1 pale-gray WCAG contrast failure, raises the 6pt disclaimer above the 10pt boardroom floor, and performs weight-aware semantic splitting so Part 1 keeps the repaired disclaimer + bullets 1–5 while Part 2 carries bullets 6–10 with balanced whitespace and zero footer collision.*
