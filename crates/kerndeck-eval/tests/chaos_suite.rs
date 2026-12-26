//! Adversarial Chaos, Extreme CJK/Latin Overflow, Fuzz & 100-Slide Stress Test Suite.

use kerndeck_dsl::{parse_document, serialize_document};
use kerndeck_eval::{DefectKind, autofix_document, evaluate_scene};
use kerndeck_font::FontRegistry;
use kerndeck_layout::layout_document;
use kerndeck_pdf::{compile_pdf, verify_pdf_structure};
use kerndeck_pptx::{compile_pptx, verify_pptx_package};

fn assert_autofixes_to_zero(label: &str, src: &str, expect_min_initial_defects: usize) {
    let doc = parse_document(src).unwrap_or_else(|e| panic!("{label}: parse failed: {e}"));
    let fonts = FontRegistry::load_system();
    let outcome = autofix_document(&doc, &fonts);

    assert!(
        outcome.initial_report.total_defects() >= expect_min_initial_defects,
        "{label}: expected >= {expect_min_initial_defects} initial defects, got {}",
        outcome.initial_report.total_defects()
    );
    assert_eq!(
        outcome.final_report.total_defects(),
        0,
        "{label}: autofix failed to reach 0 defects after {} iters! remaining: {:#?}",
        outcome.iterations,
        outcome.final_report.defects
    );

    // Serialized fixed DSL must re-parse cleanly and remain 0 defects!
    let fixed_kd = serialize_document(&outcome.document);
    let reparsed = parse_document(&fixed_kd)
        .unwrap_or_else(|e| panic!("{label}: reparsing fixed DSL failed: {e}"));
    let recheck = evaluate_scene(&layout_document(&reparsed, &fonts));
    assert_eq!(
        recheck.total_defects(),
        0,
        "{label}: reparsed fixed DSL introduced defects: {:#?}",
        recheck.defects
    );
}

#[test]
fn chaos_50_cjk_latin_bullets_autofix_zero_defects() {
    let mut items = String::new();
    for i in 1..=50 {
        items.push_str(&format!(
            "      - \"**条目 {i}:** 超大规模 AI 推理集群在高并发长上下文场景下的 KV-Cache 零拷贝调度与端到端延迟优化验证（吞吐提升 3.4×）。\"\n"
        ));
    }
    let src = format!(
        "doc {{ kind: deck theme: executive size: 16:9 title: \"50 Bullets\" }}\n\
         slide \"Fifty Overflowing Bilingual Bullets\" {{\n\
           kicker: \"CHAOS 01\"\n\
           card title=\"Massive Bullet List\" {{\n\
             bullets {{\n{items}    }}\n\
           }}\n\
         }}\n"
    );
    assert_autofixes_to_zero("50_bullets", &src, 1);
}

#[test]
fn chaos_28_row_giant_financial_table_autofix_zero_defects() {
    let mut rows = String::new();
    for i in 1..=28 {
        rows.push_str(&format!(
            "    row: [\"Cluster Region #{i:02} 区域节点\", \"${:.1}M\", \"+{}%\", \"99.9{}%\"]\n",
            i as f32 * 4.3,
            40 + i * 3,
            i % 9
        ));
    }
    let src = format!(
        "doc {{ kind: deck theme: venture size: 16:9 title: \"28 Row Table\" }}\n\
         slide \"Global Cluster Financial Ledger\" {{\n\
           kicker: \"CHAOS 02\"\n\
           table title=\"28-Region Quarterly Revenue Breakdown\" highlight_col=1 {{\n\
             headers: [\"Region\", \"ARR ($M)\", \"YoY Growth\", \"SLA\"]\n\
             {rows}  }}\n\
         }}\n"
    );
    assert_autofixes_to_zero("28_row_table", &src, 1);
}

