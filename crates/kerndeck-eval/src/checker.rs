//! Exact collision, overflow, safe-margin, font-floor, and WCAG 2.1 contrast auditing over `Scene`.

use kerndeck_core::json::Json;
use kerndeck_core::{Color, DocKind, DrawCmd, PageScene, Rect, Scene, SemanticKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DefectKind {
    TextOverflow,
    ElementOverlap,
    MarginViolation,
    FontTooSmall,
    WcagContrast,
}

impl DefectKind {
    pub fn as_str(self) -> &'static str {
        match self {
            DefectKind::TextOverflow => "text_overflow",
            DefectKind::ElementOverlap => "element_overlap",
            DefectKind::MarginViolation => "margin_violation",
            DefectKind::FontTooSmall => "font_too_small",
            DefectKind::WcagContrast => "wcag_contrast",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Defect {
    pub page: usize, // 1-indexed for human display
    pub kind: DefectKind,
    pub element_id: String,
    pub label: String,
    pub severity_pts: f32,
    pub message: String,
}

impl Defect {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("page", Json::Number(self.page as f64)),
            ("kind", Json::str(self.kind.as_str())),
            ("element_id", Json::str(&self.element_id)),
            ("label", Json::str(&self.label)),
            ("severity", Json::Number(((self.severity_pts as f64) * 100.0).round() / 100.0)),
            ("message", Json::str(&self.message)),
        ])
    }
}

#[derive(Debug, Clone)]
pub struct PageComposition {
    pub page: usize,
    pub whitespace_pct: f32,
    pub word_count: usize,
    pub element_count: usize,
    pub has_visual_anchor: bool,
    pub advice: Vec<String>,
}

impl PageComposition {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("page", Json::Number(self.page as f64)),
            ("whitespace_pct", Json::Number(((self.whitespace_pct as f64) * 10.0).round() / 10.0)),
            ("word_count", Json::Number(self.word_count as f64)),
            ("element_count", Json::Number(self.element_count as f64)),
            ("has_visual_anchor", Json::Bool(self.has_visual_anchor)),
            (
                "advice",
                Json::Array(self.advice.iter().map(Json::str).collect()),
            ),
        ])
    }
}

#[derive(Debug, Clone)]
pub struct EvalReport {
    pub pages: usize,
    pub defects: Vec<Defect>,
    pub composition: Vec<PageComposition>,
    pub score: u8,
}

impl EvalReport {
    pub fn total_defects(&self) -> usize {
        self.defects.len()
    }

    pub fn is_clean(&self) -> bool {
        self.defects.is_empty()
    }

    pub fn count_by_kind(&self, kind: DefectKind) -> usize {
        self.defects.iter().filter(|d| d.kind == kind).count()
    }

    pub fn defects_on_page(&self, page_1based: usize) -> Vec<&Defect> {
        self.defects.iter().filter(|d| d.page == page_1based).collect()
    }

    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("pages", Json::Number(self.pages as f64)),
            ("total_defects", Json::Number(self.defects.len() as f64)),
            ("score", Json::Number(self.score as f64)),
            ("passed", Json::Bool(self.is_clean())),
            (
                "summary",
                Json::obj(vec![
                    ("text_overflow", Json::Number(self.count_by_kind(DefectKind::TextOverflow) as f64)),
                    ("element_overlap", Json::Number(self.count_by_kind(DefectKind::ElementOverlap) as f64)),
                    ("margin_violation", Json::Number(self.count_by_kind(DefectKind::MarginViolation) as f64)),
                    ("font_too_small", Json::Number(self.count_by_kind(DefectKind::FontTooSmall) as f64)),
                    ("wcag_contrast", Json::Number(self.count_by_kind(DefectKind::WcagContrast) as f64)),
                ]),
            ),
            (
                "defects",
                Json::Array(self.defects.iter().map(Defect::to_json).collect()),
            ),
            (
                "composition",
                Json::Array(self.composition.iter().map(PageComposition::to_json).collect()),
            ),
        ])
    }
}

/// Perform exact geometric, typographic, WCAG 2.1, and aesthetic composition evaluation across `Scene`.
pub fn evaluate_scene(scene: &Scene) -> EvalReport {
    let mut defects = Vec::new();
    let mut composition = Vec::with_capacity(scene.pages.len());
    for page in &scene.pages {
        audit_page(page, scene.kind, &mut defects);
        composition.push(measure_page_composition(page, scene.kind));
    }

    let penalty: f32 = defects
        .iter()
        .map(|d| match d.kind {
            DefectKind::TextOverflow => 12.0,
            DefectKind::ElementOverlap => 14.0,
            DefectKind::MarginViolation => 10.0,
            DefectKind::WcagContrast => 8.0,
            DefectKind::FontTooSmall => 7.0,
        })
        .sum();
    let score = (100.0 - penalty).clamp(0.0, 100.0).round() as u8;

    EvalReport {
        pages: scene.pages.len(),
        defects,
        composition,
        score,
    }
}

