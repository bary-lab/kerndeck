//! Adversarial Chaos, Broken Markdown, Corrupt Brand PPTX Resilience, Cross-Platform
//! Headless Portability & 40-Slide Deterministic Multi-Target Scale Stress Suite.

use kerndeck_core::xml::validate_xml_well_formed;
use kerndeck_core::{BrandTheme, render_scene_html, render_scene_svgs};
use kerndeck_dsl::{
    parse_auto, parse_document, parse_markdown, resolve_document_assets, serialize_document,
};
use kerndeck_eval::{DefectKind, autofix_document, evaluate_scene};
use kerndeck_font::FontRegistry;
use kerndeck_layout::layout_document;
use kerndeck_pdf::{compile_handout_pdf, compile_pdf, verify_pdf_structure};
use kerndeck_pptx::{
    ImportFormat, PptxOptions, compile_pptx, compile_pptx_with_options, extract_brand_from_pptx,
    import_pptx_deck, import_pptx_to_source, inspect_pptx_archive, read_zip_entries,
    verify_pptx_package, zip::ZipWriter,
};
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
fn chaos_malformed_kd_and_broken_markdown_never_panic_or_hang() {
    let fonts = FontRegistry::empty();

    let malformed_kd = [
        "",
        "   \r\n\t// comment only\r\n# hash comment",
        "doc { kind: deck theme: executive",
        "doc { title: \"unterminated",
        "slide \"x\" { code \"\"\"unterminated triple quote",
        "slide \"bad_escape\" { text \"trailing\\",
        "slide \"deep\" { row { col { row { col { card { bullets { - \"ok\" } } } } } } }",
        "slide \"bad_nums\" { grid cols=0 gap=-999 { kpi \"\" label=\"\" spark=[1e308, -1e308] } }",
        "slide \"bad_chart\" { chart bar { labels: [] series \"S\": [] } }",
        "slide \"bad_table\" { table { headers: [] row: [\"a\", \"b\", \"c\"] } }",
        "slide \"bad_svg\" { svg \"\"\"<svg viewBox=\"0 0 -10 0\"><path d=\"M L Q C Z ???\"/></svg>\"\"\" }",
        "doc { size: 0:0 font_scale: 99999 }",
        "slide { image \"nonexistent_file_xyz.png\" }",
        "slide { table data=\"nonexistent_data.csv\" {} }",
        "}{}{][)(==::,,--",
    ];

    for sample in malformed_kd {
        if let Ok(mut doc) = parse_document(sample) {
            resolve_document_assets(&mut doc);
            let scene = layout_document(&doc, &fonts);
            let _ = evaluate_scene(&scene);
            let _ = render_scene_svgs(&scene);
        }
    }

    // Hostile & broken Markdown that previously risked parser loops or frontmatter panics.
    let broken_markdown = [
        "",
        "---\n",
        "---\r\ntitle: \"Windows CRLF\"\r\ntheme: executive\r\n---\r\n# CRLF Slide\r\nBody line",
        "---\ntitle: Unclosed frontmatter\n# Never closed",
        "---\n: invalid yaml :\n---   \n# Trailing spaces on closer",
        "# Title\n#### Heading 4\n##### Heading 5\n###### Heading 6\n#NoSpaceHashtag",
        "# Broken Image & Pipe\n![unclosed alt text without paren\n![alt](unclosed_paren\n| orphan pipe without separator\n| another | pipe\n<!-- unclosed html comment\nNormal paragraph after hazards.",
        "# Unclosed Fences\n```chart:bar title=\"Broken\"\nA,B\n1,not_a_number\n",
        "# Unclosed KPI\n```kpi\nonly_one_col\n$10M | ARR | +50% | unknown_tone\n",
        "# Broken Math\n$$ \\frac{\\frac{1}{2}}{3} + \\sqrt{unclosed\nInline $10M to $20M and $\\frac{a}{b}$ and $$$$$$",
        "---\n---\n---\n",
        "> [!WARNING]\n>\n> Trailing quote line\n> — Author Without Role",
        "- item 1\n1. ordered mixed\n- item 2",
    ];

    for sample in broken_markdown {
        let mut doc = parse_markdown(sample).expect("parse_markdown must not fail or hang");
        resolve_document_assets(&mut doc);
        let scene = layout_document(&doc, &fonts);
        let _ = evaluate_scene(&scene);
        let _ = render_scene_svgs(&scene);
        // Also verify parse_auto handles `.md` hint cleanly
        let _ = parse_auto(sample, Some("broken.md"));
    }
}

