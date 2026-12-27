//! Integration tests auditing OOXML `.pptx` compliance across all commercial showcase files.

use kerndeck_dsl::parse_document;
use kerndeck_font::FontRegistry;
use kerndeck_layout::layout_document;
use kerndeck_pptx::{PptxOptions, compile_pptx, compile_pptx_with_options, verify_pptx_package};
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

#[test]
fn all_seven_showcase_decks_compile_to_valid_ooxml_pptx() {
    let fonts = FontRegistry::load_system();
    let root = repo_root();
    let cases = [
        ("examples/01_ai_infra_pitch_deck.kd", 12, 2, 1, 0),
        ("examples/02_tech_financial_research_report.kd", 6, 4, 0, 0),
        ("examples/03_dark_product_launch_keynote.kd", 8, 1, 0, 0),
        ("examples/04_theme_venture.kd", 2, 0, 0, 0),
        ("examples/05_theme_ivory.kd", 2, 1, 0, 0),
        ("examples/06_consulting_strategy_bridge.kd", 8, 1, 1, 1),
        ("examples/07_theme_swiss.kd", 2, 0, 0, 0),
    ];

    for (rel, expected_slides, min_tables, min_notes, min_images) in cases {
        let full_path = root.join(rel);
        let src = std::fs::read_to_string(&full_path)
            .unwrap_or_else(|e| panic!("failed to read {rel}: {e}"));
        let mut doc = parse_document(&src).unwrap_or_else(|e| panic!("parse {rel}: {e}"));
        doc.base_dir = full_path.parent().map(|p| p.display().to_string());
        let scene = layout_document(&doc, &fonts);
        let pptx = compile_pptx(&scene).unwrap_or_else(|e| panic!("compile pptx {rel}: {e}"));
        let audit = verify_pptx_package(&pptx)
            .unwrap_or_else(|e| panic!("OOXML verification failed for {rel}: {e}"));

        assert_eq!(audit.slide_count, expected_slides, "{rel} slide count");
        assert!(
            audit.native_table_count >= min_tables,
            "{rel} expected >= {min_tables} native <a:tbl>, got {}",
            audit.native_table_count
        );
        assert!(
            audit.notes_count >= min_notes,
            "{rel} expected >= {min_notes} notesSlides, got {}",
            audit.notes_count
        );
        assert!(
            audit.image_count >= min_images,
            "{rel} expected >= {min_images} <p:pic> images, got {}",
            audit.image_count
        );
        assert!(audit.text_box_count > 10, "{rel} expected editable text boxes");
        assert!(audit.group_count >= 1, "{rel} expected grouped <p:grpSp> charts/diagrams");
    }
}

#[test]
fn native_image_embedding_validates_ooxml_media_rels_and_dedup() {
    let fonts = FontRegistry::load_system();
    let root = repo_root();
    let src = r##"
doc { kind: deck theme: executive size: 16:9 title: "Image Embed Test" }
slide "Embedded Visuals" {
  grid cols=2 gap=16 grow=1 {
    image "assets/showcase_keynote_p02.png" caption="Dark Keynote (Contain)" fit=contain radius=10 height=280 grow=1
    image "assets/showcase_keynote_p02.png" caption="Dark Keynote (Cover Crop)" fit=cover radius=10 height=280 grow=1
  }
}
"##;
    let mut doc = parse_document(src).expect("parse");
    doc.base_dir = Some(root.display().to_string());
    let scene = layout_document(&doc, &fonts);
    let pptx = compile_pptx(&scene).expect("compile pptx");
    let audit = verify_pptx_package(&pptx).expect("valid OOXML with media rels");
    assert_eq!(audit.slide_count, 1);
    assert_eq!(audit.image_count, 2, "expected 2 <p:pic> elements");
}