fn measure_page_composition(page: &PageScene, doc_kind: DocKind) -> PageComposition {
    let page_area = (page.size.w * page.size.h).max(1.0);
    // Estimate occupied visual ink area using a fast 48x27 occupancy grid so overlapping containers don't double-count.
    const GX: usize = 48;
    const GY: usize = 27;
    let mut occ = [false; GX * GY];
    let mut has_visual_anchor = false;
    let mut element_count = 0usize;

    for b in &page.boxes {
        if matches!(b.kind, SemanticKind::Chrome | SemanticKind::Container) {
            continue;
        }
        element_count += 1;
        if matches!(
            b.kind,
            SemanticKind::Chart
                | SemanticKind::Table
                | SemanticKind::Kpi
                | SemanticKind::Image
                | SemanticKind::FlowDiagram
                | SemanticKind::Timeline
                | SemanticKind::CodeBlock
        ) {
            has_visual_anchor = true;
        }
        let x0 = ((b.rect.x / page.size.w) * GX as f32).floor().clamp(0.0, (GX - 1) as f32) as usize;
        let x1 = ((b.rect.right() / page.size.w) * GX as f32).ceil().clamp(0.0, GX as f32) as usize;
        let y0 = ((b.rect.y / page.size.h) * GY as f32).floor().clamp(0.0, (GY - 1) as f32) as usize;
        let y1 = ((b.rect.bottom() / page.size.h) * GY as f32).ceil().clamp(0.0, GY as f32) as usize;
        for gy in y0..y1 {
            for gx in x0..x1 {
                occ[gy * GX + gx] = true;
            }
        }
    }
    let filled_cells = occ.iter().filter(|&&v| v).count();
    let occupied_ratio = (filled_cells as f32 / (GX * GY) as f32).clamp(0.0, 1.0);
    let whitespace_pct = ((1.0 - occupied_ratio) * 100.0).clamp(0.0, 100.0);

    // Count bilingual words (Latin whitespace-delimited words + CJK ideographs / 2)
    let mut word_count = 0usize;
    let count_text = |s: &str| -> usize {
        let mut latin_words = 0usize;
        let mut in_word = false;
        let mut cjk = 0usize;
        for ch in s.chars() {
            if kerndeck_font::is_cjk_char(ch) {
                cjk += 1;
                in_word = false;
            } else if ch.is_alphanumeric() {
                if !in_word {
                    latin_words += 1;
                    in_word = true;
                }
            } else {
                in_word = false;
            }
        }
        latin_words + cjk.div_ceil(2)
    };
    for cmd in &page.commands {
        match cmd {
            DrawCmd::TextBox(tb) => {
                for p in &tb.paragraphs {
                    word_count += count_text(p);
                }
            }
            DrawCmd::Table(tbl) => {
                for row in &tbl.rows {
                    for cell in row {
                        word_count += count_text(&cell.text);
                    }
                }
            }
            _ => {}
        }
    }

    let mut advice = Vec::new();
    let _ = page_area;
    if doc_kind == DocKind::Deck && word_count > 180 {
        advice.push(format!(
            "High deck text density ({word_count} words > 180 guideline); consider tightening copy or splitting into a second slide."
        ));
    }
    if whitespace_pct < 16.0 {
        advice.push(format!(
            "Low whitespace ratio ({whitespace_pct:.1}% < 16%); consider increasing margins or moving detail to a companion slide."
        ));
    }
    if doc_kind == DocKind::Deck && !has_visual_anchor && word_count > 85 {
        advice.push(
            "Text-heavy slide without a visual anchor; consider adding a KPI strip, chart, table, or diagram."
                .to_string(),
        );
    }

    PageComposition {
        page: page.index + 1,
        whitespace_pct,
        word_count,
        element_count,
        has_visual_anchor,
        advice,
    }
}