#[test]
fn chaos_extreme_text_overflow_autofix_converges_to_zero_overflow() {
    let long_url = "https://global-enterprise-analytics.example.com/v4/deployments/ultra-long-unbreakable-cluster-endpoint-token-0123456789abcdef";
    let mut bullets = String::new();
    for i in 1..=60 {
        bullets.push_str(&format!(
            "      - \"**Point {i:02}:** Extreme multilingual overflow payload 极端文本溢出自愈收敛验证 with unbroken endpoint {long_url} and latency delta -68%.\"\n"
        ));
    }

    let giant_para = "Deterministic zero-overflow layout convergence must eliminate every single horizontal and vertical text overflow across bilingual English and 中文商业演示文稿内容。 ".repeat(26);

    let src = format!(
        r##"
doc {{
  kind: deck
  theme: executive
  size: 16:9
  title: "Extreme Overflow Convergence"
  footer: "CHAOS CONVERGENCE"
}}
slide "Overcrowded 60-Bullet Bilingual Slide" {{
  kicker: "OVERFLOW 01"
  text "Micro low-contrast header" size=6 color="#CBD5E1"
  card title="Overflowing Card" {{
    bullets color="#CBD5E1" {{
{bullets}    }}
  }}
}}
slide "4000-Char Wall of Text" {{
  kicker: "OVERFLOW 02"
  text "{giant_para}"
}}
"##
    );

    let doc = parse_document(&src).expect("parse extreme overflow");

    // Verify convergence under BOTH system fonts AND headless synthetic font metrics (no macOS fonts).
    for (label, fonts) in [
        ("system_fonts", FontRegistry::load_system()),
        ("headless_empty_fonts", FontRegistry::empty()),
    ] {
        let outcome = autofix_document(&doc, &fonts);
        let initial_overflow_or_margin = outcome
            .initial_report
            .count_by_kind(DefectKind::TextOverflow)
            + outcome
                .initial_report
                .count_by_kind(DefectKind::MarginViolation);
        assert!(
            initial_overflow_or_margin >= 2,
            "{label}: expected >= 2 initial overflow/margin defects, got {initial_overflow_or_margin}"
        );
        assert_eq!(
            outcome.final_report.count_by_kind(DefectKind::TextOverflow),
            0,
            "{label}: expected 0 TextOverflow after autofix, got: {:#?}",
            outcome.final_report.defects
        );
        assert_eq!(
            outcome.final_report.total_defects(),
            0,
            "{label}: expected 0 total defects after autofix, got: {:#?}",
            outcome.final_report.defects
        );
        assert_eq!(outcome.final_report.score, 100);
        assert!(
            outcome.document.slides.len() >= 4,
            "{label}: expected autofix to split extreme slides cleanly"
        );

        // Reparsed serialized DSL must remain 0 defects!
        let fixed_kd = serialize_document(&outcome.document);
        let reparsed = parse_document(&fixed_kd).expect("reparse fixed kd");
        let recheck = evaluate_scene(&layout_document(&reparsed, &fonts));
        assert_eq!(
            recheck.total_defects(),
            0,
            "{label}: reparsed autofixed deck introduced defects: {:#?}",
            recheck.defects
        );
    }

    // Broken Markdown extreme overflow deck also converges to 0 defects!
    let mut md = String::from(
        "---\nkind: deck\ntheme: financial\ntitle: \"Markdown Overflow\"\n---\n# Extreme Markdown Bullets\n\n",
    );
    for i in 1..=35 {
        md.push_str(&format!(
            "- **Item {i:02}:** Sustained enterprise quarterly ARR growth and margin expansion across APAC, EMEA, and North America regions (+{}% YoY).\n",
            20 + i
        ));
    }
    let md_doc = parse_markdown(&md).expect("parse md overflow");
    let md_outcome = autofix_document(&md_doc, &FontRegistry::empty());
    assert!(md_outcome.initial_report.total_defects() > 0);
    assert_eq!(md_outcome.final_report.count_by_kind(DefectKind::TextOverflow), 0);
    assert_eq!(md_outcome.final_report.total_defects(), 0);
}

