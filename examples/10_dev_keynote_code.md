---
kind: deck
theme: keynote-dark
size: 16:9
title: "KernDeck v6.3 Developer Keynote"
author: "KernDeck Systems Team · 2026"
footer: "KERNDECK v6.3 · DEVELOPER KEYNOTE"
transition: fade
---

# KernDeck v6.3 Developer Keynote
Pure-Markdown multi-column slides, native editable Mermaid flowcharts, 8-language syntax highlighting, and deterministic `.pptx` / `.pdf` / `.svg` / `.png` compilation in a single `< 1 MB` binary.

---
<!-- kicker: 01 · MULTI-COLUMN CODE & PYTHON SDK | notes: Highlight zero-copy Rust layout paired with the 3-line Python drop-in SDK. -->
# Zero-Copy Rust Core + 3-Line Python SDK

::: columns weights=[1.12, 0.88] gap=14
::: col
```rust {4,6-8} title="pipeline.rs" size=9.2
use kerndeck_dsl::parse_auto;
use kerndeck_eval::autofix_document;

pub fn compile_deck(src: &str) -> Result<Vec<u8>, String> {
    let doc = parse_auto(src, Some("keynote.md"))?;
    let fixed = autofix_document(&doc, &fonts);
    let scene = layout_document(&fixed.document, &fonts);
    compile_pptx_with_options(&scene, &opts) // 100% OOXML
}
```

```kpi
8 Langs | Syntax Tokenizer | Zero External Crates | accent
100% | WCAG AA Verified | Dark + Light Palettes | positive
```
:::
::: col
```python {3-6} title="generate.py" size=9.2
import kerndeck

res = kerndeck.build(
    "keynote.md",
    out_dir="dist",
    formats=("pptx", "pdf", "svg"),
    native_charts=True,
)
print(res["eval"]["score"])  # 100
```

> [!TIP]
> **All 4 Targets in Sync:** Syntax token colors, focus bands, and line numbers render natively in editable PowerPoint `<a:r>` runs, vector PDF, SVG `<tspan>`, and parallel PNG.
:::
:::

---
<!-- kicker: 02 · NATIVE EDITABLE MERMAID ARCHITECTURE | transition: push | notes: Every node and connector in this Mermaid diagram is natively editable inside PowerPoint and Keynote! -->
# Zero-Dep Editable Mermaid Diagrams Across 4 Targets

```mermaid title="KernDeck Zero-Overflow Compilation & Autofix Pipeline" height=260
flowchart LR
  subgraph Input["Declarative Authoring"]
    A[Markdown / .kd] -->|Parse| B(Unified AST)
  end
  subgraph Engine["Pure-Rust Layout & QA"]
    B -->|Sugiyama + Flex| C(Display Scene)
    C -->|Check| D{0 Defects?}
    D -.->|Autofix| B
  end
  D -->|Pass| E[(OOXML + PDF)]
  D ==>|Live| F(SVG + PNG)
```

```kpi
100% | Editable PPTX Shapes | Native <p:sp> + Connectors | accent
0 Deps | Pure-Rust Sugiyama | Zero Graphviz / Puppeteer | positive
4 Targets | PPTX · PDF · SVG · PNG | Deterministic Output | accent
```

---
<!-- kicker: 03 · LIVE SQL TELEMETRY & BENCHMARKS | transition: wipe -->
# Sub-20ms SQL Telemetry & Native Charts

::: columns weights=[1.08, 0.92] gap=14
::: col
```sql {2,5-7} title="latency_p99.sql" size=9.0
-- Real-time deck compilation latency audit
SELECT engine, COUNT(*) AS runs,
       ROUND(AVG(compile_ms), 1) AS avg_ms,
       MAX(binary_mb) AS footprint_mb
FROM render_benchmarks
WHERE zero_defects = TRUE
  AND target IN ('pptx', 'pdf', 'svg')
GROUP BY engine
ORDER BY avg_ms ASC
LIMIT 5;
```

> [!IMPORTANT]
> **WCAG AA Syntax Palettes:** Every keyword, string, number, type, and comment token is contrast-verified against both editor canvas and highlight bands.
:::
::: col
```kpi
0.91 MB | Full Binary | Zero Chrome | positive
1.9 ms | Cold Start | 270x Faster | accent
```

```chart:bar title="12-Slide Compile Time (ms)" unit="ms"
Engine,Latency
KernDeck,38.4
python-pptx,94.7
ReportLab,188.3
Chrome PDF,568.0
```
:::
:::

---
<!-- kicker: 04 · POLYGLOT DEVELOPER WORKFLOW (3-COLUMN MARKDOWN) | transition: fade -->
# Polyglot Tooling: TypeScript, Go & CI Automation

::: columns gap=12
::: col
```ts {3-6} title="studio.ts" size=8.6
import { build } from "kerndeck";

export async function ship(md: string) {
  return build(md, {
    outDir: "out",
    formats: ["pptx", "pdf", "svg"],
    nativeCharts: true,
  });
}
```

```json {2-3} title="report.json" size=8.6
{
  "pages": 4,
  "score": 100,
  "defects": 0
}
```
:::
::: col
```go {5-7} title="worker.go" size=8.6
package main

import "os/exec"

func BuildSlide(f string) error {
  cmd := exec.Command("kerndeck", "build", f)
  return cmd.Run() // < 20ms
}
```

> [!NOTE]
> **Drop-In Automation:** Invoke the single static binary from Go, Node.js, Python, or GitHub Actions with zero runtime dependencies.
:::
::: col
```bash {2,4} title="release.sh" size=8.6
#!/usr/bin/env bash
kerndeck eval keynote.md --autofix
# Build all 4 native targets:
kerndeck build keynote.md -f pptx,pdf,svg,png
```

```yaml {2-3} title="ci.yml" size=8.6
name: Deck QA Gate
on: [push, pull_request]
jobs:
  eval: { runs-on: ubuntu-latest }
```
:::
:::
