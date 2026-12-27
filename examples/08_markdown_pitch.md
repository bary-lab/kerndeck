---
kind: deck
theme: executive
size: 16:9
title: "KernDeck Direct Markdown Deck"
author: "Product Engineering · Q4 2026"
footer: "DIRECT MARKDOWN -> PPTX + PDF + PNG · ZERO DSL FRICTION"
---

# Write Standard Markdown. Ship Boardroom PPTX & PDF.
从标准 Markdown + CSV + LaTeX 公式一键直出零溢出商业演示稿与矢量研报

Q4 2026 Product Engineering Briefing

---
<!-- kicker: 01 · REVENUE & SCALING -->
# Quarterly ARR Momentum & Unit Efficiency

```kpi
$48.2M | Annualized ARR | +138% YoY | positive
78.4% | Software Gross Margin | +7.2 pts | accent
142% | Net Dollar Retention | Top-Decile | positive
1.7 ms | Engine Cold Start | 298x vs Chrome | accent
```

```chart:bar title="Quarterly ARR Expansion ($M)" unit="M"
Quarter,Enterprise Cloud,Dedicated On-Prem
Q1'26,11.2,14.6
Q2'26,14.8,20.8
Q3'26,18.4,24.2
Q4'26,21.6,26.6
```

---
<!-- kicker: 02 · SCALING LAW & MATH -->
# Throughput Economics & Attention Complexity

| Engine Stack | Binary / Runtime | Cold Start | 12p All-3 Build | Chaos 0-Defect |
| --- | --- | --- | --- | --- |
| KernDeck (Rust) | 0.80 MB | 1.72 ms | 160.7 ms | 12 / 12 (100%) |
| python-pptx | 90.9 MB | 64.1 ms | N/A | 0 / 12 (0%) |
| Chrome Headless | 1,504 MB | 512.8 ms | 568 ms (PDF only) | 0 / 12 (0%) |

$$ \text{Goodput} = \frac{\sum_{i=1}^{N} T_i}{\text{TTFT}_{P99} + \Delta t_{\text{decode}}}, \quad \eta \approx 3.48\times \text{ at } L = 128\text{K} $$

> [!IMPORTANT]
> Effective serving cost scales as $C \propto O(L \cdot d_{\text{kv}})$ when KV prefixes thrash — optical prefix pooling cuts amortized inference cost from $0.78 to **$0.24 / 1M tokens** ($\Delta = -69\%$).

---
<!-- kicker: 03 · DEVELOPER EXPERIENCE -->
# Zero-Ceremony Drop-In Workflow

```rust "pipeline.rs"
// Compile Markdown or .kd directly with deterministic zero-overflow QA
let mut doc = kerndeck_dsl::parse_auto(&markdown_src, Some("deck.md"))?;
kerndeck_dsl::resolve_document_assets(&mut doc);
let scene = kerndeck_layout::layout_document(&doc, &fonts);
let pptx = kerndeck_pptx::compile_pptx(&scene)?;
```

> "Being able to write standard Markdown with CSV charts and LaTeX math — and get an editable PowerPoint with zero clipped Chinese or English text in 38 milliseconds — replaced our entire Playwright cluster."
> — Alex Rivera, Head of AI Platform Engineering