#[test]
fn chaos_corrupt_empty_brand_pptx_and_kdtheme_never_panic() {
    // 1. Empty & truncated raw buffers
    let empty_and_short: &[&[u8]] = &[
        b"",
        b"PK",
        b"PK\x03\x04",
        b"not a zip file at all - random bytes 1234567890",
        &[0u8; 21],
        &[0u8; 22],
        &[0xFFu8; 128],
    ];
    for buf in empty_and_short {
        assert!(read_zip_entries(buf).is_err());
        assert!(extract_brand_from_pptx(buf, None).is_err());
        assert!(verify_pptx_package(buf).is_err());
    }

    // 2. Crafted malicious EOCD with huge total_entries & out-of-bounds cd_off
    let mut bad_eocd = vec![0u8; 22];
    bad_eocd[0..4].copy_from_slice(b"PK\x05\x06");
    bad_eocd[10..12].copy_from_slice(&65535u16.to_le_bytes());
    bad_eocd[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(read_zip_entries(&bad_eocd).is_err());
    assert!(extract_brand_from_pptx(&bad_eocd, None).is_err());

    // 3. Crafted EOCD + Central Directory header with name_len overflowing buffer (previously panicked!)
    let mut bad_cd = Vec::new();
    bad_cd.extend_from_slice(b"PK\x01\x02");
    bad_cd.resize(46, 0);
    bad_cd[28..30].copy_from_slice(&65535u16.to_le_bytes()); // name_len = 65535 > buffer len
    let cd_size = bad_cd.len() as u32;
    bad_cd.extend_from_slice(b"PK\x05\x06");
    bad_cd.extend_from_slice(&0u16.to_le_bytes());
    bad_cd.extend_from_slice(&0u16.to_le_bytes());
    bad_cd.extend_from_slice(&1u16.to_le_bytes());
    bad_cd.extend_from_slice(&1u16.to_le_bytes());
    bad_cd.extend_from_slice(&cd_size.to_le_bytes());
    bad_cd.extend_from_slice(&0u32.to_le_bytes());
    bad_cd.extend_from_slice(&0u16.to_le_bytes());
    assert!(read_zip_entries(&bad_cd).is_err());
    assert!(extract_brand_from_pptx(&bad_cd, None).is_err());

    // 4. Valid empty ZIP (0 entries -> missing ppt/theme/theme1.xml)
    let empty_zip = ZipWriter::new().finish();
    assert_eq!(read_zip_entries(&empty_zip).expect("empty zip parses").len(), 0);
    assert!(extract_brand_from_pptx(&empty_zip, None).is_err());
    assert!(verify_pptx_package(&empty_zip).is_err());

    // 5. Valid ZIP with no theme XML
    let mut no_theme_zip = ZipWriter::new();
    no_theme_zip.add_file("hello.txt", b"not a pptx");
    let no_theme_bytes = no_theme_zip.finish();
    assert!(extract_brand_from_pptx(&no_theme_bytes, None).is_err());
    assert!(verify_pptx_package(&no_theme_bytes).is_err());

    // 6. Valid ZIP with non-UTF8 theme XML
    let mut bad_utf8_zip = ZipWriter::new();
    bad_utf8_zip.add_file("ppt/theme/theme1.xml", &[0xFF, 0xFE, 0xFD, 0xFC]);
    let bad_utf8_bytes = bad_utf8_zip.finish();
    assert!(extract_brand_from_pptx(&bad_utf8_bytes, None).is_err());

    // 7. Valid ZIP with corrupted CRC32 payload bitflip
    let mut crc_zip = ZipWriter::new();
    crc_zip.add_file("ppt/theme/theme1.xml", b"<a:theme name=\"Corrupt\"/>");
    let mut crc_bytes = crc_zip.finish();
    // Flip a byte inside the local payload area
    if let Some(b) = crc_bytes.get_mut(55) {
        *b ^= 0xFF;
    }
    assert!(read_zip_entries(&crc_bytes).is_err());
    assert!(extract_brand_from_pptx(&crc_bytes, None).is_err());

    // 8. Valid ZIP with truncated/garbage theme XML falls back gracefully without panicking
    let mut weird_xml_zip = ZipWriter::new();
    weird_xml_zip.add_file(
        "ppt/theme/theme1.xml",
        b"<a:theme name=\"\"><a:clrScheme><a:accent1><a:srgbClr val=\"ZZZZZZ\"/></a:accent1>",
    );
    let weird_xml_bytes = weird_xml_zip.finish();
    let recovered = extract_brand_from_pptx(&weird_xml_bytes, None)
        .expect("graceful default recovery on minimal theme xml");
    assert!(recovered.accent.starts_with('#'));

    // 9. Corrupt / empty .kdtheme JSON strings return clean Err without panicking
    for bad_json in ["", "   ", "{unclosed", "{bad: json}", "[1, 2", "{\"a\":"] {
        assert!(
            BrandTheme::from_json_str(bad_json).is_err(),
            "expected error for malformed kdtheme: {bad_json:?}"
        );
    }
}

#[test]
fn stress_40_slide_commercial_deck_deterministic_pptx_pdf_svg() {
    let mut src = String::from(
        r##"doc {
  kind: deck
  theme: executive
  size: 16:9
  title: "40-Slide Global Enterprise Board Deck"
  author: "KernDeck Stress Lab"
  footer: "BOARD PACKET · CONFIDENTIAL · 40 SLIDES"
}
slide cover {
  kicker: "FY2026 BOARD REVIEW"
  title: "Global Commercial Operations & Infrastructure Scale"
  subtitle: "Deterministic 40-slide multi-target stress benchmark (PPTX + PDF + SVG)"
  meta: "Q4 2026 · 40 Slides · Zero-Overflow Verified"
}
"##,
    );

    for i in 2..=40 {
        match i % 4 {
            0 => {
                // KPI strip + Bar chart + Takeaways card
                src.push_str(&format!(
                    r##"slide "Region #{i:02} — Quarterly Revenue & Margin" {{
  kicker: "SECTION {i:02} · FINANCIALS"
  notes: "Speaker note for slide {i}: highlight sustained margin expansion."
  grid cols=3 gap=12 {{
    kpi "${rev}.4M" label="Regional ARR" delta="+{growth}% YoY" tone=positive spark=[12,18,27,39]
    kpi "78.{d}%" label="Gross Margin" delta="+4.{d} pts" tone=accent
    kpi "14{d}%" label="Net Retention" delta="Top Decile" tone=positive
  }}
  row gap=14 grow=1 {{
    chart bar title="Quarterly ARR ($M)" unit="M" height=210 grow=1.15 {{
      labels: ["Q1", "Q2", "Q3", "Q4"]
      series "Cloud": [{q1}, {q2}, {q3}, {q4}]
      series "On-Prem": [8, 10, 12, 15]
    }}
    card title="Operating Drivers #{i:02}" tone=soft grow=0.85 {{
      bullets size=12 gap=6 {{
        - "**Enterprise Expansion:** Multi-year sovereign contracts grew {growth}% YoY."
        - "**Deterministic Quality:** 零溢出排版保障所有高管审稿页版面一致。"
        - "**Cost Discipline:** Unit inference cost fell 42% per million tokens."
      }}
    }}
  }}
}}
"##,
                    rev = 20 + i,
                    growth = 40 + (i % 30),
                    d = i % 9,
                    q1 = 10 + (i % 10),
                    q2 = 16 + (i % 12),
                    q3 = 24 + (i % 14),
                    q4 = 34 + (i % 16),
                ));
            }
            1 => {
                // Waterfall / Line chart + Matrix table
                src.push_str(&format!(
                    r##"slide "Segment #{i:02} — EBITDA Bridge & Peer Matrix" {{
  kicker: "SECTION {i:02} · STRATEGY"
  grid cols=2 weights=[1.05, 0.95] gap=14 grow=1 {{
    chart waterfall title="EBITDA Bridge ($M)" unit="M" height=220 grow=1 {{
      labels: ["FY25", "Volume", "Mix", "OpEx", "FY26"]
      series "EBITDA": [30.0, 18.5, 9.2, -6.7, 51.0]
    }}
    table title="Peer Operating Multiples #{i:02}" highlight_col=1 compact=true grow=1 {{
      headers: ["Cohort", "ARR Growth", "Gross Margin", "Rule of 40"]
      row: ["KernDeck Tier {i}", "+138%", "78.4%", "112%"]
      row: ["Cloud Peers", "+42%", "71.0%", "54%"]
      row: ["Legacy Vendors", "+14%", "64.5%", "31%"]
    }}
  }}
  footnote "Source: Audited FY25 actuals and FY26 management forecast (Slide {i})."
}}
"##
                ));
            }
            2 => {
                // Funnel + Radar / Progress + Quote
                src.push_str(&format!(
                    r##"slide "GTM #{i:02} — Conversion Funnel & OKR Scorecard" {{
  kicker: "SECTION {i:02} · GO-TO-MARKET"
  grid cols=2 gap=14 grow=1 {{
    chart funnel title="Enterprise Pipeline #{i:02}" height=220 grow=1 {{
      labels: ["Inbound", "Qualified", "Technical POC", "Closed Won"]
      series "Accounts": [1200, 480, 165, 62]
    }}
    col gap=12 grow=1 {{
      progress title="Quarterly Execution OKRs" {{
        item "SOC 2 Type II Rollout" value=94 max=100 display="94%" tone=positive
        item "Self-Serve Activation" value=82 max=100 display="82%" tone=accent
        item "Cluster SLA Uptime" value=99.95 max=100 display="99.95%" tone=positive
      }}
      quote "Zero-defect automation eliminated 14 hours of manual board-deck formatting per cycle." author="VP Operations" role="Cycle #{i:02}" tone=accent
    }}
  }}
}}
"##
                ));
            }
            _ => {
                // Architecture flow + Code block + Callout
                src.push_str(&format!(
                    r##"slide "Platform #{i:02} — Architecture & Kernel Telemetry" {{
  kicker: "SECTION {i:02} · ENGINEERING"
  flow direction=horizontal {{
    step "Ingest" desc="Markdown / .kd AST" tone=accent
    step "Layout" desc="TrueType Flex/Grid" tone=accent
    step "Verify" desc="Zero-Defect QA" tone=positive
    step "Compile" desc="PPTX + PDF + SVG" tone=positive
  }}
  code lang="rust" title="pipeline_{i:02}.rs" size=10 """
pub fn verify_slide_{i:02}(defects: usize) -> bool {{
    defects == 0
}}
"""
  callout title="Deterministic Guarantee" tone=soft "Slide #{i:02} compiles identically across macOS, Linux, and Windows toolchains."
}}
"##
                ));
            }
        }
    }

    let doc = parse_document(&src).expect("parse 40-slide commercial deck");
    let fonts = FontRegistry::load_system();
    let scene = layout_document(&doc, &fonts);
    assert_eq!(scene.pages.len(), 40);

    let report = evaluate_scene(&scene);
    assert_eq!(
        report.total_defects(),
        0,
        "40-slide commercial deck had QA defects: {:#?}",
        report.defects
    );
    assert_eq!(report.score, 100);

    // Run compilation TWICE across PPTX (standard + native Excel charts), PDF, and SVG to verify 100% determinism!
    let pptx_1 = compile_pptx(&scene).expect("pptx run 1");
    let pptx_2 = compile_pptx(&scene).expect("pptx run 2");
    assert_eq!(pptx_1, pptx_2, "standard PPTX output must be byte-for-byte deterministic");

    let pptx_nc_1 = compile_pptx_with_options(&scene, &PptxOptions { native_charts: true })
        .expect("native-charts pptx run 1");
    let pptx_nc_2 = compile_pptx_with_options(&scene, &PptxOptions { native_charts: true })
        .expect("native-charts pptx run 2");
    assert_eq!(
        pptx_nc_1, pptx_nc_2,
        "native-charts PPTX output must be byte-for-byte deterministic"
    );

    let pdf_1 = compile_pdf(&scene, &fonts).expect("pdf run 1");
    let pdf_2 = compile_pdf(&scene, &fonts).expect("pdf run 2");
    assert_eq!(pdf_1, pdf_2, "PDF output must be byte-for-byte deterministic");

    let svgs_1 = render_scene_svgs(&scene);
    let svgs_2 = render_scene_svgs(&scene);
    assert_eq!(svgs_1.len(), 40);
    assert_eq!(svgs_1, svgs_2, "SVG output must be byte-for-byte deterministic");

    // Structural validation of all 3 target formats
    let pptx_audit = verify_pptx_package(&pptx_nc_1).expect("verify 40-slide OOXML PPTX");
    assert_eq!(pptx_audit.slide_count, 40);
    assert!(pptx_audit.native_chart_count >= 10);
    assert!(pptx_audit.embedded_xlsx_count >= 10);
    assert!(pptx_audit.native_table_count >= 9);
    assert!(pptx_audit.notes_count >= 9);

    let pdf_audit = verify_pdf_structure(&pdf_1).expect("verify 40-slide PDF 1.7");
    assert_eq!(pdf_audit.page_count, 40);

    for (idx, svg) in svgs_1.iter().enumerate() {
        validate_xml_well_formed(svg)
            .unwrap_or_else(|e| panic!("malformed SVG on slide {}: {e}", idx + 1));
    }
}