fn audit_page(page: &PageScene, doc_kind: DocKind, out: &mut Vec<Defect>) {
    let page_num = page.index + 1;
    let safe_rect = Rect::new(
        page.margin.left - 2.0,
        page.margin.top - 2.0,
        page.size.w - page.margin.horizontal() + 4.0,
        page.size.h - page.margin.vertical() + 4.0,
    );
    // Reserve footer strip so content boxes never collide with footer rule / page number.
    let content_bottom_limit = page.size.h - page.margin.bottom - 14.0;

    let min_body_pt = match doc_kind {
        DocKind::Deck => 10.0_f32,
        DocKind::Report => 8.5_f32,
    };

    for b in &page.boxes {
        // 1. Text / Content Overflow inside allocated frame
        let over_x = b.content_rect.right() - b.rect.right();
        let over_y = b.content_rect.bottom() - b.rect.bottom();
        if over_x > 2.5 || over_y > 2.5 {
            out.push(Defect {
                page: page_num,
                kind: DefectKind::TextOverflow,
                element_id: b.id.clone(),
                label: b.label.clone(),
                severity_pts: over_x.max(over_y),
                message: format!(
                    "{} overflows frame (dx={:.1}pt, dy={:.1}pt)",
                    b.label,
                    over_x.max(0.0),
                    over_y.max(0.0)
                ),
            });
        }

        // 2. Safe Margin & Footer-Zone Violation
        if b.check_margin {
            let ink = Rect::new(
                b.rect.x.min(b.content_rect.x),
                b.rect.y.min(b.content_rect.y),
                b.rect.right().max(b.content_rect.right()) - b.rect.x.min(b.content_rect.x),
                b.rect.bottom().max(b.content_rect.bottom()) - b.rect.y.min(b.content_rect.y),
            );
            let mut margin_breach = 0.0_f32;
            if ink.x < safe_rect.x - 1.0 {
                margin_breach = margin_breach.max(safe_rect.x - ink.x);
            }
            if ink.right() > safe_rect.right() + 1.0 {
                margin_breach = margin_breach.max(ink.right() - safe_rect.right());
            }
            if ink.y < safe_rect.y - 1.0 {
                margin_breach = margin_breach.max(safe_rect.y - ink.y);
            }
            let bottom_cap = if b.kind == SemanticKind::Chrome {
                safe_rect.bottom() + 6.0
            } else {
                content_bottom_limit + 2.0
            };
            if ink.bottom() > bottom_cap {
                margin_breach = margin_breach.max(ink.bottom() - bottom_cap);
            }
            if margin_breach > 1.5 {
                out.push(Defect {
                    page: page_num,
                    kind: DefectKind::MarginViolation,
                    element_id: b.id.clone(),
                    label: b.label.clone(),
                    severity_pts: margin_breach,
                    message: format!(
                        "{} breaches safe margin/footer boundary by {:.1}pt",
                        b.label, margin_breach
                    ),
                });
            }
        }

        // 3. Minimum Readable Font Size Check
        if let Some(sz) = b.font_size_pt {
            let floor = match b.kind {
                SemanticKind::Title
                | SemanticKind::Subtitle
                | SemanticKind::Heading
                | SemanticKind::Body
                | SemanticKind::BulletList
                | SemanticKind::Callout => min_body_pt,
                SemanticKind::CodeBlock => 8.0,
                SemanticKind::Chrome | SemanticKind::Badge | SemanticKind::Chart => 7.5,
                _ => 8.0,
            };
            if sz + 0.05 < floor {
                out.push(Defect {
                    page: page_num,
                    kind: DefectKind::FontTooSmall,
                    element_id: b.id.clone(),
                    label: b.label.clone(),
                    severity_pts: floor - sz,
                    message: format!(
                        "{} font size {:.1}pt is below {:.1}pt readability floor",
                        b.label, sz, floor
                    ),
                });
            }
        }

        // 4. Exact WCAG 2.1 Contrast Ratio Check
        if let (Some(fg), Some(bg)) = (b.fg_color, b.bg_color) {
            let sz = b.font_size_pt.unwrap_or(12.0);
            let is_large = sz >= 18.0 || (sz >= 14.0 && b.is_bold_text);
            let req = if is_large { 3.0 } else { 4.5 };
            let ratio = Color::contrast_ratio(fg, bg);
            if ratio + 0.02 < req {
                out.push(Defect {
                    page: page_num,
                    kind: DefectKind::WcagContrast,
                    element_id: b.id.clone(),
                    label: b.label.clone(),
                    severity_pts: (req - ratio) as f32,
                    message: format!(
                        "{} fails WCAG AA contrast ({:.2}:1 < {:.1}:1, fg={} on bg={})",
                        b.label,
                        ratio,
                        req,
                        fg.to_hex_string(),
                        bg.to_hex_string()
                    ),
                });
            }
        }
    }

    // 5. Pairwise Element Overlap Detection among sibling elements in the same overlap_group
    let n = page.boxes.len();
    for i in 0..n {
        let a = &page.boxes[i];
        if !a.check_overlap {
            continue;
        }
        let a_eff = effective_bounds(a);
        for b in page.boxes.iter().skip(i + 1) {
            if !b.check_overlap || a.overlap_group != b.overlap_group {
                continue;
            }
            let b_eff = effective_bounds(b);
            let area = a_eff.intersection_area(b_eff);
            if area > 6.0 {
                out.push(Defect {
                    page: page_num,
                    kind: DefectKind::ElementOverlap,
                    element_id: format!("{}<->{}", a.id, b.id),
                    label: format!("{} / {}", a.label, b.label),
                    severity_pts: area.sqrt(),
                    message: format!(
                        "'{}' overlaps '{}' (intersection {:.1}pt²)",
                        a.label, b.label, area
                    ),
                });
            }
        }
    }
}

fn effective_bounds(b: &kerndeck_core::SemanticBox) -> Rect {
    let x0 = b.rect.x.min(b.content_rect.x);
    let y0 = b.rect.y.min(b.content_rect.y);
    let x1 = b.rect.right().max(b.content_rect.right());
    let y1 = b.rect.bottom().max(b.content_rect.bottom());
    // Inset slightly (0.5pt) so exact touching sibling edges don't false-trigger.
    Rect::new(x0 + 0.5, y0 + 0.5, (x1 - x0 - 1.0).max(0.0), (y1 - y0 - 1.0).max(0.0))
}
