//! Pure-Rust analytical anti-aliased 2D vector, soft-shadow & TrueType glyph PNG rasterizer.

pub mod encoder;
pub mod raster;

use kerndeck_core::{PageScene, Scene};
use kerndeck_font::FontRegistry;
use std::sync::atomic::{AtomicUsize, Ordering};

pub use encoder::encode_rgba_png;
pub use raster::render_page_to_rgba;

/// Render a single `PageScene` to encoded PNG bytes at `scale` (e.g. `2.0` -> 1920x1080 for 16:9).
pub fn render_page_png(page: &PageScene, fonts: &FontRegistry, scale: f32) -> Vec<u8> {
    let (w, h, rgba) = render_page_to_rgba(page, fonts, scale);
    encode_rgba_png(w, h, &rgba)
}

/// Render all pages of a `Scene` to PNG byte buffers using zero-dependency multi-core parallelism.
pub fn render_scene_pngs(scene: &Scene, fonts: &FontRegistry, scale: f32) -> Vec<Vec<u8>> {
    let n = scene.pages.len();
    if n <= 1 {
        return scene
            .pages
            .iter()
            .map(|p| render_page_png(p, fonts, scale))
            .collect();
    }
    let workers = std::thread::available_parallelism()
        .map(|p| p.get())
        .unwrap_or(4)
        .min(n);

    let next_idx = AtomicUsize::new(0);
    let mut slots: Vec<std::sync::Mutex<Option<Vec<u8>>>> =
        (0..n).map(|_| std::sync::Mutex::new(None)).collect();

    std::thread::scope(|s| {
        for _ in 0..workers {
            let next_ref = &next_idx;
            let slots_ref = &slots;
            let pages_ref = &scene.pages;
            s.spawn(move || {
                loop {
                    let i = next_ref.fetch_add(1, Ordering::Relaxed);
                    if i >= n {
                        break;
                    }
                    let png = render_page_png(&pages_ref[i], fonts, scale);
                    if let Ok(mut guard) = slots_ref[i].lock() {
                        *guard = Some(png);
                    }
                }
            });
        }
    });

    slots
        .drain(..)
        .map(|m| m.into_inner().ok().flatten().unwrap_or_default())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use kerndeck_dsl::parse_document;
    use kerndeck_layout::layout_document;

    #[test]
    fn renders_valid_png_with_cjk_charts_and_shadows() {
        let src = r##"
doc { kind: deck theme: executive size: 16:9 title: "PNG Smoke" footer: "KERNDECK" }
slide "Q4 Revenue & 架构进展" {
  kicker: "01 · OVERVIEW"
  subtitle: "Pure-Rust analytical AA rasterizer with CJK + Latin TrueType outlines."
  grid cols=3 gap=12 {
    kpi "$48.2M" label="ARR (Q4 2026)" delta="+380% YoY" tone=positive spark=[10,16,24,33,48]
    kpi "142%" label="净留存率 NDR" delta="+18 pts" tone=accent
    kpi "11.2 ms" label="P99 延迟" delta="-68%" tone=positive
  }
  row gap=14 {
    chart bar title="Quarterly ARR ($M)" unit="M" grow=1.2 {
      labels: ["Q1", "Q2", "Q3", "Q4"]
      series "Enterprise": [12, 19, 29, 41]
      series "Cloud": [3, 4, 6, 7]
    }
    chart donut title="Mix" unit="%" grow=0.8 {
      labels: ["Inference", "Training", "Edge"]
      series "Share": [58, 28, 14]
    }
  }
}
"##;
        let doc = parse_document(src).expect("parse");
        let fonts = FontRegistry::load_system();
        let scene = layout_document(&doc, &fonts);
        let png = render_page_png(&scene.pages[0], &fonts, 1.5);
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(png.len() > 10_000, "PNG suspiciously tiny: {} bytes", png.len());

        // Also verify rendering succeeds cleanly with zero OS fonts (headless container safety).
        let headless = FontRegistry::empty();
        let headless_scene = layout_document(&doc, &headless);
        let headless_png = render_page_png(&headless_scene.pages[0], &headless, 1.0);
        assert!(headless_png.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(headless_png.len() > 5_000);
    }

    #[test]
    fn renders_syntax_highlighted_code_and_multicolumn_markdown_to_png() {
        let md = r#"---
kind: deck
theme: keynote-dark
title: "PNG Code Test"
---
# Multi-Column Code

::: columns weights=[1.1, 0.9]
::: col
```rust {2,4-5} title="kernel.rs"
pub fn schedule(n: usize) -> usize {
    let lanes = n * 4;
    // deterministic latency
    let result = lanes + 1;
    result
}
```
:::
::: col
```sql {2} title="audit.sql"
-- query
SELECT COUNT(*) FROM runs WHERE ok = TRUE;
```
:::
:::
"#;
        let doc = kerndeck_dsl::parse_markdown(md).expect("parse md");
        let fonts = FontRegistry::load_system();
        let scene = layout_document(&doc, &fonts);
        assert_eq!(scene.pages.len(), 1);
        let png = render_page_png(&scene.pages[0], &fonts, 1.2);
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(png.len() > 10_000, "unexpected code slide PNG size: {}", png.len());
    }

    #[test]
    fn renders_mermaid_diagram_with_diamond_cylinder_and_subgraphs_to_png() {
        let md = r#"---
kind: deck
theme: keynote-dark
title: "PNG Mermaid Test"
---
# Architecture Diagram

```mermaid title="Pipeline"
flowchart LR
  subgraph Core["Engine"]
    A[Input] -->|Parse| B(AST)
    B --> C{Valid?}
    C -.->|Fix| B
  end
  C -->|Yes| D[(Store)]
```
"#;
        let doc = kerndeck_dsl::parse_markdown(md).expect("parse md");
        let fonts = FontRegistry::load_system();
        let scene = layout_document(&doc, &fonts);
        assert_eq!(scene.pages.len(), 1);
        let png = render_page_png(&scene.pages[0], &fonts, 1.2);
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(png.len() > 10_000, "unexpected mermaid PNG size: {}", png.len());
    }
}