#[test]
fn cross_platform_headless_empty_fonts_all_nine_examples_compile_cleanly() {
    let root = repo_root();
    let fonts = FontRegistry::empty();
    let examples = [
        "examples/01_ai_infra_pitch_deck.kd",
        "examples/02_tech_financial_research_report.kd",
        "examples/03_dark_product_launch_keynote.kd",
        "examples/04_theme_venture.kd",
        "examples/05_theme_ivory.kd",
        "examples/06_consulting_strategy_bridge.kd",
        "examples/07_theme_swiss.kd",
        "examples/08_markdown_pitch.md",
        "examples/09_infographics_svg_hero.kd",
        "examples/10_dev_keynote_code.md",
        "examples/11_qbr_mailmerge_template.kd",
    ];

    for rel in examples {
        let full = root.join(rel);
        let src = std::fs::read_to_string(&full).expect("read example");
        let mut doc = parse_auto(&src, full.to_str()).expect("parse example");
        doc.base_dir = full.parent().map(|p| p.display().to_string());
        resolve_document_assets(&mut doc);

        let scene = layout_document(&doc, &fonts);
        assert!(!scene.pages.is_empty(), "{rel} produced 0 pages");

        // Even with zero OS fonts (synthetic proportional metrics), autofix must yield 0 defects
        // and all 3 vector outputs (PPTX, PDF, SVG) must validate cleanly!
        let outcome = autofix_document(&doc, &fonts);
        assert_eq!(
            outcome.final_report.total_defects(),
            0,
            "{rel} headless autofix failed: {:#?}",
            outcome.final_report.defects
        );

        let fixed_scene = layout_document(&outcome.document, &fonts);
        let pptx = compile_pptx(&fixed_scene).expect("headless pptx");
        verify_pptx_package(&pptx).unwrap_or_else(|e| panic!("{rel} headless pptx invalid: {e}"));

        let pdf = compile_pdf(&fixed_scene, &fonts).expect("headless pdf");
        verify_pdf_structure(&pdf).unwrap_or_else(|e| panic!("{rel} headless pdf invalid: {e}"));

        let svgs = render_scene_svgs(&fixed_scene);
        assert_eq!(svgs.len(), fixed_scene.pages.len());
        for svg in &svgs {
            validate_xml_well_formed(svg).expect("valid svg");
        }
    }
}

