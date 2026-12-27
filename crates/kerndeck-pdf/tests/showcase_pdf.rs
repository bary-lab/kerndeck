//! Full-showcase PDF 1.7 structural, subset-size, and Poppler CJK+Latin extractability audit.

use kerndeck_dsl::parse_document;
use kerndeck_font::FontRegistry;
use kerndeck_layout::layout_document;
use kerndeck_pdf::{compile_pdf, verify_pdf_structure};
use std::path::PathBuf;
use std::process::Command;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

#[test]
fn all_seven_showcases_produce_compact_spec_valid_searchable_pdfs() {
    let fonts = FontRegistry::load_system();
    let root = repo_root();
    let cases = [
        ("examples/01_ai_infra_pitch_deck.kd", 12, "Helios Fabric", "确定性光互连", 350_000usize),
        ("examples/02_tech_financial_research_report.kd", 6, "Distributed AI Inference", "财务研报", 350_000),
        ("examples/03_dark_product_launch_keynote.kd", 8, "NOVA-X1", "端侧多模态", 350_000),
        ("examples/04_theme_venture.kd", 2, "Sequoia-Grade", "中英双语", 350_000),
        ("examples/05_theme_ivory.kd", 2, "Ivory Theme", "暖调象牙白", 350_000),
        ("examples/06_consulting_strategy_bridge.kd", 8, "Adjusted EBITDA Bridge", "资本配置战略", 500_000),
        ("examples/07_theme_swiss.kd", 2, "Precision Grids", "瑞士朱红高亮", 350_000),
    ];

    for (rel, expected_pages, expect_en, expect_zh, max_bytes) in cases {
        let full_path = root.join(rel);
        let src = std::fs::read_to_string(&full_path).expect("read showcase");
        let mut doc = parse_document(&src).expect("parse");
        doc.base_dir = full_path.parent().map(|p| p.display().to_string());
        let scene = layout_document(&doc, &fonts);
        let pdf = compile_pdf(&scene, &fonts).expect("compile pdf");

        let audit = verify_pdf_structure(&pdf)
            .unwrap_or_else(|e| panic!("PDF structural failure for {rel}: {e}"));
        assert_eq!(audit.page_count, expected_pages, "{rel} page count");
        let has_latin_ttf = fonts.has_truetype(kerndeck_font::FontSlot::LatinSansRegular);
        let has_cjk_ttf = fonts.has_cjk_truetype();
        if has_latin_ttf {
            assert!(audit.embedded_fonts >= 2, "{rel} expected embedded TrueType CIDFontType2 subsets");
            assert!(audit.tounicode_cmaps >= 2, "{rel} expected ToUnicode CMaps");
        }
        assert!(
            audit.bytes < max_bytes,
            "{rel} PDF too large ({} bytes >= {max_bytes}); TrueType subsetting should stay compact",
            audit.bytes
        );

        // Cross-check with Poppler when installed
        let tmp = std::env::temp_dir().join(format!(
            "kerndeck_verify_{}_{}.pdf",
            std::process::id(),
            rel.replace(['/', '\\', '.'], "_")
        ));
        std::fs::write(&tmp, &pdf).expect("write tmp pdf");

        if let Ok(out) = Command::new("pdfinfo").arg(&tmp).output() {
            assert!(out.status.success(), "pdfinfo failed on {rel}: {:?}", out.stderr);
            let stderr = String::from_utf8_lossy(&out.stderr);
            assert!(
                !stderr.contains("Syntax Error") && !stderr.contains("Syntax Warning"),
                "pdfinfo emitted PDF syntax errors/warnings on {rel}: {stderr}"
            );
            let stdout = String::from_utf8_lossy(&out.stdout);
            assert!(
                stdout.contains(&format!("Pages:           {expected_pages}"))
                    || stdout.contains(&format!("Pages:          {expected_pages}"))
                    || stdout
                        .lines()
                        .any(|l| l.starts_with("Pages:") && l.trim().ends_with(&expected_pages.to_string())),
                "pdfinfo page count mismatch for {rel}:\n{stdout}"
            );
        }

        if let Ok(out) = Command::new("pdftotext")
            .args(["-enc", "UTF-8"])
            .arg(&tmp)
            .arg("-")
            .output()
            && out.status.success()
        {
            let txt = String::from_utf8_lossy(&out.stdout);
            if has_latin_ttf {
                assert!(txt.contains(expect_en), "{rel} missing '{expect_en}' in pdftotext");
            }
            if has_cjk_ttf {
                assert!(txt.contains(expect_zh), "{rel} missing CJK '{expect_zh}' in pdftotext");
            }
        }
        let _ = std::fs::remove_file(&tmp);
    }
}