#[test]
fn chaos_3000_char_unbroken_cjk_latin_paragraph_autofix_zero_defects() {
    let sentence = "在大规模推理系统中，KV-Cache 碎片化与 RoCEv2 长尾拥塞是导致 P99 延迟恶化的首要瓶颈，KernDeck 通过真实 TrueType 字形度量彻底消除 AI 生成幻灯片的溢出与重叠问题。";
    let giant = sentence.repeat(24);
    let src = format!(
        "doc {{ kind: deck theme: editorial size: 16:9 title: \"Giant Paragraph\" }}\n\
         slide \"Extreme Wall of Mixed CJK/Latin Text\" {{\n\
           kicker: \"CHAOS 03\"\n\
           text \"{giant}\"\n\
         }}\n"
    );
    assert_autofixes_to_zero("3000_char_paragraph", &src, 1);
}

#[test]
fn chaos_45_line_code_block_autofix_zero_defects() {
    let mut lines = String::new();
    for i in 1..=45 {
        lines.push_str(&format!(
            "    let metric_{i:02}: f64 = compute_optical_bandwidth({i}, 800.0); // lane {i}\n"
        ));
    }
    let src = format!(
        "doc {{ kind: deck theme: keynote-dark size: 16:9 title: \"Huge Code\" }}\n\
         slide \"Oversized 45-Line Kernel Routine\" {{\n\
           kicker: \"CHAOS 04\"\n\
           code lang=\"rust\" title=\"optical_kernel.rs\" \"\"\"\n\
fn run_scheduler() {{\n{lines}}}\n\
\"\"\"\n\
         }}\n"
    );
    assert_autofixes_to_zero("45_line_code", &src, 1);
}

#[test]
fn chaos_pathological_wcag_contrast_light_and_dark_autofix_zero_defects() {
    for (theme, bad_fg) in [
        ("executive", "#E2E8F0"),
        ("keynote-dark", "#182236"),
        ("ivory", "#F5F2EB"),
    ] {
        let src = format!(
            "doc {{ kind: deck theme: {theme} size: 16:9 title: \"WCAG Trap\" }}\n\
             slide \"Invisible Text Contrast Trap\" {{\n\
               kicker: \"CHAOS 05\"\n\
               text \"Low contrast headline that must be auto-remediated to WCAG AA\" color=\"{bad_fg}\"\n\
               card title=\"Nested Contrast Trap\" {{\n\
                 bullets color=\"{bad_fg}\" {{\n\
                   - \"First low-contrast bilingual item 对比度自动修复测试\"\n\
                   - \"Second low-contrast item with **bold lead-in**\"\n\
                 }}\n\
               }}\n\
             }}\n"
        );
        let doc = parse_document(&src).expect("parse wcag trap");
        let fonts = FontRegistry::load_system();
        let outcome = autofix_document(&doc, &fonts);
        assert!(
            outcome.initial_report.count_by_kind(DefectKind::WcagContrast) >= 2,
            "theme {theme}: expected WCAG defects"
        );
        assert_eq!(
            outcome.final_report.total_defects(),
            0,
            "theme {theme}: expected 0 defects after WCAG autofix: {:#?}",
            outcome.final_report.defects
        );
    }
}

#[test]
fn chaos_tiny_fonts_and_low_scale_autofix_zero_defects() {
    let src = r##"
doc { kind: deck theme: executive size: 16:9 title: "Tiny Fonts" font_scale: 0.68 }
slide "Illegible Micro-Typography" {
  kicker: "CHAOS 06"
  text "Microscopic 5pt footnote violating slide readability" size=5
  card title="Tiny Bullets" {
    bullets size=6 {
      - "Illegible 6pt bullet one 极小字号检测"
      - "Illegible 6pt bullet two 必须自动拉升至可读下限"
    }
  }
}
"##;
    assert_autofixes_to_zero("tiny_fonts", src, 2);
}

