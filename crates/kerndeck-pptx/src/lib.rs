//! Native ISO/IEC 29500 (ECMA-376) OOXML `.pptx` compiler producing directly editable
//! PowerPoint, Keynote, and WPS presentations without Python, Node, or LibreOffice.

pub mod charts_xml;
pub mod import;
pub mod ooxml;
pub mod verify;
pub mod xlsx;
pub mod zip;

pub use import::{
    ImportFormat, ImportedBlock, ImportedDeck, ImportedSlide, ImportedTable,
    extract_brand_from_pptx, import_pptx_deck, import_pptx_to_source, render_imported_deck,
};
pub use ooxml::{PptxOptions, compile_pptx, compile_pptx_with_options};
pub use verify::{PptxAudit, PptxInspection, inspect_pptx_archive, verify_pptx_package};
pub use zip::{ZipEntry, read_zip_entries};

#[cfg(test)]
mod tests {
    use super::*;
    use kerndeck_core::xml::validate_xml_well_formed;
    use kerndeck_dsl::parse_document;
    use kerndeck_font::FontRegistry;
    use kerndeck_layout::layout_document;
    use std::collections::BTreeMap;

    #[test]
    fn generates_strictly_valid_ooxml_pptx_with_tables_charts_and_cjk() {
        let src = r##"
doc {
  kind: deck
  theme: venture
  size: 16:9
  title: "KernDeck OOXML Test"
  author: "KernDeck Lab"
  footer: "CONFIDENTIAL · 2026"
}
slide cover {
  kicker: "OOXML VERIFICATION"
  title: "Native Editable PPTX"
  subtitle: "PowerPoint / Keynote / WPS 原生可编辑演示文稿"
  meta: "Series B · Dec 2026"
}
slide "Metrics, Charts & Native Table" {
  kicker: "01 · CORE"
  notes: "Speaker note: highlight 380% YoY ARR growth."
  grid cols=3 gap=12 {
    kpi "$48.2M" label="ARR" delta="+380%" tone=positive spark=[10,20,35,48]
    kpi "142%" label="净留存率" delta="+18pts" tone=accent
    kpi "11ms" label="P99 TTFT" delta="-68%" tone=positive
  }
  row gap=16 {
    chart bar title="Quarterly ARR" unit="M" grow=1.1 {
      labels: ["Q1", "Q2", "Q3", "Q4"]
      series "Enterprise": [12, 19, 29, 41]
    }
    matrix title="Architecture Comparison" highlight_col=1 grow=1.0 {
      headers: ["Capability", "KernDeck", "python-pptx"]
      row: ["True Glyph Metrics", "✓", "✕"]
      row: ["Native PDF + PNG", "✓", "✕"]
    }
  }
}
"##;
        let doc = parse_document(src).expect("parse");
        let fonts = FontRegistry::load_system();
        let scene = layout_document(&doc, &fonts);
        let bytes = compile_pptx(&scene).expect("compile pptx");

        // Must be a valid PKZIP archive.
        assert!(bytes.starts_with(b"PK\x03\x04"));
        let entries = read_zip_entries(&bytes).expect("unzip pptx");
        let map: BTreeMap<String, Vec<u8>> = entries
            .into_iter()
            .map(|e| (e.name, e.data))
            .collect();

        // Mandatory OPC parts per ISO/IEC 29500-2
        for required in [
            "[Content_Types].xml",
            "_rels/.rels",
            "docProps/core.xml",
            "docProps/app.xml",
            "ppt/presentation.xml",
            "ppt/_rels/presentation.xml.rels",
            "ppt/theme/theme1.xml",
            "ppt/slideMasters/slideMaster1.xml",
            "ppt/slideMasters/_rels/slideMaster1.xml.rels",
            "ppt/slideLayouts/slideLayout1.xml",
            "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
            "ppt/slides/slide1.xml",
            "ppt/slides/_rels/slide1.xml.rels",
            "ppt/slides/slide2.xml",
            "ppt/slides/_rels/slide2.xml.rels",
        ] {
            assert!(map.contains_key(required), "missing required OOXML part: {required}");
        }

        // Every XML and RELS part must be strictly well-formed XML!
        for (name, data) in &map {
            if name.ends_with(".xml") || name.ends_with(".rels") {
                let s = std::str::from_utf8(data)
                    .unwrap_or_else(|e| panic!("non-UTF8 XML in {name}: {e}"));
                validate_xml_well_formed(s)
                    .unwrap_or_else(|e| panic!("malformed XML in {name}: {e}"));
            }
        }

        // Verify slide2 contains native editable PowerPoint table `<a:tbl>`, East Asian font `<a:ea`, and CJK text!
        let slide2 = std::str::from_utf8(map.get("ppt/slides/slide2.xml").unwrap()).unwrap();
        assert!(slide2.contains("<a:tbl>"), "expected native <a:tbl> table in slide2");
        assert!(slide2.contains("<a:ea "), "expected East Asian <a:ea> font run in slide2");
        assert!(slide2.contains("净留存率"), "expected UTF-8 CJK text in slide2");
        assert!(slide2.contains("txBox=\"1\""), "expected editable text boxes");
    }
}
