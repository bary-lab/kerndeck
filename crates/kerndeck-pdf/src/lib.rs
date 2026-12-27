//! Print-grade vector PDF 1.7 compiler with embedded subsetted TrueType CIDFontType2 (CJK + Latin),
//! ToUnicode CMaps, axial/radial vector shadings, ExtGState alpha transparency, and PDF outlines.

pub mod verify;
pub mod writer;

use kerndeck_core::Scene;
use kerndeck_font::FontRegistry;

pub use verify::{PdfAudit, verify_pdf_structure};
pub use writer::{render_handout_pdf, render_scene_pdf};

/// Compile a `Scene` into a vector print-grade PDF byte buffer.
pub fn compile_pdf(scene: &Scene, fonts: &FontRegistry) -> Result<Vec<u8>, String> {
    render_scene_pdf(scene, fonts)
}

/// Compile a `Scene` into a portrait A4 Presenter Speaker-Notes Handout PDF 1.7 byte buffer
/// (lossless 16:9 vector slide framed on upper half + structured Speaker Notes & ruled lines below).
pub fn compile_handout_pdf(scene: &Scene, fonts: &FontRegistry) -> Result<Vec<u8>, String> {
    render_handout_pdf(scene, fonts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kerndeck_dsl::parse_document;
    use kerndeck_layout::layout_document;
    use std::process::Command;

    #[test]
    fn generates_valid_searchable_cjk_latin_pdf_verified_by_poppler() {
        let src = r##"
doc {
  kind: deck
  theme: executive
  size: 16:9
  title: "KernDeck PDF Verification"
  author: "KernDeck Lab"
  footer: "CONFIDENTIAL"
}
slide cover {
  kicker: "PDF 1.7 ENGINE"
  title: "Zero-Overflow Vector PDF"
  subtitle: "支持中英混排 TrueType 子集嵌入与可搜索矢量文本"
  meta: "2026 · Pure Rust"
}
slide "Financial Telemetry & 业绩总览" {
  kicker: "01 · METRICS"
  grid cols=3 gap=12 {
    kpi "$48.2M" label="Annual ARR" delta="+380%" tone=positive spark=[10,20,35,48]
    kpi "142%" label="净留存率" delta="+18 pts" tone=accent
    kpi "11.2 ms" label="P99 Latency" delta="-68%" tone=positive
  }
  row gap=14 {
    chart bar title="Revenue ($M)" unit="M" grow=1.2 {
      labels: ["Q1", "Q2", "Q3", "Q4"]
      series "Enterprise": [12, 19, 29, 41]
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
        let pdf = compile_pdf(&scene, &fonts).expect("compile pdf");

        assert!(pdf.starts_with(b"%PDF-1.7\n"));
        assert!(pdf.ends_with(b"%%EOF\n"));
        let audit = verify_pdf_structure(&pdf).expect("valid PDF structure");
        assert_eq!(audit.page_count, 2);
        assert!(pdf.len() > 1_000 && pdf.len() < 500_000, "unexpected pdf size: {}", pdf.len());

        // Cross-verify with Poppler (`pdfinfo` + `pdftotext`) when available on host!
        let tmp = std::env::temp_dir().join(format!(
            "kerndeck_v06_pdf_test_{}.pdf",
            std::process::id()
        ));
        std::fs::write(&tmp, &pdf).expect("write temp pdf");

        if let Ok(out) = Command::new("pdfinfo").arg(&tmp).output()
            && out.status.success()
        {
            let info = String::from_utf8_lossy(&out.stdout);
            assert!(info.contains("Pages:") && info.contains("2"), "pdfinfo: {info}");
        }
        if let Ok(out) = Command::new("pdftotext")
            .args(["-enc", "UTF-8"])
            .arg(&tmp)
            .arg("-")
            .output()
            && out.status.success()
        {
            let txt = String::from_utf8_lossy(&out.stdout);
            if fonts.has_truetype(kerndeck_font::FontSlot::LatinSansRegular) {
                assert!(txt.contains("Zero-Overflow"), "missing Latin text in pdftotext: {txt}");
            }
            if fonts.has_cjk_truetype() {
                assert!(
                    txt.contains("中英混排") || txt.contains("业绩总览"),
                    "missing CJK text in pdftotext (ToUnicode check): {txt}"
                );
            }
        }
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn generates_searchable_portrait_a4_presenter_handout_pdf_with_notes() {
        let src = r##"
doc {
  kind: deck
  theme: executive
  size: 16:9
  title: "Q4 Presenter Handout Deck"
  author: "KernDeck Lab"
  transition: fade
}
slide cover {
  kicker: "BOARD BRIEFING"
  title: "Executive Keynote Slide"
  subtitle: "Vector Form XObject Handout"
  notes: "Opening script: welcome investors and emphasize 380% YoY ARR growth (强调业绩增长)."
}
slide "Architecture Highlights" {
  kicker: "01 · ENGINE"
  transition: push
  notes: "Pause on the sub-1MB binary footprint and mention deterministic CJK typesetting."
  bullets {
    - "Single static binary with zero runtime dependencies"
    - "Native editable PPTX, vector PDF, SVG & PNG"
  }
}
"##;
        let doc = parse_document(src).expect("parse");
        let fonts = FontRegistry::load_system();
        let scene = layout_document(&doc, &fonts);
        let pdf = compile_handout_pdf(&scene, &fonts).expect("compile handout pdf");

        let audit = verify_pdf_structure(&pdf).expect("valid handout PDF structure");
        assert_eq!(audit.page_count, 2);

        let pdf_ascii = String::from_utf8_lossy(&pdf);
        assert!(
            pdf_ascii.contains("/MediaBox [0 0 595.28 841.89]"),
            "expected portrait A4 MediaBox"
        );
        assert!(
            pdf_ascii.contains("/Subtype /Form"),
            "expected lossless vector Form XObject for framed slide"
        );

        let tmp = std::env::temp_dir().join(format!(
            "kerndeck_v64_handout_test_{}.pdf",
            std::process::id()
        ));
        std::fs::write(&tmp, &pdf).expect("write temp handout pdf");

        if let Ok(out) = Command::new("pdftotext")
            .args(["-enc", "UTF-8"])
            .arg(&tmp)
            .arg("-")
            .output()
            && out.status.success()
        {
            let txt = String::from_utf8_lossy(&out.stdout);
            if fonts.has_truetype(kerndeck_font::FontSlot::LatinSansRegular) {
                assert!(
                    txt.contains("Executive Keynote Slide"),
                    "missing slide title text inside Form XObject: {txt}"
                );
                assert!(
                    txt.contains("SPEAKER NOTES"),
                    "missing SPEAKER NOTES header in handout: {txt}"
                );
                assert!(
                    txt.contains("380% YoY ARR growth"),
                    "missing Latin speaker notes in handout: {txt}"
                );
                assert!(
                    txt.contains("sub-1MB binary footprint"),
                    "missing slide 2 speaker notes in handout: {txt}"
                );
            }
            if fonts.has_cjk_truetype() {
                assert!(
                    txt.contains("强调业绩增长"),
                    "missing CJK speaker notes in handout pdftotext: {txt}"
                );
            }
        }
        let _ = std::fs::remove_file(&tmp);
    }
}