#[test]
fn cross_platform_eval_without_system_fonts_zero_defects_across_all_nine_examples() {
    let root = repo_root();
    let files = [
        "examples/01_ai_infra_pitch_deck.kd",
        "examples/02_tech_financial_research_report.kd",
        "examples/03_dark_product_launch_keynote.kd",
        "examples/04_theme_venture.kd",
        "examples/05_theme_ivory.kd",
        "examples/06_consulting_strategy_bridge.kd",
        "examples/07_theme_swiss.kd",
        "examples/08_markdown_pitch.md",
        "examples/09_infographics_svg_hero.kd",
        "examples/10_dev_keynote_code.md",
        "examples/11_qbr_mailmerge_template.kd",
    ];

    // Pure headless synthetic metrics (zero OS fonts) must evaluate all 9 showcases cleanly.
    let empty_fonts = FontRegistry::empty();
    for rel in files {
        let full = root.join(rel);
        let src = std::fs::read_to_string(&full).expect("read example");
        let mut doc = parse_auto(&src, full.to_str()).expect("parse example");
        doc.base_dir = full.parent().map(|p| p.display().to_string());
        resolve_document_assets(&mut doc);
        let scene = layout_document(&doc, &empty_fonts);
        let rep = evaluate_scene(&scene);
        assert_eq!(
            rep.total_defects(),
            0,
            "{rel} had defects under headless FontRegistry::empty(): {:#?}",
            rep.defects
        );
    }
}

