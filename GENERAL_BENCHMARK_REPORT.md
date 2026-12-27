# KernDeck 50-Prompt General-Domain Commercial Benchmark

> **End-to-End Mainstream Stress Test** — 50 distinct business documents across **10 mainstream commercial categories**, each compiled simultaneously into **OOXML `.pptx`** (with embedded Excel `.xlsx` workbooks on native charts), **vector `.pdf`**, and **scalable `.svg`**, audited by `kerndeck eval` and `kerndeck inspect`.
>
> Re-run locally via `python3 benchmarks/general_domain_suite.py` (raw telemetry in [`benchmarks/general_50_results.json`](benchmarks/general_50_results.json)).

![KernDeck 50-Prompt General-Domain Commercial Benchmark](assets/general_domain_benchmark.png)

## Headline Results (50 Mainstream Business Documents)

| Metric | KernDeck v6 (`release-lite`) |
| :--- | :--- |
| **Zero-Defect Pass Rate (`eval == 0`)** | **50 / 50 (100.0%)** |
| **Strict OOXML `.pptx` Compliance (`inspect`)** | **50 / 50 (100.0%)** |
| **Strict PDF 1.7 Compliance (`inspect`)** | **50 / 50 (100.0%)** |
| **Embedded Excel `.xlsx` Native Charts Verified** | **20 workbooks** (recursively ZIP+XML audited) |
| **Median 3-Target Build Latency (`.pptx` + `.pdf` + `.svg`)** | **12.7 ms** (P95: **35.5 ms**, all 50 docs in **1.64 s**) |
| **Average AI Source Token Budget** | **226 tokens/doc** (**3.92× more compact** than imperative `python-pptx` scripts) |

## Category Breakdown (10 Mainstream Commercial Workflows)

| Category | Prompts | Zero-Defect Pass | Median Build (PPTX+PDF+SVG) | Avg Source Tokens | Embedded `.xlsx` Charts |
| :--- | :-: | :-: | ---: | ---: | :-: |
| Fundraising Pitch Decks | 5 | **5/5 (100%)** | **12.5 ms** | 197 tok | 5 |
| Board & EBITDA Bridges | 5 | **5/5 (100%)** | **13.2 ms** | 216 tok | 0 |
| A4 Research Reports | 5 | **5/5 (100%)** | **13.3 ms** | 245 tok | 5 |
| Product Launch Keynotes | 5 | **5/5 (100%)** | **11.8 ms** | 215 tok | 0 |
| Funnels & Radar Infographics | 5 | **5/5 (100%)** | **11.4 ms** | 165 tok | 0 |
| Gantt & SVG Architecture | 5 | **5/5 (100%)** | **11.1 ms** | 248 tok | 0 |
| Direct Markdown + CSV + Math | 5 | **5/5 (100%)** | **11.7 ms** | 149 tok | 5 |
| Corporate PPTX Brand Reskin | 5 | **5/5 (100%)** | **19.2 ms** | 183 tok | 5 |
| Bilingual EN/ZH Briefings | 5 | **5/5 (100%)** | **35.5 ms** | 245 tok | 0 |
| Adversarial LLM Drafts | 5 | **5/5 (100%)** | **11.7 ms** | 400 tok | 0 |