#[test]
fn chaos_12_card_crammed_grid_and_10_item_timeline_autofix_zero_defects() {
    let mut cards = String::new();
    for i in 1..=12 {
        cards.push_str(&format!(
            "    card title=\"Module {i:02}\" {{\n      bullets {{\n        - \"Capability detail {i} supporting high-throughput deterministic scheduling.\"\n        - \"Secondary verification point for cluster reliability.\"\n      }}\n    }}\n"
        ));
    }
    let mut milestones = String::new();
    for i in 1..=10 {
        milestones.push_str(&format!(
            "    item \"Q{}\" title=\"Phase {i}\" desc=\"Deliver major platform milestone #{i} with global SLA.\" status=next\n",
            i
        ));
    }
    let src = format!(
        "doc {{ kind: deck theme: executive size: 16:9 title: \"Crammed Grid & Timeline\" }}\n\
         slide \"12-Card Grid Overflow\" {{\n\
           kicker: \"CHAOS 07A\"\n\
           grid cols=2 gap=12 {{\n{cards}  }}\n\
         }}\n\
         slide \"10-Milestone Vertical Timeline Overflow\" {{\n\
           kicker: \"CHAOS 07B\"\n\
           timeline direction=vertical {{\n{milestones}  }}\n\
         }}\n"
    );
    assert_autofixes_to_zero("crammed_grid_timeline", &src, 2);
}

#[test]
fn chaos_malformed_dsl_fuzz_never_panics() {
    let hostile_inputs = [
        "",
        "   \n\t// only comment\n",
        "doc { unclosed",
        "slide \"unterminated string",
        "slide { code \"\"\"unterminated triple",
        "unknown_top_level { }",
        "slide { chart invalid_kind { labels: [\"a\"] } }",
        "slide { grid cols=-5 { text \"x\" } }",
        "slide { kpi \"1\" spark=[1, 2, \"bad\"] }",
        "{{{{}}}}[[[[]]]]",
        "slide \"bad\" { card { bullets { - 12345 } } }",
        "doc { size: 999999:999999 font_scale: -100 }",
    ];
    for sample in hostile_inputs {
        // Must either parse safely or return structured ParseError — NEVER panic!
        let _ = parse_document(sample);
    }
}

#[test]
fn stress_100_slide_bilingual_deck_compiles_fast_with_zero_defects() {
    let mut src = String::from(
        "doc { kind: deck theme: executive size: 16:9 title: \"100-Slide Stress\" footer: \"STRESS\" }\n",
    );
    for i in 1..=100 {
        src.push_str(&format!(
            "slide \"Slide #{i:03} — 季度运营指标分析\" {{\n\
               kicker: \"BATCH {i:03}\"\n\
               grid cols=3 gap=12 {{\n\
                 kpi \"${i}.4M\" label=\"ARR Segment {i}\" delta=\"+{i}%\" tone=positive\n\
                 kpi \"99.9%\" label=\"SLA Uptime\" delta=\"Zero Drops\" tone=accent\n\
                 kpi \"11 ms\" label=\"P99 TTFT\" delta=\"-68%\" tone=positive\n\
               }}\n\
               card title=\"Key Takeaways #{i}\" tone=soft {{\n\
                 bullets {{\n\
                   - \"**Performance:** Deterministic Rust layout engine scales linearly to 100+ slides.\"\n\
                   - \"**中英混排:** Zero-overflow TrueType measurement across every slide.\"\n\
                 }}\n\
               }}\n\
             }}\n"
        ));
    }

    let doc = parse_document(&src).expect("parse 100 slides");
    let fonts = FontRegistry::load_system();
    let scene = layout_document(&doc, &fonts);
    assert_eq!(scene.pages.len(), 100);

    let report = evaluate_scene(&scene);
    assert_eq!(report.total_defects(), 0, "100-slide deck had defects: {:#?}", report.defects);

    let pptx = compile_pptx(&scene).expect("compile 100-slide pptx");
    let pptx_audit = verify_pptx_package(&pptx).expect("verify 100-slide pptx");
    assert_eq!(pptx_audit.slide_count, 100);

    let pdf = compile_pdf(&scene, &fonts).expect("compile 100-slide pdf");
    let pdf_audit = verify_pdf_structure(&pdf).expect("verify 100-slide pdf");
    assert_eq!(pdf_audit.page_count, 100);
}
