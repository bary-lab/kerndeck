//! Integration tests auditing OOXML `.pptx` compliance across all commercial showcase files.

use kerndeck_dsl::parse_document;
use kerndeck_font::FontRegistry;
use kerndeck_layout::layout_document;
use kerndeck_pptx::{compile_pptx, verify_pptx_package};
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
fn all_five_showcase_decks_compile_to_valid_ooxml_pptx() {
    let fonts = FontRegistry::load_system();
    let root = repo_root();
    let cases = [
        ("examples/01_ai_infra_pitch_deck.kd", 12, 2, 1),
        ("examples/02_tech_financial_research_report.kd", 6, 4, 0),
        ("examples/03_dark_product_launch_keynote.kd", 8, 1, 0),
        ("examples/04_theme_venture.kd", 2, 0, 0),
        ("examples/05_theme_ivory.kd", 2, 1, 0),
    ];

    for (rel, expected_slides, min_tables, min_notes) in cases {
        let src = std::fs::read_to_string(root.join(rel))
            .unwrap_or_else(|e| panic!("failed to read {rel}: {e}"));
        let doc = parse_document(&src).unwrap_or_else(|e| panic!("parse {rel}: {e}"));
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
        assert!(audit.text_box_count > 10, "{rel} expected editable text boxes");
        assert!(audit.group_count >= 1, "{rel} expected grouped <p:grpSp> charts/diagrams");
    }
}
