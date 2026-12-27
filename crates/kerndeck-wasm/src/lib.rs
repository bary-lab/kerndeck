//! Zero-filesystem, WASM-ready pure-Rust browser & embedded library entrypoints.
//!
//! Compiles with zero external JS/WASM crates (`wasm-bindgen` optional) using pure synthetic
//! proportional font metrics (`FontRegistry::empty()`) + lossless W3C SVG & OOXML PPTX output.

use kerndeck_core::json::Json;
use kerndeck_core::render_scene_svgs;
use kerndeck_dsl::{parse_auto, resolve_document_assets, serialize_document};
use kerndeck_eval::{autofix_document, evaluate_scene};
use kerndeck_font::FontRegistry;
use kerndeck_layout::layout_document;
use kerndeck_pptx::{PptxOptions, compile_pptx_with_options};

/// Render `.kd` or Markdown into a JSON bundle `{ pages, eval, svgs }` completely in-memory.
pub fn render_svg_bundle_json(source: &str) -> Result<String, String> {
    let mut doc = parse_auto(source, None).map_err(|e| e.to_string())?;
    resolve_document_assets(&mut doc);
    let fonts = FontRegistry::empty();
    let scene = layout_document(&doc, &fonts);
    let report = evaluate_scene(&scene);
    let svgs = render_scene_svgs(&scene);
    let payload = Json::obj(vec![
        ("pages", Json::Number(svgs.len() as f64)),
        ("eval", report.to_json()),
        ("svgs", Json::Array(svgs.into_iter().map(Json::str).collect())),
    ]);
    Ok(payload.to_compact_string())
}

/// Run deterministic zero-overflow `--autofix` completely in-memory (no filesystem required).
pub fn autofix_in_memory_json(source: &str) -> Result<String, String> {
    let mut doc = parse_auto(source, None).map_err(|e| e.to_string())?;
    resolve_document_assets(&mut doc);
    let fonts = FontRegistry::empty();
    let outcome = autofix_document(&doc, &fonts);
    let fixed = serialize_document(&outcome.document);
    let payload = Json::obj(vec![
        ("iterations", Json::Number(outcome.iterations as f64)),
        ("initial_defects", Json::Number(outcome.initial_report.total_defects() as f64)),
        ("final_report", outcome.final_report.to_json()),
        ("fixed_source", Json::str(fixed)),
    ]);
    Ok(payload.to_compact_string())
}

/// Compile `.kd` or Markdown directly into an in-memory `.pptx` byte buffer (optionally with Excel-backed charts).
pub fn compile_pptx_in_memory(source: &str, native_charts: bool) -> Result<Vec<u8>, String> {
    let mut doc = parse_auto(source, None).map_err(|e| e.to_string())?;
    resolve_document_assets(&mut doc);
    let fonts = FontRegistry::empty();
    let scene = layout_document(&doc, &fonts);
    compile_pptx_with_options(&scene, &PptxOptions { native_charts })
}

#[cfg(test)]
mod tests {
    use super::*;
    use kerndeck_pptx::verify_pptx_package;

    #[test]
    fn wasm_in_memory_pipeline_renders_svg_autofixes_and_compiles_pptx_without_fs() {
        let md = "# Browser WASM Deck\nRuns 100% client-side with zero backend.\n\n---\n# Metrics\n\n```chart:bar title=\"Growth\"\nQ,ARR\nQ1,10\nQ2,25\n```\n";
        let bundle = render_svg_bundle_json(md).expect("svg bundle");
        let j = Json::parse(&bundle).unwrap();
        assert_eq!(j.get("pages").and_then(Json::as_f64), Some(2.0));

        let pptx = compile_pptx_in_memory(md, true).expect("in-memory pptx");
        let audit = verify_pptx_package(&pptx).expect("valid OOXML");
        assert_eq!(audit.slide_count, 2);
        assert_eq!(audit.native_chart_count, 1);
        assert_eq!(audit.embedded_xlsx_count, 1);
    }
}