#[test]
fn dynamic_ooxml_theme_syncs_brand_colors_and_fonts_into_theme1_xml() {
    let fonts = FontRegistry::load_system();
    let src = r##"
doc { kind: deck theme: financial size: 16:9 title: "FT Brand Sync" }
slide "Q4 EBITDA" { text "Hello" }
"##;
    let doc = parse_document(src).expect("parse");
    let scene = layout_document(&doc, &fonts);
    let pptx = compile_pptx(&scene).expect("compile pptx");
    verify_pptx_package(&pptx).expect("valid OOXML");
    let entries = kerndeck_pptx::zip::read_zip_entries(&pptx).expect("zip read");
    let theme_xml = entries
        .iter()
        .find(|e| e.name == "ppt/theme/theme1.xml")
        .map(|e| std::str::from_utf8(&e.data).unwrap())
        .expect("theme1.xml present");
    assert!(theme_xml.contains("Institutional Financial"));
    assert!(theme_xml.contains("881337"), "expected financial burgundy accent1");
    assert!(theme_xml.contains("Georgia"), "expected serif majorFont");
    assert!(theme_xml.contains("Songti SC"), "expected CJK serif ea font");
}

#[test]
fn native_ooxml_charts_mode_emits_valid_chartspace_parts_for_all_chart_types() {
    let fonts = FontRegistry::load_system();
    let root = repo_root();

    // 1. Pitch Deck (Bar, HBar, Stacked, Line, Area, Donut — 7 native charts total)
    let pitch_path = root.join("examples/01_ai_infra_pitch_deck.kd");
    let src = std::fs::read_to_string(&pitch_path).expect("read pitch");
    let mut doc = parse_document(&src).expect("parse pitch");
    doc.base_dir = pitch_path.parent().map(|p| p.display().to_string());
    let scene = layout_document(&doc, &fonts);
    let pptx = compile_pptx_with_options(&scene, &PptxOptions { native_charts: true })
        .expect("compile native-charts pptx");
    let audit = verify_pptx_package(&pptx).expect("OOXML verification with native charts");
    assert_eq!(audit.slide_count, 12);
    assert!(
        audit.native_chart_count >= 6,
        "expected >= 6 native <c:chartSpace> parts in pitch deck, got {}",
        audit.native_chart_count
    );

    // 2. Explicit coverage of all 7 native DrawingML chart variants
    let all_charts_src = r##"
doc { kind: deck theme: executive size: 16:9 title: "All 7 Native Charts" }
slide "Cartesian Charts" {
  grid cols=2 gap=12 grow=1 {
    chart bar title="Bar" { labels: ["Q1","Q2"] series "A": [10, 20] }
    chart hbar title="HBar" { labels: ["X","Y"] series "A": [5, 15] }
    chart stacked title="Stacked" { labels: ["Q1","Q2"] series "A": [4, 6] series "B": [3, 5] }
    chart line title="Line" { labels: ["Q1","Q2"] series "A": [12, 24] }
  }
}
slide "Area, Pie & Donut" {
  grid cols=3 gap=12 grow=1 {
    chart area title="Area" { labels: ["Q1","Q2"] series "A": [10, 30] }
    chart pie title="Pie" { labels: ["A","B"] series "Mix": [60, 40] }
    chart donut title="Donut" { labels: ["A","B"] series "Mix": [70, 30] }
  }
}
"##;
    let doc2 = parse_document(all_charts_src).expect("parse all charts");
    let scene2 = layout_document(&doc2, &fonts);
    let pptx2 = compile_pptx_with_options(&scene2, &PptxOptions { native_charts: true })
        .expect("compile all 7 native charts");
    let audit2 = verify_pptx_package(&pptx2).expect("verify all 7 native charts OOXML");
    assert_eq!(audit2.native_chart_count, 7);
    assert_eq!(audit2.embedded_xlsx_count, 7, "each native chart must embed a valid .xlsx workbook");

    let entries = kerndeck_pptx::zip::read_zip_entries(&pptx2).expect("zip");
    let combined_charts: String = entries
        .iter()
        .filter(|e| e.name.starts_with("ppt/charts/chart") && e.name.ends_with(".xml"))
        .map(|e| std::str::from_utf8(&e.data).unwrap())
        .collect::<Vec<_>>()
        .join("\n");
    for tag in [
        "<c:barChart>",
        "<c:lineChart>",
        "<c:areaChart>",
        "<c:pieChart>",
        "<c:doughnutChart>",
        "<c:strRef>",
        "<c:numRef>",
        "<c:externalData r:id=\"rId1\">",
    ] {
        assert!(
            combined_charts.contains(tag),
            "missing expected DrawingML chart element {tag}"
        );
    }
}