#[test]
fn syntax_highlighted_code_and_multicolumn_markdown_all_four_targets() {
    let root = repo_root();
    let keynote_path = root.join("examples/10_dev_keynote_code.md");
    let src = std::fs::read_to_string(&keynote_path).expect("read 10_dev_keynote_code.md");
    let mut doc = parse_auto(&src, keynote_path.to_str()).expect("parse dev keynote md");
    doc.base_dir = keynote_path.parent().map(|p| p.display().to_string());
    resolve_document_assets(&mut doc);

    let fonts = FontRegistry::load_system();
    let scene = layout_document(&doc, &fonts);
    assert_eq!(scene.pages.len(), 5);

    let report = evaluate_scene(&scene);
    assert_eq!(
        report.total_defects(),
        0,
        "10_dev_keynote_code.md had QA defects: {:#?}",
        report.defects
    );

    // 1. PPTX verification: monospace font runs, preserved indentation, multiple syntax token colors, embedded xlsx, transitions
    let pptx = compile_pptx_with_options(&scene, &PptxOptions { native_charts: true })
        .expect("compile dev keynote pptx");
    let pptx_audit = verify_pptx_package(&pptx).expect("verify dev keynote OOXML");
    assert_eq!(pptx_audit.slide_count, 5);
    assert_eq!(pptx_audit.transition_count, 5);
    assert_eq!(pptx_audit.native_chart_count, 1);
    assert_eq!(pptx_audit.embedded_xlsx_count, 1);

    let entries = read_zip_entries(&pptx).expect("unzip dev keynote pptx");
    let slide2_xml = entries
        .iter()
        .find(|e| e.name == "ppt/slides/slide2.xml")
        .map(|e| std::str::from_utf8(&e.data).unwrap())
        .expect("slide2.xml present");
    assert!(slide2_xml.contains(r#"typeface="Menlo""#), "expected monospace code runs in pptx");
    assert!(
        slide2_xml.contains(r#"xml:space="preserve""#),
        "expected preserved whitespace indentation in pptx code runs"
    );
    assert!(slide2_xml.contains("compile_deck"), "expected Rust code text in slide2.xml");
    // Collect unique srgbClr hex codes to prove multi-color syntax runs were emitted
    let mut colors = std::collections::BTreeSet::new();
    let mut scan = slide2_xml;
    while let Some(p) = scan.find(r#"<a:srgbClr val=""#) {
        scan = &scan[p + 16..];
        if let Some(end) = scan.find('"') {
            colors.insert(&scan[..end]);
            scan = &scan[end + 1..];
        }
    }
    assert!(
        colors.len() >= 6,
        "expected >= 6 distinct syntax/theme colors in slide2.xml, found {:?}",
        colors
    );

    // 2. PDF verification (+ Poppler `-enc UTF-8` extraction when available)
    let pdf = compile_pdf(&scene, &fonts).expect("compile dev keynote pdf");
    let pdf_audit = verify_pdf_structure(&pdf).expect("verify dev keynote pdf");
    assert_eq!(pdf_audit.page_count, 5);

    let tmp_pdf = std::env::temp_dir().join(format!(
        "kerndeck_dev_keynote_test_{}.pdf",
        std::process::id()
    ));
    std::fs::write(&tmp_pdf, &pdf).expect("write tmp pdf");
    if let Ok(out) = std::process::Command::new("pdftotext")
        .args(["-enc", "UTF-8"])
        .arg(&tmp_pdf)
        .arg("-")
        .output()
        && out.status.success()
        && fonts.has_truetype(kerndeck_font::FontSlot::LatinSansRegular)
    {
        let txt = String::from_utf8_lossy(&out.stdout);
        assert!(txt.contains("compile_deck"), "missing Rust code in pdftotext");
        assert!(txt.contains("SELECT"), "missing SQL code in pdftotext");
    }
    let _ = std::fs::remove_file(&tmp_pdf);

    // 3. SVG verification: well-formed XML + `<rect>` + colored `<tspan>` syntax tokens
    let svgs = render_scene_svgs(&scene);
    assert_eq!(svgs.len(), 5);
    for (idx, svg) in svgs.iter().enumerate() {
        validate_xml_well_formed(svg)
            .unwrap_or_else(|e| panic!("invalid SVG on slide {}: {e}", idx + 1));
    }
    assert!(svgs[1].contains("<rect "), "expected code card & highlight band <rect> in SVG");
    assert!(svgs[1].contains("<tspan "), "expected syntax-colored <tspan> tokens in SVG");
    assert!(svgs[1].contains("compile_deck"), "expected Rust token text in SVG");

    // 4. Standalone Interactive HTML5 Presentation verification
    let html = render_scene_html(&scene);
    assert!(html.starts_with("<!DOCTYPE html>"));
    assert!(html.contains(r#"data-kerndeck-slides="5""#));
    assert!(html.contains("toggleNotes"));
    assert!(html.contains("toggleGrid"));
    assert!(html.contains("toggleLaser"));
    assert!(html.contains("compile_deck"));

    // 4. Autofix splitting a 32-line highlighted code block preserves start_line & partitions highlights cleanly
    let mut big_code = String::new();
    for i in 1..=32 {
        big_code.push_str(&format!("    let lane_{i:02}: usize = {i} * 8; // line {i}\n"));
    }
    let split_src = format!(
        "doc {{ kind: deck theme: executive size: 16:9 title: \"Code Split\" }}\n\
         slide \"Long Highlighted Routine\" {{\n\
           code lang=\"rust\" title=\"big.rs\" line_numbers=true highlight=[3, 20..22] \"\"\"\n\
{big_code}\"\"\"\n\
         }}\n"
    );
    let split_doc = parse_document(&split_src).expect("parse long highlighted code");
    let outcome = autofix_document(&split_doc, &FontRegistry::empty());
    assert!(outcome.initial_report.total_defects() > 0);
    assert_eq!(outcome.final_report.total_defects(), 0);
    assert!(outcome.document.slides.len() >= 2);
    // Verify the split code blocks preserved shifted start_line (> 1) and retained highlight lines
    let mut saw_shifted_start = false;
    let mut total_highlights = 0usize;
    for sl in &outcome.document.slides {
        for n in &sl.body {
            if let kerndeck_dsl::Node::Code(cn) = n {
                if cn.start_line > 1 {
                    saw_shifted_start = true;
                }
                total_highlights += cn.highlight.len();
            }
        }
    }
    assert!(saw_shifted_start, "expected autofix code split to shift start_line");
    assert_eq!(total_highlights, 4, "expected all 4 highlighted lines preserved across split");
}

#[test]
fn mermaid_diagram_and_ooxml_transitions_across_all_targets() {
    let kd_src = r##"
doc {
  kind: deck
  theme: keynote-dark
  size: 16:9
  title: "Mermaid & Transitions E2E"
  transition: fade
}
slide "Horizontal Mermaid Pipeline" transition=push {
  kicker: "01 · LR FLOWCHART"
  diagram title="Compile & QA Loop" height=270 """
flowchart LR
  subgraph Core["Rust Core"]
    A[Markdown / .kd] -->|Parse| B(Unified AST)
    B --> C{0 Defects?}
    C -.->|Autofix| B
  end
  C -->|Yes| D[(OOXML + PDF)]
"""
}
slide "Top-Down Service Topology" transition=wipe {
  kicker: "02 · TD FLOWCHART"
  diagram title="Edge Routing" height=270 """
flowchart TD
  U(Client) -->|HTTPS| G[API Gateway]
  G --> D{Auth OK?}
  D -->|Yes| DB[(Primary DB)]
  D -.->|Deny| E[401 Audit]
"""
}
"##;
    let doc = parse_document(kd_src).expect("parse diagram kd");
    // Verify lossless DSL serialization roundtrip for `diagram` + `transition`
    let rt_src = serialize_document(&doc);
    let doc_rt = parse_document(&rt_src).expect("roundtrip diagram kd");
    assert_eq!(doc, doc_rt);

    for fonts in [FontRegistry::load_system(), FontRegistry::empty()] {
        let scene = layout_document(&doc, &fonts);
        assert_eq!(scene.pages.len(), 2);
        let report = evaluate_scene(&scene);
        assert_eq!(
            report.total_defects(),
            0,
            "Mermaid diagram deck had defects: {:#?}",
            report.defects
        );
    }

    let fonts = FontRegistry::load_system();
    let scene = layout_document(&doc, &fonts);

    // 1. PPTX: native editable `<p:sp>` diamond + cylinder + roundRect + `<p:cxnSp>` connectors + `<p:transition>`
    let pptx = compile_pptx(&scene).expect("compile mermaid pptx");
    let audit = verify_pptx_package(&pptx).expect("verify mermaid OOXML");
    assert_eq!(audit.slide_count, 2);
    assert_eq!(audit.transition_count, 2);
    assert!(audit.connector_count >= 2, "expected native <p:cxnSp> connectors");
    assert!(audit.group_count >= 8, "expected grouped diagram nodes");

    let entries = read_zip_entries(&pptx).expect("unzip mermaid pptx");
    let slide1 = entries
        .iter()
        .find(|e| e.name == "ppt/slides/slide1.xml")
        .map(|e| std::str::from_utf8(&e.data).unwrap())
        .unwrap();
    let slide2 = entries
        .iter()
        .find(|e| e.name == "ppt/slides/slide2.xml")
        .map(|e| std::str::from_utf8(&e.data).unwrap())
        .unwrap();

    for xml in [slide1, slide2] {
        assert!(xml.contains(r#"prst="diamond""#), "expected native PowerPoint diamond shape");
        assert!(xml.contains(r#"prst="can""#), "expected native PowerPoint cylinder database shape");
        assert!(xml.contains(r#"prst="roundRect""#), "expected native rounded shapes");
        assert!(xml.contains("<p:cxnSp>"), "expected native PowerPoint arrow connectors");
    }
    assert!(slide1.contains(r#"<p:transition spd="med"><p:push dir="l"/></p:transition>"#));
    assert!(slide2.contains(r#"<p:transition spd="med"><p:wipe dir="l"/></p:transition>"#));

    // Verify `inspect_pptx_archive` deep auditor
    let insp = inspect_pptx_archive(&pptx).expect("inspect mermaid pptx");
    assert!(insp.valid_opc);
    assert_eq!(insp.audit.transition_count, 2);
    assert!(insp.brand.as_ref().is_some_and(|b| b.is_dark));
    assert!(insp.major_font.is_some());

    // 2. PDF + Poppler `-enc UTF-8` verification
    let pdf = compile_pdf(&scene, &fonts).expect("compile mermaid pdf");
    let pdf_audit = verify_pdf_structure(&pdf).expect("verify mermaid pdf");
    assert_eq!(pdf_audit.page_count, 2);

    let tmp_pdf = std::env::temp_dir().join(format!(
        "kerndeck_mermaid_test_{}.pdf",
        std::process::id()
    ));
    std::fs::write(&tmp_pdf, &pdf).expect("write tmp pdf");
    if let Ok(out) = std::process::Command::new("pdftotext")
        .args(["-enc", "UTF-8"])
        .arg(&tmp_pdf)
        .arg("-")
        .output()
        && out.status.success()
        && fonts.has_truetype(kerndeck_font::FontSlot::LatinSansRegular)
    {
        let txt = String::from_utf8_lossy(&out.stdout);
        assert!(txt.contains("Unified AST"), "missing diagram node text in pdftotext");
        assert!(txt.contains("OOXML + PDF"), "missing database node text in pdftotext");
    }
    let _ = std::fs::remove_file(&tmp_pdf);

    // 3. SVG: semantic `<g id="diagram_node_...` + `<polygon` + `<path` + `<text`
    let svgs = render_scene_svgs(&scene);
    assert_eq!(svgs.len(), 2);
    for svg in &svgs {
        validate_xml_well_formed(svg).expect("valid mermaid SVG");
        assert!(svg.contains(r#"<g id="diagram_node_"#), "expected semantic <g> nodes in SVG");
        assert!(svg.contains("<polygon "), "expected diamond/arrowhead <polygon> in SVG");
        assert!(svg.contains("<path "), "expected cylinder/curve <path> in SVG");
        assert!(svg.contains("<text "), "expected node label <text> in SVG");
    }
}

#[test]
fn flagship_pptx_reverse_import_restyle_and_zero_defect_recompile() {
    let root = repo_root();
    let fonts = FontRegistry::load_system();

    // Corrupt / empty archives must return clean Err without panicking.
    assert!(import_pptx_deck(b"").is_err());
    assert!(import_pptx_deck(b"not a zip file").is_err());
    assert!(import_pptx_deck(b"PK\x03\x04truncated").is_err());

    for rel in [
        "examples/01_ai_infra_pitch_deck.kd",
        "examples/08_markdown_pitch.md",
    ] {
        let full = root.join(rel);
        let src = std::fs::read_to_string(&full).expect("read flagship example");
        let mut doc = parse_auto(&src, full.to_str()).expect("parse flagship");
        doc.base_dir = full.parent().map(|p| p.display().to_string());
        resolve_document_assets(&mut doc);

        let orig_scene = layout_document(&doc, &fonts);
        let orig_pages = orig_scene.pages.len();
        let pptx = compile_pptx(&orig_scene).expect("compile flagship pptx");

        // 1. Reverse-import to `.kd` with theme restyle (`keynote-dark`)
        let (deck, kd_src) =
            import_pptx_to_source(&pptx, ImportFormat::Kd, Some("keynote-dark"))
                .expect("reverse-import to .kd");
        assert_eq!(deck.slides.len(), orig_pages, "{rel} slide count mismatch");
        assert!(kd_src.contains("theme: keynote-dark"));

        let parsed_kd = parse_document(&kd_src)
            .unwrap_or_else(|e| panic!("failed to reparse imported .kd for {rel}: {e}\n{kd_src}"));
        let fixed_kd = autofix_document(&parsed_kd, &fonts);
        assert_eq!(
            fixed_kd.final_report.total_defects(),
            0,
            "imported .kd for {rel} still had defects after autofix: {:#?}",
            fixed_kd.final_report.defects
        );
        let re_scene = layout_document(&fixed_kd.document, &fonts);
        let re_pptx = compile_pptx(&re_scene).expect("recompile restyled pptx");
        verify_pptx_package(&re_pptx).expect("restyled pptx OOXML valid");
        let re_pdf = compile_pdf(&re_scene, &fonts).expect("recompile restyled pdf");
        verify_pdf_structure(&re_pdf).expect("restyled pdf valid");
        for svg in render_scene_svgs(&re_scene) {
            validate_xml_well_formed(&svg).expect("restyled svg valid");
        }

        // 2. Reverse-import to Markdown `.md`
        let (_, md_src) =
            import_pptx_to_source(&pptx, ImportFormat::Markdown, Some("executive"))
                .expect("reverse-import to .md");
        let parsed_md = parse_auto(&md_src, Some("imported.md"))
            .unwrap_or_else(|e| panic!("failed to reparse imported .md for {rel}: {e}\n{md_src}"));
        let fixed_md = autofix_document(&parsed_md, &fonts);
        assert_eq!(
            fixed_md.final_report.total_defects(),
            0,
            "imported .md for {rel} still had defects after autofix: {:#?}",
            fixed_md.final_report.defects
        );
    }
}

#[test]
fn presenter_handout_pdf_e2e_searchable_slides_and_notes() {
    let fonts = FontRegistry::load_system();
    let src = r##"
doc {
  kind: deck
  theme: executive
  size: 16:9
  title: "Q4 Board Handout"
  author: "KernDeck Systems"
  transition: fade
}
slide cover {
  kicker: "INVESTOR BRIEFING"
  title: "Deterministic Presentation Engine"
  subtitle: "100% Vector Slide + Presenter Script"
  notes: "Welcome everyone. Emphasize zero-overflow typesetting and sub-1MB footprint (零溢出架构)."
}
slide "Commercial Metrics" transition=push {
  kicker: "01 · TRACTION"
  notes: "Call out 142% net dollar retention and enterprise adoption."
  bullets {
    - "Annualized ARR reached $48.2M (+380% YoY)"
    - "Single native binary across macOS, Linux, and Windows"
  }
}
"##;
    let doc = parse_document(src).expect("parse handout deck");
    let scene = layout_document(&doc, &fonts);
    let handout = compile_handout_pdf(&scene, &fonts).expect("compile handout pdf");

    let audit = verify_pdf_structure(&handout).expect("valid handout pdf");
    assert_eq!(audit.page_count, 2);

    let ascii = String::from_utf8_lossy(&handout);
    assert!(ascii.contains("/MediaBox [0 0 595.28 841.89]"));
    assert!(ascii.contains("/Subtype /Form"));

    let tmp = std::env::temp_dir().join(format!(
        "kerndeck_e2e_handout_{}.pdf",
        std::process::id()
    ));
    std::fs::write(&tmp, &handout).expect("write tmp handout pdf");
    if let Ok(out) = std::process::Command::new("pdftotext")
        .args(["-enc", "UTF-8"])
        .arg(&tmp)
        .arg("-")
        .output()
        && out.status.success()
    {
        let txt = String::from_utf8_lossy(&out.stdout);
        if fonts.has_truetype(kerndeck_font::FontSlot::LatinSansRegular) {
            assert!(
                txt.contains("Deterministic Presentation Engine"),
                "missing slide text in handout pdftotext: {txt}"
            );
            assert!(
                txt.contains("142% net dollar retention"),
                "missing speaker notes in handout pdftotext: {txt}"
            );
            assert!(
                txt.contains("SPEAKER NOTES"),
                "missing handout panel header: {txt}"
            );
        }
        if fonts.has_cjk_truetype() {
            assert!(
                txt.contains("零溢出架构"),
                "missing CJK speaker notes in handout pdftotext: {txt}"
            );
        }
    }
    let _ = std::fs::remove_file(&tmp);
}
