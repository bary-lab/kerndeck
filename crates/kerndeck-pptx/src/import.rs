//! Pure-Rust OOXML `.pptx` corporate template extractor & full presentation reverse-importer.
//!
//! Reads `ppt/presentation.xml`, `ppt/slides/slide*.xml`, `ppt/notesSlides/notesSlide*.xml`,
//! `ppt/theme/theme1.xml`, `ppt/slideMasters/slideMaster1.xml`, `docProps/core.xml`, and optional
//! `ppt/media/*` logos from any PowerPoint/Keynote/Google Slides/WPS `.pptx` archive to:
//! 1. Synthesize a WCAG-safe portable `BrandTheme` (`.kdtheme`), and
//! 2. Reverse-import slides, titles, subtitles, paragraphs, bullets, native `<a:tbl>` tables,
//!    transitions, and speaker notes into clean, recompilable `.kd` DSL or Markdown `.md`.

use crate::zip::read_zip_entries;
use kerndeck_core::xml::unescape_xml;
use kerndeck_core::{BrandTheme, Color, FontFamily, SlideTransition, inspect_image_bytes};
use std::collections::BTreeMap;
use std::path::Path;

/// Target source format for `kerndeck import-pptx`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportFormat {
    Kd,
    Markdown,
}

impl ImportFormat {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "kd" | "kerndeck" => Some(Self::Kd),
            "md" | "markdown" => Some(Self::Markdown),
            _ => None,
        }
    }
}

/// Extracted native `<a:tbl>` table from a `.pptx` slide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedTable {
    pub title: String,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

/// Logical body block extracted from a `.pptx` slide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportedBlock {
    Heading(String),
    Paragraph(String),
    Bullets(Vec<String>),
    Table(ImportedTable),
}

/// Single reverse-imported slide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedSlide {
    pub index: usize,
    pub is_cover: bool,
    pub title: String,
    pub subtitle: String,
    pub kicker: String,
    pub meta: String,
    pub transition: SlideTransition,
    pub notes: Option<String>,
    pub blocks: Vec<ImportedBlock>,
}

/// Complete reverse-imported presentation deck.
#[derive(Debug, Clone)]
pub struct ImportedDeck {
    pub title: String,
    pub author: String,
    pub aspect_4x3: bool,
    pub brand: Option<BrandTheme>,
    pub theme_name: String,
    pub footer: Option<String>,
    pub slides: Vec<ImportedSlide>,
}

/// Extract brand colors, typography classification, light/dark polarity, footer text, and
/// optional brand logo image from any `.pptx` byte buffer.
pub fn extract_brand_from_pptx(
    bytes: &[u8],
    logo_out_path: Option<&Path>,
) -> Result<BrandTheme, String> {
    let entries = read_zip_entries(bytes)?;
    let map: BTreeMap<String, Vec<u8>> = entries.into_iter().map(|e| (e.name, e.data)).collect();
    extract_brand_from_map(&map, logo_out_path)
}

fn extract_brand_from_map(
    map: &BTreeMap<String, Vec<u8>>,
    logo_out_path: Option<&Path>,
) -> Result<BrandTheme, String> {

    // Locate primary theme XML (`ppt/theme/theme1.xml` or first `ppt/theme/theme*.xml`).
    let theme_xml = map
        .get("ppt/theme/theme1.xml")
        .or_else(|| {
            map.iter()
                .find(|(k, _)| k.starts_with("ppt/theme/theme") && k.ends_with(".xml"))
                .map(|(_, v)| v)
        })
        .and_then(|b| std::str::from_utf8(b).ok())
        .ok_or_else(|| "no ppt/theme/theme*.xml found in .pptx archive".to_string())?;

    let name = extract_attr(theme_xml, "<a:clrScheme", "name")
        .or_else(|| extract_attr(theme_xml, "<a:theme", "name"))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Imported PPTX Brand".to_string());

    let dk1 = extract_scheme_color(theme_xml, "dk1").unwrap_or(Color::rgb(15, 23, 42));
    let lt1 = extract_scheme_color(theme_xml, "lt1").unwrap_or(Color::rgb(255, 255, 255));
    let dk2 = extract_scheme_color(theme_xml, "dk2").unwrap_or(dk1);

    let mut accents: Vec<Color> = Vec::new();
    for i in 1..=6 {
        if let Some(c) = extract_scheme_color(theme_xml, &format!("accent{i}")) {
            accents.push(c);
        }
    }
    if accents.is_empty() {
        accents.push(Color::rgb(29, 78, 216));
    }
    if accents.len() == 1 {
        accents.push(dk2);
    }

    // Detect actual canvas background color from slideMaster1 or slide2/slide1 if explicitly overridden.
    let explicit_bg = map
        .get("ppt/slides/slide2.xml")
        .or_else(|| map.get("ppt/slides/slide1.xml"))
        .or_else(|| map.get("ppt/slideMasters/slideMaster1.xml"))
        .and_then(|b| std::str::from_utf8(b).ok())
        .and_then(extract_slide_bg_color);

    let raw_bg = explicit_bg.unwrap_or(lt1);
    let is_dark = raw_bg.relative_luminance() < 0.22;

    let (bg, surface, ink) = if is_dark {
        let canvas = if raw_bg.relative_luminance() < 0.22 {
            raw_bg
        } else {
            dk1
        };
        let surf = canvas.lighten(0.06);
        let text = if lt1.relative_luminance() > 0.55 {
            lt1
        } else {
            Color::rgb(248, 250, 252)
        };
        (canvas, surf, text)
    } else {
        let canvas = raw_bg;
        let surf = if canvas.relative_luminance() > 0.96 {
            Color::WHITE
        } else {
            canvas.lerp(Color::WHITE, 0.55)
        };
        let text = if dk1.relative_luminance() < 0.20 {
            dk1
        } else {
            Color::rgb(15, 23, 42)
        };
        (canvas, surf, text)
    };

    // Typography classification from `<a:majorFont>` & `<a:minorFont>`
    let major_typeface = extract_font_section_typeface(theme_xml, "majorFont");
    let minor_typeface = extract_font_section_typeface(theme_xml, "minorFont");
    let heading_family = major_typeface
        .as_deref()
        .map(classify_font_family)
        .unwrap_or(FontFamily::Sans);
    let body_family = minor_typeface
        .as_deref()
        .map(classify_font_family)
        .unwrap_or(FontFamily::Sans);

    // Optional footer extraction from slide master placeholder `<p:ph type="ftr"`
    let footer = map
        .get("ppt/slideMasters/slideMaster1.xml")
        .or_else(|| map.get("ppt/slides/slide1.xml"))
        .and_then(|b| std::str::from_utf8(b).ok())
        .and_then(extract_footer_placeholder_text);

    // Optional logo extraction from `ppt/media/` (prefer smallest PNG/JPEG logo image <= 600 KB)
    let mut logo_path = None;
    if let Some(out_logo) = logo_out_path {
        let best_media = map
            .iter()
            .filter(|(k, v)| {
                k.starts_with("ppt/media/")
                    && (k.ends_with(".png") || k.ends_with(".jpg") || k.ends_with(".jpeg"))
                    && v.len() <= 600_000
                    && inspect_image_bytes(v).is_ok()
            })
            .min_by_key(|(_, v)| v.len());

        if let Some((_, img_bytes)) = best_media {
            if let Some(parent) = out_logo.parent()
                && !parent.as_os_str().is_empty()
            {
                let _ = std::fs::create_dir_all(parent);
            }
            if std::fs::write(out_logo, img_bytes).is_ok() {
                logo_path = Some(out_logo.display().to_string());
            }
        }
    }

    // Ensure palette has at least 6 clean hex colors for charts.
    let mut chart_palette: Vec<String> = accents.iter().copied().map(Color::to_hex_string).collect();
    let fallback_accents = ["#1D4ED8", "#0F766E", "#B45309", "#6366F1", "#DB2777", "#0284C7"];
    for fb in fallback_accents {
        if chart_palette.len() >= 6 {
            break;
        }
        chart_palette.push(fb.to_string());
    }

    let base = if is_dark {
        "keynote-dark"
    } else if heading_family == FontFamily::Serif {
        if raw_bg.r > 245 && raw_bg.g > 235 && raw_bg.b < 245 {
            "financial"
        } else {
            "editorial"
        }
    } else {
        "executive"
    };

    Ok(BrandTheme {
        name,
        base: base.to_string(),
        is_dark,
        bg: bg.to_hex_string(),
        surface: surface.to_hex_string(),
        ink: ink.to_hex_string(),
        accent: accents[0].to_hex_string(),
        accent_secondary: accents[1].to_hex_string(),
        chart_palette,
        heading_family,
        body_family,
        footer,
        logo_path,
    })
}

fn extract_scheme_color(xml: &str, tag: &str) -> Option<Color> {
    let open = format!("<a:{tag}>");
    let close = format!("</a:{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    let slice = &xml[start..end];
    extract_first_hex_color(slice)
}

fn extract_first_hex_color(slice: &str) -> Option<Color> {
    if let Some(pos) = slice.find("<a:srgbClr")
        && let Some(val) = extract_attr(&slice[pos..], "<a:srgbClr", "val")
        && let Some(c) = Color::parse(&format!("#{val}"))
    {
        return Some(c);
    }
    if let Some(pos) = slice.find("<a:sysClr")
        && let Some(val) = extract_attr(&slice[pos..], "<a:sysClr", "lastClr")
        && let Some(c) = Color::parse(&format!("#{val}"))
    {
        return Some(c);
    }
    None
}

fn extract_slide_bg_color(xml: &str) -> Option<Color> {
    let start = xml.find("<p:bg>")?;
    let end = xml[start..].find("</p:bg>")? + start;
    let slice = &xml[start..end];
    extract_first_hex_color(slice)
}

fn extract_font_section_typeface(xml: &str, section: &str) -> Option<String> {
    let open = format!("<a:{section}>");
    let close = format!("</a:{section}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    extract_attr(&xml[start..end], "<a:latin", "typeface")
}

fn extract_footer_placeholder_text(xml: &str) -> Option<String> {
    let pos = xml.find(r#"type="ftr""#)?;
    let tail = &xml[pos..];
    let sp_end = tail.find("</p:sp>").unwrap_or(tail.len());
    let slice = &tail[..sp_end];
    let t_start = slice.find("<a:t>")? + 5;
    let t_end = slice[t_start..].find("</a:t>")? + t_start;
    let text = slice[t_start..t_end].trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

fn extract_attr(xml: &str, elem_prefix: &str, attr_name: &str) -> Option<String> {
    let pos = xml.find(elem_prefix)?;
    let tail = &xml[pos..];
    let tag_end = tail.find('>')?;
    extract_attr_in_tag(&tail[..tag_end], attr_name)
}

fn classify_font_family(typeface: &str) -> FontFamily {
    let low = typeface.to_ascii_lowercase();
    if low.contains("mono")
        || low.contains("menlo")
        || low.contains("consolas")
        || low.contains("courier")
        || low.contains("code")
    {
        FontFamily::Mono
    } else if low.contains("serif")
        || low.contains("georgia")
        || low.contains("times")
        || low.contains("garamond")
        || low.contains("baskerville")
        || low.contains("cambria")
        || low.contains("palatino")
        || low.contains("didot")
        || low.contains("songti")
        || low.contains("simsun")
        || low.contains("playfair")
        || low.contains("merriweather")
    {
        FontFamily::Serif
    } else {
        FontFamily::Sans
    }
}

/// Reverse-import any standard OOXML `.pptx` byte buffer into a structured `ImportedDeck`.
pub fn import_pptx_deck(bytes: &[u8]) -> Result<ImportedDeck, String> {
    let entries = read_zip_entries(bytes)?;
    let map: BTreeMap<String, Vec<u8>> = entries.into_iter().map(|e| (e.name, e.data)).collect();

    let brand = extract_brand_from_map(&map, None).ok();
    let theme_name = brand
        .as_ref()
        .map(|b| b.base.clone())
        .unwrap_or_else(|| "executive".to_string());

    let core_xml = map
        .get("docProps/core.xml")
        .and_then(|b| std::str::from_utf8(b).ok())
        .unwrap_or("");
    let mut deck_title = extract_tag_text(core_xml, "dc:title").unwrap_or_default();
    let author = extract_tag_text(core_xml, "dc:creator").unwrap_or_default();

    let pres_xml = map
        .get("ppt/presentation.xml")
        .and_then(|b| std::str::from_utf8(b).ok())
        .unwrap_or("");
    let (slide_w_pt, slide_h_pt) = extract_slide_size_pt(pres_xml);
    let aspect_4x3 = slide_h_pt > 1.0 && (slide_w_pt / slide_h_pt) < 1.5;

    let slide_paths = resolve_slide_paths(&map, pres_xml);
    if slide_paths.is_empty() {
        return Err("no ppt/slides/slide*.xml parts found in .pptx archive".to_string());
    }

    let mut footer_counts: Vec<(String, usize)> = Vec::new();
    let mut slides = Vec::with_capacity(slide_paths.len());

    for (idx, slide_path) in slide_paths.iter().enumerate() {
        let Some(raw) = map.get(slide_path).and_then(|b| std::str::from_utf8(b).ok()) else {
            continue;
        };
        let notes = extract_slide_notes(&map, slide_path, idx + 1);
        let slide = parse_slide_xml(
            raw,
            idx,
            slide_w_pt,
            slide_h_pt,
            notes,
            &mut footer_counts,
        );
        slides.push(slide);
    }

    if slides.is_empty() {
        return Err("failed to decode any UTF-8 slide XML in .pptx archive".to_string());
    }

    if deck_title.trim().is_empty() {
        deck_title = slides
            .first()
            .map(|s| s.title.clone())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| "Imported Presentation".to_string());
    }

    let footer = brand
        .as_ref()
        .and_then(|b| b.footer.clone())
        .or_else(|| {
            footer_counts
                .into_iter()
                .filter(|(txt, _)| !txt.is_empty())
                .max_by_key(|(_, count)| *count)
                .map(|(txt, _)| txt)
        });

    Ok(ImportedDeck {
        title: deck_title,
        author,
        aspect_4x3,
        brand,
        theme_name,
        footer,
        slides,
    })
}

/// Reverse-import any `.pptx` archive directly into immediately recompilable `.kd` or `.md` source.
pub fn import_pptx_to_source(
    bytes: &[u8],
    fmt: ImportFormat,
    theme_override: Option<&str>,
) -> Result<(ImportedDeck, String), String> {
    let deck = import_pptx_deck(bytes)?;
    let source = render_imported_deck(&deck, fmt, theme_override);
    Ok((deck, source))
}

/// Render an `ImportedDeck` into clean, immediately recompilable `.kd` DSL or Markdown `.md`.
pub fn render_imported_deck(
    deck: &ImportedDeck,
    fmt: ImportFormat,
    theme_override: Option<&str>,
) -> String {
    match fmt {
        ImportFormat::Kd => render_imported_kd(deck, theme_override),
        ImportFormat::Markdown => render_imported_markdown(deck, theme_override),
    }
}

fn resolve_slide_paths(map: &BTreeMap<String, Vec<u8>>, pres_xml: &str) -> Vec<String> {
    let rels_xml = map
        .get("ppt/_rels/presentation.xml.rels")
        .and_then(|b| std::str::from_utf8(b).ok())
        .unwrap_or("");
    let rels = parse_relationships(rels_xml);

    let mut ordered = Vec::new();
    if let Some(lst_start) = pres_xml.find("<p:sldIdLst")
        && let Some(lst_end) = pres_xml[lst_start..].find("</p:sldIdLst>")
    {
        let slice = &pres_xml[lst_start..lst_start + lst_end];
        let mut cursor = 0;
        while let Some(pos) = slice[cursor..].find("<p:sldId") {
            let abs = cursor + pos;
            let tail = &slice[abs..];
            let Some(end) = tail.find('>') else {
                break;
            };
            let tag = &tail[..=end];
            if let Some(rid) = extract_attr_in_tag(tag, "r:id")
                && let Some((_, target, _)) = rels.iter().find(|(id, _, _)| id == &rid)
            {
                let norm = normalize_rel_target("ppt/", target);
                if map.contains_key(&norm) && !ordered.contains(&norm) {
                    ordered.push(norm);
                }
            }
            cursor = abs + end + 1;
        }
    }

    if !ordered.is_empty() {
        return ordered;
    }

    // Fallback: enumerate all `ppt/slides/slide*.xml` sorted numerically.
    let mut found: Vec<(usize, String)> = map
        .keys()
        .filter(|k| k.starts_with("ppt/slides/slide") && k.ends_with(".xml"))
        .map(|k| (extract_trailing_number(k), k.clone()))
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    found.into_iter().map(|(_, k)| k).collect()
}

fn extract_trailing_number(path: &str) -> usize {
    let stem = path.rsplit('/').next().unwrap_or(path);
    let stem = stem.strip_suffix(".xml").unwrap_or(stem);
    let digits: String = stem
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    let rev: String = digits.chars().rev().collect();
    rev.parse::<usize>().unwrap_or(usize::MAX)
}

fn parse_relationships(xml: &str) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    let mut cursor = 0;
    while let Some(pos) = xml[cursor..].find("<Relationship") {
        let abs = cursor + pos;
        let tail = &xml[abs..];
        let Some(end) = tail.find('>') else {
            break;
        };
        let tag = &tail[..=end];
        if let (Some(id), Some(target)) = (
            extract_attr_in_tag(tag, "Id"),
            extract_attr_in_tag(tag, "Target"),
        ) {
            let rtype = extract_attr_in_tag(tag, "Type").unwrap_or_default();
            out.push((id, target, rtype));
        }
        cursor = abs + end + 1;
    }
    out
}

fn normalize_rel_target(base_dir: &str, target: &str) -> String {
    let target = target.trim().replace('\\', "/");
    if let Some(abs) = target.strip_prefix('/') {
        return abs.to_string();
    }
    let mut parts: Vec<&str> = base_dir
        .trim_end_matches('/')
        .split('/')
        .filter(|s| !s.is_empty())
        .collect();
    for seg in target.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

fn extract_slide_size_pt(pres_xml: &str) -> (f32, f32) {
    if let Some(pos) = pres_xml.find("<p:sldSz") {
        let tail = &pres_xml[pos..];
        if let Some(end) = tail.find('>') {
            let tag = &tail[..=end];
            if let (Some(cx), Some(cy)) = (
                extract_attr_in_tag(tag, "cx").and_then(|s| s.parse::<f64>().ok()),
                extract_attr_in_tag(tag, "cy").and_then(|s| s.parse::<f64>().ok()),
            ) && cx > 0.0
                && cy > 0.0
            {
                return ((cx / 12_700.0) as f32, (cy / 12_700.0) as f32);
            }
        }
    }
    (960.0, 540.0)
}

fn extract_slide_notes(
    map: &BTreeMap<String, Vec<u8>>,
    slide_path: &str,
    slide_num: usize,
) -> Option<String> {
    let fname = slide_path.rsplit('/').next().unwrap_or("");
    let rels_path = format!("ppt/slides/_rels/{fname}.rels");
    let mut notes_path = None;
    if let Some(rels_xml) = map.get(&rels_path).and_then(|b| std::str::from_utf8(b).ok()) {
        for (_, target, rtype) in parse_relationships(rels_xml) {
            if rtype.ends_with("/notesSlide") || target.contains("notesSlides/") {
                notes_path = Some(normalize_rel_target("ppt/slides/", &target));
                break;
            }
        }
    }
    let candidate = notes_path.unwrap_or_else(|| format!("ppt/notesSlides/notesSlide{slide_num}.xml"));
    let notes_xml = map
        .get(&candidate)
        .and_then(|b| std::str::from_utf8(b).ok())?;

    let mut lines = Vec::new();
    for sp in iter_elements(notes_xml, "p:sp") {
        if let Some(ph) = extract_attr(sp, "<p:ph", "type")
            && matches!(ph.as_str(), "sldNum" | "sldImg" | "hdr" | "ftr" | "dt")
        {
            continue;
        }
        if let Some(tx) = extract_element(sp, "p:txBody") {
            for p in iter_elements(tx, "a:p") {
                let text = extract_paragraph_text(p);
                let trimmed = text.trim();
                if !trimmed.is_empty() && !trimmed.chars().all(|c| c.is_ascii_digit()) {
                    lines.push(trimmed.to_string());
                }
            }
        }
    }
    let joined = lines.join(" ").trim().to_string();
    if joined.is_empty() {
        None
    } else {
        Some(joined)
    }
}

#[derive(Debug, Clone)]
struct ExtractedShape {
    x_pt: f32,
    y_pt: f32,
    font_pt: f32,
    ph_type: Option<String>,
    paragraphs: Vec<(String, bool)>, // (text, is_bullet)
}

fn bump_footer_count(counts: &mut Vec<(String, usize)>, txt: String) {
    if let Some((_, c)) = counts.iter_mut().find(|(k, _)| k == &txt) {
        *c += 1;
    } else {
        counts.push((txt, 1));
    }
}

fn parse_slide_xml(
    xml: &str,
    slide_idx: usize,
    slide_w_pt: f32,
    slide_h_pt: f32,
    notes: Option<String>,
    footer_counts: &mut Vec<(String, usize)>,
) -> ImportedSlide {
    let transition = detect_slide_transition(xml);
    let cleaned = strip_noisy_groups(xml);

    // 1. Extract native `<a:tbl>` tables together with their graphicFrame coordinates
    let mut tables: Vec<(ImportedTable, f32, f32, f32)> = Vec::new();
    for frame in iter_elements(&cleaned, "p:graphicFrame") {
        if let Some(tbl_xml) = extract_element(frame, "a:tbl")
            && let Some(tbl) = parse_ooxml_table(tbl_xml)
        {
            let (tx, ty) = extract_shape_pos_pt(frame);
            let tw = extract_attr(frame, "<a:ext", "cx")
                .and_then(|v| v.parse::<f64>().ok())
                .map_or(400.0, |cx| (cx / 12_700.0) as f32);
            tables.push((tbl, tx, ty, tw));
        }
    }
    if tables.is_empty() {
        for tbl_xml in iter_elements(&cleaned, "a:tbl") {
            if let Some(tbl) = parse_ooxml_table(tbl_xml) {
                tables.push((tbl, 0.0, 0.0, 0.0));
            }
        }
    }

    // 2. Extract `<p:sp>` text shapes
    let mut shapes = Vec::new();
    for sp in iter_elements(&cleaned, "p:sp") {
        let ph_type = extract_attr(sp, "<p:ph", "type");
        if let Some(ph) = ph_type.as_deref()
            && matches!(ph, "sldNum" | "dt" | "hdr")
        {
            continue;
        }
        let Some(tx) = extract_element(sp, "p:txBody") else {
            continue;
        };
        let (x_pt, y_pt) = extract_shape_pos_pt(sp);
        let default_font = match ph_type.as_deref() {
            Some("ctrTitle" | "title") => 30.0,
            Some("subTitle") => 18.0,
            _ => 14.0,
        };
        let (raw_paras, max_font, all_wrapped_lines) = parse_txbody_paragraphs(tx, default_font);
        if raw_paras.is_empty() {
            continue;
        }

        // Capture footer placeholders or bottom-band footer chrome.
        if ph_type.as_deref() == Some("ftr") {
            let txt = join_wrapped_lines(&raw_paras.iter().map(|(s, _)| s.as_str()).collect::<Vec<_>>());
            if !txt.is_empty() && !looks_like_page_number(&txt) {
                bump_footer_count(footer_counts, txt);
            }
            continue;
        }
        if ph_type.is_none() && y_pt > slide_h_pt * 0.87 && max_font <= 10.5 {
            let txt = join_wrapped_lines(&raw_paras.iter().map(|(s, _)| s.as_str()).collect::<Vec<_>>());
            if !txt.is_empty() && !looks_like_page_number(&txt) && x_pt < slide_w_pt * 0.75 {
                bump_footer_count(footer_counts, txt);
            }
            continue;
        }

        let any_bullet = raw_paras.iter().any(|(_, b)| *b);
        let paragraphs = if all_wrapped_lines && !any_bullet && ph_type.is_none() {
            let refs: Vec<&str> = raw_paras.iter().map(|(s, _)| s.as_str()).collect();
            let joined = join_wrapped_lines(&refs);
            if joined.is_empty() {
                Vec::new()
            } else {
                vec![(joined, false)]
            }
        } else {
            let is_body_ph = ph_type.as_deref() == Some("body");
            raw_paras
                .into_iter()
                .map(|(s, b)| (s, b || is_body_ph))
                .collect()
        };

        if !paragraphs.is_empty() {
            shapes.push(ExtractedShape {
                x_pt,
                y_pt,
                font_pt: max_font,
                ph_type,
                paragraphs,
            });
        }
    }

    // Sort top-to-bottom (in 18pt vertical bands), then left-to-right.
    shapes.sort_by(|a, b| {
        let ba = (a.y_pt / 18.0).round() as i32;
        let bb = (b.y_pt / 18.0).round() as i32;
        ba.cmp(&bb).then_with(|| {
            a.x_pt
                .partial_cmp(&b.x_pt)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    });

    // 3. Identify Title, Kicker, and Subtitle
    let mut title_idx = shapes
        .iter()
        .position(|s| matches!(s.ph_type.as_deref(), Some("ctrTitle" | "title")));
    let has_ctr_title = title_idx
        .and_then(|i| shapes[i].ph_type.as_deref())
        == Some("ctrTitle");

    if title_idx.is_none() {
        // Largest heading font (>= 17.5 pt) in upper 58% of slide.
        let mut best: Option<(usize, f32, f32)> = None;
        for (i, s) in shapes.iter().enumerate() {
            let first_len = s.paragraphs.first().map_or(0, |(t, _)| t.chars().count());
            if s.y_pt <= slide_h_pt * 0.58 && s.font_pt >= 17.5 && first_len <= 140 {
                let replace = match best {
                    None => true,
                    Some((_, bf, by)) => {
                        s.font_pt > bf + 1.0 || ((s.font_pt - bf).abs() <= 1.0 && s.y_pt < by)
                    }
                };
                if replace {
                    best = Some((i, s.font_pt, s.y_pt));
                }
            }
        }
        title_idx = best.map(|(i, _, _)| i);
    }
    if title_idx.is_none() {
        title_idx = shapes
            .iter()
            .position(|s| s.paragraphs.len() == 1 && s.paragraphs[0].0.chars().count() <= 110);
    }

    let mut used = vec![false; shapes.len()];
    let mut title = String::new();
    let mut title_y = 0.0_f32;
    if let Some(ti) = title_idx {
        used[ti] = true;
        title = shapes[ti]
            .paragraphs
            .iter()
            .map(|(t, _)| t.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        title_y = shapes[ti].y_pt;
    }

    let mut kicker = String::new();
    if title_idx.is_some() {
        for (i, s) in shapes.iter().enumerate() {
            if used[i] || s.paragraphs.len() != 1 || s.paragraphs[0].1 {
                continue;
            }
            let text = &s.paragraphs[0].0;
            if s.y_pt + 2.0 < title_y && s.font_pt <= 13.0 && text.chars().count() <= 64 {
                kicker = text.clone();
                used[i] = true;
                break;
            }
        }
    }

    let mut subtitle = String::new();
    if let Some(si) = shapes
        .iter()
        .enumerate()
        .position(|(i, s)| !used[i] && s.ph_type.as_deref() == Some("subTitle"))
    {
        used[si] = true;
        subtitle = shapes[si]
            .paragraphs
            .iter()
            .map(|(t, _)| t.as_str())
            .collect::<Vec<_>>()
            .join(" ");
    } else if title_idx.is_some() {
        for (i, s) in shapes.iter().enumerate() {
            if used[i] || s.paragraphs.len() != 1 || s.paragraphs[0].1 {
                continue;
            }
            let text = &s.paragraphs[0].0;
            if s.y_pt > title_y + 4.0
                && s.y_pt < title_y + 135.0
                && s.font_pt >= 12.0
                && text.chars().count() <= 170
                && (slide_idx == 0 || shapes.len() >= 3)
            {
                subtitle = text.clone();
                used[i] = true;
                break;
            }
        }
    }

    // Match short headings sitting directly above native tables as `table.title`.
    for (tbl, tx, ty, tw) in &mut tables {
        if *ty <= 1.0 {
            continue;
        }
        for (i, s) in shapes.iter().enumerate() {
            if used[i] || s.paragraphs.len() != 1 || s.paragraphs[0].1 {
                continue;
            }
            let txt = s.paragraphs[0].0.trim();
            if s.x_pt >= *tx - 16.0
                && s.x_pt <= *tx + *tw + 16.0
                && s.y_pt < *ty
                && *ty - s.y_pt <= 38.0
                && txt.chars().count() <= 80
            {
                tbl.title = txt.to_string();
                used[i] = true;
                break;
            }
        }
    }

    // 4. Remaining text items -> clean deduplicated headings, paragraphs & bullets
    let mut seen: Vec<String> = Vec::new();
    if !title.is_empty() {
        seen.push(title.clone());
    }
    if !subtitle.is_empty() {
        seen.push(subtitle.clone());
    }
    if !kicker.is_empty() {
        seen.push(kicker.clone());
    }

    let mut remaining_items: Vec<(String, bool, bool)> = Vec::new(); // (text, is_bullet, is_heading)
    for (i, s) in shapes.iter().enumerate() {
        if used[i] {
            continue;
        }
        let is_short_heading = s.paragraphs.len() == 1
            && !s.paragraphs[0].1
            && s.font_pt >= 13.5
            && s.paragraphs[0].0.chars().count() <= 56;
        for (text, is_bullet) in &s.paragraphs {
            let trimmed = text.trim();
            if trimmed.is_empty()
                || looks_like_page_number(trimmed)
                || is_ornamental_token(trimmed)
            {
                continue;
            }
            if !seen.iter().any(|existing| existing == trimmed) {
                seen.push(trimmed.to_string());
                remaining_items.push((trimmed.to_string(), *is_bullet, is_short_heading));
            }
        }
    }

    let is_cover = slide_idx == 0
        && (has_ctr_title || (tables.is_empty() && remaining_items.len() <= 2));

    let mut meta = String::new();
    let mut blocks = Vec::new();
    if is_cover {
        if !remaining_items.is_empty() {
            meta = remaining_items
                .iter()
                .map(|(t, _, _)| t.as_str())
                .collect::<Vec<_>>()
                .join(" · ");
        }
    } else {
        let mut cur_bullets: Vec<String> = Vec::new();
        for (idx_item, (text, is_bullet, is_heading)) in remaining_items.into_iter().enumerate() {
            if is_heading && idx_item == 0 && cur_bullets.is_empty() {
                blocks.push(ImportedBlock::Heading(text));
            } else if is_bullet || text.chars().count() <= 135 {
                cur_bullets.push(text);
            } else {
                if !cur_bullets.is_empty() {
                    blocks.push(ImportedBlock::Bullets(std::mem::take(&mut cur_bullets)));
                }
                blocks.push(ImportedBlock::Paragraph(text));
            }
        }
        if !cur_bullets.is_empty() {
            if cur_bullets.len() == 1 && tables.is_empty() && blocks.is_empty() {
                blocks.push(ImportedBlock::Paragraph(cur_bullets.remove(0)));
            } else {
                blocks.push(ImportedBlock::Bullets(cur_bullets));
            }
        }
        for (tbl, _, _, _) in tables {
            blocks.push(ImportedBlock::Table(tbl));
        }
    }

    if title.is_empty() {
        title = format!("Slide {}", slide_idx + 1);
    }

    ImportedSlide {
        index: slide_idx + 1,
        is_cover,
        title,
        subtitle,
        kicker,
        meta,
        transition,
        notes,
        blocks,
    }
}

fn detect_slide_transition(xml: &str) -> SlideTransition {
    let Some(pos) = xml.find("<p:transition") else {
        return SlideTransition::None;
    };
    let tail = &xml[pos..];
    let slice = tail
        .find("</p:transition>")
        .map(|e| &tail[..e])
        .unwrap_or(&tail[..tail.len().min(256)]);
    if slice.contains("<p:push") {
        SlideTransition::Push
    } else if slice.contains("<p:wipe") {
        SlideTransition::Wipe
    } else {
        SlideTransition::Fade
    }
}

/// Remove `<p:grpSp>` blocks corresponding to raw chart plot axes (`Plot:...`) or inline SVG
/// vectors (`SVG Vector`) so axis tick numbers do not pollute imported slide prose.
fn strip_noisy_groups(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut cursor = 0;
    while let Some(rel) = xml[cursor..].find("<p:grpSp>") {
        let abs = cursor + rel;
        let after = &xml[abs..];
        let header_end = after.find("</p:nvGrpSpPr>").unwrap_or(0);
        let group_name = if header_end > 0 {
            extract_attr(&after[..header_end], "<p:cNvPr", "name").unwrap_or_default()
        } else {
            String::new()
        };
        if group_name.starts_with("Plot:") || group_name == "SVG Vector" {
            out.push_str(&xml[cursor..abs]);
            if let Some(skip_len) = find_balanced_group_end(after) {
                cursor = abs + skip_len;
                continue;
            }
        }
        out.push_str(&xml[cursor..abs + 9]);
        cursor = abs + 9;
    }
    out.push_str(&xml[cursor..]);
    out
}

fn find_balanced_group_end(slice: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut i = 0;
    while i < slice.len() {
        let rest = &slice[i..];
        let next_open = rest.find("<p:grpSp>");
        let next_close = rest.find("</p:grpSp>");
        match (next_open, next_close) {
            (Some(o), Some(c)) if o < c => {
                depth += 1;
                i += o + 9;
            }
            (_, Some(c)) => {
                depth = depth.saturating_sub(1);
                i += c + 10;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => return None,
        }
    }
    None
}

fn parse_ooxml_table(tbl_xml: &str) -> Option<ImportedTable> {
    let mut all_rows: Vec<Vec<String>> = Vec::new();
    for tr in iter_elements(tbl_xml, "a:tr") {
        let mut row = Vec::new();
        for tc in iter_elements(tr, "a:tc") {
            let mut cell_parts = Vec::new();
            for p in iter_elements(tc, "a:p") {
                let t = extract_paragraph_text(p);
                let trimmed = t.trim();
                if !trimmed.is_empty() {
                    cell_parts.push(trimmed.to_string());
                }
            }
            row.push(cell_parts.join(" "));
        }
        if row.iter().any(|c| !c.is_empty()) {
            all_rows.push(row);
        }
    }
    if all_rows.len() < 2 {
        return None;
    }
    let cols = all_rows.iter().map(Vec::len).max().unwrap_or(0);
    if cols < 2 {
        return None;
    }
    for row in &mut all_rows {
        while row.len() < cols {
            row.push(String::new());
        }
    }
    let headers = all_rows.remove(0);
    Some(ImportedTable {
        title: String::new(),
        headers,
        rows: all_rows,
    })
}

fn extract_shape_pos_pt(sp: &str) -> (f32, f32) {
    if let Some(pos) = sp.find("<a:off") {
        let tail = &sp[pos..];
        if let Some(end) = tail.find('>') {
            let tag = &tail[..=end];
            let x = extract_attr_in_tag(tag, "x")
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(0.0);
            let y = extract_attr_in_tag(tag, "y")
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(0.0);
            return ((x / 12_700.0) as f32, (y / 12_700.0) as f32);
        }
    }
    (0.0, 0.0)
}

fn parse_txbody_paragraphs(tx: &str, default_font_pt: f32) -> (Vec<(String, bool)>, f32, bool) {
    let mut out = Vec::new();
    let mut max_font = 0.0_f32;
    let mut all_wrapped = true;

    for p in iter_elements(tx, "a:p") {
        let raw_text = extract_paragraph_text(p);
        let trimmed = raw_text.trim();
        if trimmed.is_empty() {
            continue;
        }
        let has_zero_spc_aft = p.contains(r#"<a:spcAft><a:spcPts val="0"/>"#)
            && p.contains(r#"marL="0" indent="0""#);
        if !has_zero_spc_aft {
            all_wrapped = false;
        }

        // Track maximum run font size in points (`sz` is hundredths of pt).
        let mut r_cursor = 0;
        while let Some(rpos) = p[r_cursor..].find("<a:rPr") {
            let abs = r_cursor + rpos;
            let tail = &p[abs..];
            let Some(end) = tail.find('>') else {
                break;
            };
            if let Some(sz) = extract_attr_in_tag(&tail[..=end], "sz")
                .and_then(|s| s.parse::<f32>().ok())
            {
                max_font = max_font.max(sz / 100.0);
            }
            r_cursor = abs + end + 1;
        }

        let xml_bullet = p.contains("<a:buChar")
            || p.contains("<a:buAutoNum")
            || p.contains("<a:buBlip");
        let (clean_text, prefix_bullet) = strip_leading_bullet_marker(trimmed);
        if !clean_text.is_empty() {
            out.push((clean_text.to_string(), xml_bullet || prefix_bullet));
        }
    }

    if max_font <= 0.1 {
        max_font = default_font_pt;
    }
    let wrapped = all_wrapped && out.len() > 1;
    (out, max_font, wrapped)
}

fn strip_leading_bullet_marker(s: &str) -> (&str, bool) {
    for prefix in ["• ", "▪ ", "▸ ", "‣ ", "◦ ", "- ", "– ", "— "] {
        if let Some(rest) = s.strip_prefix(prefix) {
            return (rest.trim(), true);
        }
    }
    (s, false)
}

fn join_wrapped_lines(lines: &[&str]) -> String {
    let mut out = String::new();
    for line in lines {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        if !out.is_empty() {
            let prev = out.chars().last().unwrap_or(' ');
            let next = t.chars().next().unwrap_or(' ');
            let both_cjk = is_cjk(prev) && is_cjk(next);
            if !both_cjk && !prev.is_whitespace() && !prev.eq(&'-') {
                out.push(' ');
            }
        }
        out.push_str(t);
    }
    out
}

fn is_cjk(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3000..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xAC00..=0xD7AF | 0xFF00..=0xFFEF
    )
}

fn looks_like_page_number(s: &str) -> bool {
    let t = s.trim();
    if t.is_empty() || t.len() > 16 {
        return false;
    }
    if t.chars().all(|c| c.is_ascii_digit() || c == '/' || c == ' ') {
        return true;
    }
    let low = t.to_ascii_lowercase();
    if let Some(rest) = low.strip_prefix("page ") {
        return rest
            .chars()
            .all(|c| c.is_ascii_digit() || c == '/' || c == ' ' || c == 'o' || c == 'f');
    }
    false
}

fn is_ornamental_token(s: &str) -> bool {
    matches!(s.trim(), "•" | "|" | "/" | "·" | "-" | "—" | "→" | "✓" | "✕")
}

fn extract_paragraph_text(p_xml: &str) -> String {
    let mut out = String::new();
    let mut cursor = 0;
    while cursor < p_xml.len() {
        let rest = &p_xml[cursor..];
        let next_t = rest.find("<a:t");
        let next_br = rest.find("<a:br");
        match (next_t, next_br) {
            (Some(tp), Some(bp)) if bp < tp => {
                if !out.is_empty() && !out.ends_with(' ') {
                    out.push(' ');
                }
                cursor += bp + 5;
            }
            (Some(tp), _) => {
                let abs = cursor + tp;
                let tail = &p_xml[abs..];
                // Confirm `<a:t>` or `<a:t ...>` (not `<a:tbl>` / `<a:tc>` / `<a:tr>`).
                let next_ch = tail.as_bytes().get(4).copied();
                if !matches!(next_ch, Some(b'>') | Some(b' ') | Some(b'\t') | Some(b'\n')) {
                    cursor = abs + 4;
                    continue;
                }
                let Some(gt) = tail.find('>') else {
                    break;
                };
                if tail[..gt].ends_with('/') {
                    cursor = abs + gt + 1;
                    continue;
                }
                let content_start = abs + gt + 1;
                if let Some(end_rel) = p_xml[content_start..].find("</a:t>") {
                    let raw = &p_xml[content_start..content_start + end_rel];
                    out.push_str(&unescape_xml(raw));
                    cursor = content_start + end_rel + 6;
                } else {
                    break;
                }
            }
            _ => break,
        }
    }
    out
}

fn extract_tag_text(xml: &str, tag: &str) -> Option<String> {
    let inner = extract_element(xml, tag)?;
    let trimmed = unescape_xml(inner.trim());
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn extract_element<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    iter_elements(xml, tag).into_iter().next()
}

fn iter_elements<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let mut open = String::with_capacity(tag.len() + 1);
    open.push('<');
    open.push_str(tag);
    let mut close = String::with_capacity(tag.len() + 3);
    close.push_str("</");
    close.push_str(tag);
    close.push('>');
    let mut results = Vec::new();
    let mut cursor = 0;
    while let Some(rel) = xml[cursor..].find(&open) {
        let abs = cursor + rel;
        let tail = &xml[abs..];
        let next_b = tail.as_bytes().get(open.len()).copied();
        if !matches!(
            next_b,
            Some(b'>') | Some(b' ') | Some(b'\t') | Some(b'\n') | Some(b'\r') | Some(b'/')
        ) {
            cursor = abs + open.len();
            continue;
        }
        let Some(gt) = tail.find('>') else {
            break;
        };
        if tail[..gt].ends_with('/') {
            cursor = abs + gt + 1;
            continue;
        }
        let body_start = abs + gt + 1;
        if let Some(end_rel) = xml[body_start..].find(&close) {
            let body_end = body_start + end_rel;
            results.push(&xml[body_start..body_end]);
            cursor = body_end + close.len();
        } else {
            break;
        }
    }
    results
}

fn extract_attr_in_tag(tag: &str, attr_name: &str) -> Option<String> {
    let mut needle = String::with_capacity(attr_name.len() + 2);
    needle.push_str(attr_name);
    needle.push_str("=\"");
    let pos = tag.find(&needle)? + needle.len();
    let rest = &tag[pos..];
    let end = rest.find('"')?;
    Some(unescape_xml(&rest[..end]))
}

fn push_kd_quoted(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            '\t' => out.push_str("  "),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_kv(out: &mut String, prefix: &str, val: &str, quoted: bool) {
    if val.is_empty() {
        return;
    }
    out.push_str(prefix);
    if quoted {
        push_kd_quoted(out, val);
    } else {
        out.push_str(val);
    }
    out.push('\n');
}

fn push_indent(out: &mut String, depth: usize) {
    for _ in 0..depth {
        out.push_str("  ");
    }
}

fn render_imported_kd(deck: &ImportedDeck, theme_override: Option<&str>) -> String {
    let mut out = String::new();
    let theme = theme_override.unwrap_or(&deck.theme_name);
    let size = if deck.aspect_4x3 { "4:3" } else { "16:9" };

    out.push_str("doc {\n  kind: deck\n");
    push_kv(&mut out, "  theme: ", theme, false);
    push_kv(&mut out, "  size: ", size, false);
    push_kv(&mut out, "  title: ", &deck.title, true);
    push_kv(&mut out, "  author: ", &deck.author, true);
    if let Some(f) = &deck.footer {
        push_kv(&mut out, "  footer: ", f, true);
    }
    if theme_override.is_none()
        && let Some(b) = &deck.brand
    {
        push_kv(&mut out, "  accent: ", &b.accent, true);
    }
    out.push_str("}\n");

    for slide in &deck.slides {
        out.push('\n');
        if slide.is_cover {
            out.push_str("slide cover {\n");
            push_kv(&mut out, "  kicker: ", &slide.kicker, true);
            push_kv(&mut out, "  title: ", &slide.title, true);
            push_kv(&mut out, "  subtitle: ", &slide.subtitle, true);
            push_kv(&mut out, "  meta: ", &slide.meta, true);
            if slide.transition != SlideTransition::None {
                push_kv(&mut out, "  transition: ", slide.transition.as_str(), false);
            }
            if let Some(notes) = &slide.notes {
                push_kv(&mut out, "  notes: ", notes, true);
            }
            out.push_str("}\n");
            continue;
        }

        out.push_str("slide ");
        push_kd_quoted(&mut out, &slide.title);
        out.push_str(" {\n");
        push_kv(&mut out, "  kicker: ", &slide.kicker, true);
        push_kv(&mut out, "  subtitle: ", &slide.subtitle, true);
        if slide.transition != SlideTransition::None {
            push_kv(&mut out, "  transition: ", slide.transition.as_str(), false);
        }
        if let Some(notes) = &slide.notes {
            push_kv(&mut out, "  notes: ", notes, true);
        }

        // Separate tables vs prose/bullets so slides with both render cleanly side-by-side.
        let mut prose_blocks: Vec<&ImportedBlock> = Vec::new();
        let mut table_blocks: Vec<&ImportedTable> = Vec::new();
        for b in &slide.blocks {
            match b {
                ImportedBlock::Table(t) => table_blocks.push(t),
                other => prose_blocks.push(other),
            }
        }

        if !prose_blocks.is_empty() && !table_blocks.is_empty() {
            out.push_str("  grid cols=2 gap=14 grow=1 {\n    card");
            let mut start_idx = 0;
            if let Some(ImportedBlock::Heading(h)) = prose_blocks.first() {
                out.push_str(" title=");
                push_kd_quoted(&mut out, h);
                start_idx = 1;
            }
            out.push_str(" tone=soft grow=1 {\n");
            for b in &prose_blocks[start_idx..] {
                write_kd_block(&mut out, b, 3);
            }
            out.push_str("    }\n    col gap=10 grow=1 {\n");
            for t in &table_blocks {
                write_kd_table(&mut out, t, 3);
            }
            out.push_str("    }\n  }\n");
        } else if table_blocks.is_empty()
            && prose_blocks.len() == 1
            && let ImportedBlock::Bullets(items) = prose_blocks[0]
            && items.len() >= 7
        {
            // Split dense corporate bullet lists into a clean 2-column grid for zero overflow.
            let mid = items.len().div_ceil(2);
            out.push_str("  grid cols=2 gap=14 grow=1 {\n");
            for chunk in [&items[..mid], &items[mid..]] {
                out.push_str("    card tone=soft grow=1 {\n      bullets size=12 gap=6 {\n");
                for it in chunk {
                    push_kv(&mut out, "        - ", it, true);
                }
                out.push_str("      }\n    }\n");
            }
            out.push_str("  }\n");
        } else {
            for b in &slide.blocks {
                write_kd_block(&mut out, b, 1);
            }
        }

        out.push_str("}\n");
    }

    out
}

fn write_kd_block(out: &mut String, block: &ImportedBlock, depth: usize) {
    match block {
        ImportedBlock::Heading(h) => {
            push_indent(out, depth);
            push_kv(out, "h3 ", h, true);
        }
        ImportedBlock::Paragraph(p) => {
            push_indent(out, depth);
            push_kv(out, "text ", p, true);
        }
        ImportedBlock::Bullets(items) => {
            push_indent(out, depth);
            if items.len() > 6 {
                out.push_str("bullets size=11.5 gap=5 {\n");
            } else {
                out.push_str("bullets size=13 gap=7 {\n");
            }
            for it in items {
                push_indent(out, depth + 1);
                push_kv(out, "- ", it, true);
            }
            push_indent(out, depth);
            out.push_str("}\n");
        }
        ImportedBlock::Table(t) => write_kd_table(out, t, depth),
    }
}

fn push_kd_row(out: &mut String, depth: usize, prefix: &str, cells: &[String]) {
    push_indent(out, depth + 1);
    out.push_str(prefix);
    out.push('[');
    for (i, c) in cells.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        push_kd_quoted(out, c);
    }
    out.push_str("]\n");
}

fn write_kd_table(out: &mut String, t: &ImportedTable, depth: usize) {
    push_indent(out, depth);
    out.push_str("table");
    if !t.title.is_empty() {
        out.push_str(" title=");
        push_kd_quoted(out, &t.title);
    }
    if t.rows.len() >= 5 {
        out.push_str(" compact=true");
    }
    out.push_str(" {\n");
    push_kd_row(out, depth, "headers: ", &t.headers);
    for row in &t.rows {
        push_kd_row(out, depth, "row: ", row);
    }
    push_indent(out, depth);
    out.push_str("}\n");
}

fn md_escape_cell(s: &str) -> String {
    s.replace('|', "\\|").replace(['\r', '\n'], " ")
}

fn md_sanitize_comment(s: &str) -> String {
    s.replace("-->", "—>").replace('\n', " ").replace('\r', "")
}

fn render_imported_markdown(deck: &ImportedDeck, theme_override: Option<&str>) -> String {
    let mut out = String::new();
    let theme = theme_override.unwrap_or(&deck.theme_name);
    let size = if deck.aspect_4x3 { "4:3" } else { "16:9" };

    out.push_str("---\nkind: deck\n");
    push_kv(&mut out, "theme: ", theme, false);
    push_kv(&mut out, "size: ", size, false);
    push_kv(&mut out, "title: ", &deck.title, true);
    push_kv(&mut out, "author: ", &deck.author, true);
    if let Some(f) = &deck.footer {
        push_kv(&mut out, "footer: ", f, true);
    }
    if theme_override.is_none()
        && let Some(b) = &deck.brand
    {
        push_kv(&mut out, "accent: ", &b.accent, true);
    }
    out.push_str("---\n");

    for (idx, slide) in deck.slides.iter().enumerate() {
        if idx > 0 {
            out.push_str("\n---\n");
        }
        out.push('\n');

        let mut directives = Vec::new();
        if slide.is_cover {
            directives.push("variant: cover".to_string());
        }
        if !slide.kicker.is_empty() {
            directives.push(format!("kicker: {}", md_sanitize_comment(&slide.kicker)));
        }
        if slide.transition != SlideTransition::None {
            directives.push(format!("transition: {}", slide.transition.as_str()));
        }
        if !directives.is_empty() {
            out.push_str("<!-- ");
            out.push_str(&directives.join(" | "));
            out.push_str(" -->\n");
        }
        if let Some(notes) = &slide.notes {
            out.push_str("<!-- notes: ");
            out.push_str(&md_sanitize_comment(notes));
            out.push_str(" -->\n");
        }

        out.push_str("# ");
        out.push_str(&slide.title);
        out.push_str("\n\n");
        if !slide.subtitle.is_empty() {
            out.push_str("> ");
            out.push_str(&slide.subtitle);
            out.push_str("\n\n");
        }
        if slide.is_cover {
            if !slide.meta.is_empty() {
                out.push_str(&slide.meta);
                out.push_str("\n\n");
            }
            continue;
        }

        let mut prose_blocks: Vec<&ImportedBlock> = Vec::new();
        let mut table_blocks: Vec<&ImportedTable> = Vec::new();
        for b in &slide.blocks {
            match b {
                ImportedBlock::Table(t) => table_blocks.push(t),
                other => prose_blocks.push(other),
            }
        }

        if !prose_blocks.is_empty() && !table_blocks.is_empty() {
            out.push_str("::: columns\n::: col\n");
            for b in &prose_blocks {
                write_md_block(&mut out, b);
            }
            out.push_str("::: col\n");
            for t in &table_blocks {
                write_md_table(&mut out, t);
            }
            out.push_str(":::\n");
        } else if table_blocks.is_empty()
            && prose_blocks.len() == 1
            && let ImportedBlock::Bullets(items) = prose_blocks[0]
            && items.len() >= 7
        {
            let mid = items.len().div_ceil(2);
            out.push_str("::: columns\n::: col\n");
            for it in &items[..mid] {
                push_kv(&mut out, "- ", it, false);
            }
            out.push_str("::: col\n");
            for it in &items[mid..] {
                push_kv(&mut out, "- ", it, false);
            }
            out.push_str(":::\n");
        } else {
            for b in &slide.blocks {
                write_md_block(&mut out, b);
            }
        }
    }

    out
}

fn write_md_block(out: &mut String, block: &ImportedBlock) {
    match block {
        ImportedBlock::Heading(h) => {
            out.push_str("### ");
            out.push_str(h);
            out.push_str("\n\n");
        }
        ImportedBlock::Paragraph(p) => {
            out.push_str(p);
            out.push_str("\n\n");
        }
        ImportedBlock::Bullets(items) => {
            for it in items {
                push_kv(out, "- ", it, false);
            }
            out.push('\n');
        }
        ImportedBlock::Table(t) => write_md_table(out, t),
    }
}

fn push_md_row(out: &mut String, cells: &[String]) {
    out.push_str("| ");
    for (i, c) in cells.iter().enumerate() {
        if i > 0 {
            out.push_str(" | ");
        }
        out.push_str(&md_escape_cell(c));
    }
    out.push_str(" |\n");
}

fn write_md_table(out: &mut String, t: &ImportedTable) {
    if !t.title.is_empty() {
        out.push_str("### ");
        out.push_str(&t.title);
        out.push_str("\n\n");
    }
    push_md_row(out, &t.headers);
    out.push_str("| ");
    for i in 0..t.headers.len() {
        if i > 0 {
            out.push_str(" | ");
        }
        out.push_str("---");
    }
    out.push_str(" |\n");
    for row in &t.rows {
        push_md_row(out, row);
    }
    out.push('\n');
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compile_pptx;
    use crate::zip::ZipWriter;
    use kerndeck_dsl::{parse_auto, parse_document};
    use kerndeck_font::FontRegistry;
    use kerndeck_layout::layout_document;

    #[test]
    fn extracts_brand_theme_from_compiled_financial_and_dark_pptx() {
        let fonts = FontRegistry::load_system();
        let fin_src = r##"
doc { kind: deck theme: financial size: 16:9 title: "FT Corp" }
slide cover { title: "Cover" }
slide "Body" { text "Hello corporate template" }
"##;
        let doc = parse_document(fin_src).unwrap();
        let scene = layout_document(&doc, &fonts);
        let pptx = compile_pptx(&scene).unwrap();

        let brand = extract_brand_from_pptx(&pptx, None).expect("extract financial brand");
        assert!(!brand.is_dark);
        assert_eq!(brand.heading_family, FontFamily::Serif);
        assert_eq!(brand.accent.to_ascii_uppercase(), "#881337");

        // Dark keynote extraction
        let dark_src = r##"
doc { kind: deck theme: keynote-dark size: 16:9 title: "Dark Corp" }
slide cover { title: "Dark Cover" }
slide "Body" { text "Dark slide" }
"##;
        let doc2 = parse_document(dark_src).unwrap();
        let scene2 = layout_document(&doc2, &fonts);
        let pptx2 = compile_pptx(&scene2).unwrap();
        let brand2 = extract_brand_from_pptx(&pptx2, None).expect("extract dark brand");
        assert!(brand2.is_dark);
        assert_eq!(brand2.heading_family, FontFamily::Sans);
    }

    #[test]
    fn parses_microsoft_office_sysclr_lastclr_attributes() {
        let xml = r#"<a:theme name="Contoso"><a:themeElements><a:clrScheme name="Contoso Brand">
            <a:dk1><a:sysClr val="windowText" lastClr="102030"/></a:dk1>
            <a:lt1><a:sysClr val="window" lastClr="FAF9F6"/></a:lt1>
            <a:accent1><a:srgbClr val="D9381E"/></a:accent1>
            <a:accent2><a:srgbClr val="1B4965"/></a:accent2>
        </a:clrScheme><a:fontScheme name="Contoso">
            <a:majorFont><a:latin typeface="Cambria"/></a:majorFont>
            <a:minorFont><a:latin typeface="Calibri"/></a:minorFont>
        </a:fontScheme></a:themeElements></a:theme>"#;
        assert_eq!(extract_scheme_color(xml, "dk1"), Some(Color::rgb(0x10, 0x20, 0x30)));
        assert_eq!(extract_scheme_color(xml, "lt1"), Some(Color::rgb(0xFA, 0xF9, 0xF6)));
        assert_eq!(extract_scheme_color(xml, "accent1"), Some(Color::rgb(0xD9, 0x38, 0x1E)));
        assert_eq!(
            classify_font_family(&extract_font_section_typeface(xml, "majorFont").unwrap()),
            FontFamily::Serif
        );
        assert_eq!(
            classify_font_family(&extract_font_section_typeface(xml, "minorFont").unwrap()),
            FontFamily::Sans
        );
    }

    #[test]
    fn reverse_imports_standard_powerpoint_placeholders_tables_notes_and_transitions() {
        let mut zip = ZipWriter::new();
        zip.add_file(
            "docProps/core.xml",
            br#"<cp:coreProperties><dc:title>Contoso Q4 Strategy</dc:title><dc:creator>Strategy Team</dc:creator></cp:coreProperties>"#,
        );
        zip.add_file(
            "ppt/theme/theme1.xml",
            br#"<a:theme name="Contoso"><a:themeElements><a:clrScheme name="Contoso">
                <a:dk1><a:srgbClr val="111827"/></a:dk1>
                <a:lt1><a:srgbClr val="FFFFFF"/></a:lt1>
                <a:accent1><a:srgbClr val="0F766E"/></a:accent1>
                <a:accent2><a:srgbClr val="1D4ED8"/></a:accent2>
            </a:clrScheme><a:fontScheme name="Contoso">
                <a:majorFont><a:latin typeface="Calibri"/></a:majorFont>
                <a:minorFont><a:latin typeface="Calibri"/></a:minorFont>
            </a:fontScheme></a:themeElements></a:theme>"#,
        );
        zip.add_file(
            "ppt/presentation.xml",
            br#"<p:presentation><p:sldIdLst><p:sldId id="256" r:id="rId1"/><p:sldId id="257" r:id="rId2"/></p:sldIdLst><p:sldSz cx="12192000" cy="6858000"/></p:presentation>"#,
        );
        zip.add_file(
            "ppt/_rels/presentation.xml.rels",
            br#"<Relationships>
                <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide1.xml"/>
                <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide2.xml"/>
            </Relationships>"#,
        );
        zip.add_file(
            "ppt/slides/slide1.xml",
            br#"<p:sld><p:cSld><p:spTree>
                <p:sp><p:nvSpPr><p:cNvPr id="2" name="Title 1"/><p:nvPr><p:ph type="ctrTitle"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>Q4 Board Review &amp; Plan</a:t></a:r></a:p></p:txBody></p:sp>
                <p:sp><p:nvSpPr><p:cNvPr id="3" name="Subtitle 2"/><p:nvPr><p:ph type="subTitle"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>Global Expansion &amp; Margin Expansion</a:t></a:r></a:p></p:txBody></p:sp>
            </p:spTree></p:cSld><p:transition spd="med"><p:fade/></p:transition></p:sld>"#,
        );
        zip.add_file(
            "ppt/slides/slide2.xml",
            r#"<p:sld><p:cSld><p:spTree>
                <p:sp><p:nvSpPr><p:cNvPr id="2" name="Title 1"/><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>Regional Performance</a:t></a:r></a:p></p:txBody></p:sp>
                <p:sp><p:nvSpPr><p:cNvPr id="3" name="Body 2"/><p:nvPr><p:ph type="body"/></p:nvPr></p:nvSpPr><p:txBody>
                    <a:p><a:pPr><a:buChar char="•"/></a:pPr><a:r><a:t>EMEA ARR grew +64% YoY</a:t></a:r></a:p>
                    <a:p><a:pPr><a:buChar char="•"/></a:pPr><a:r><a:t>APAC gross margin reached 79%</a:t></a:r></a:p>
                </p:txBody></p:sp>
                <p:graphicFrame><a:graphic><a:graphicData><a:tbl>
                    <a:tr><a:tc><a:txBody><a:p><a:r><a:t>Region</a:t></a:r></a:p></a:txBody></a:tc><a:tc><a:txBody><a:p><a:r><a:t>ARR</a:t></a:r></a:p></a:txBody></a:tc></a:tr>
                    <a:tr><a:tc><a:txBody><a:p><a:r><a:t>EMEA</a:t></a:r></a:p></a:txBody></a:tc><a:tc><a:txBody><a:p><a:r><a:t>$22.4M</a:t></a:r></a:p></a:txBody></a:tc></a:tr>
                </a:tbl></a:graphicData></a:graphic></p:graphicFrame>
            </p:spTree></p:cSld><p:transition spd="med"><p:push dir="l"/></p:transition></p:sld>"#.as_bytes(),
        );
        zip.add_file(
            "ppt/slides/_rels/slide2.xml.rels",
            br#"<Relationships><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesSlide" Target="../notesSlides/notesSlide2.xml"/></Relationships>"#,
        );
        zip.add_file(
            "ppt/notesSlides/notesSlide2.xml",
            br#"<p:notes><p:cSld><p:spTree>
                <p:sp><p:nvSpPr><p:cNvPr id="2" name="Notes"/><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>Emphasize EMEA net retention at 142%.</a:t></a:r></a:p></p:txBody></p:sp>
                <p:sp><p:nvSpPr><p:cNvPr id="3" name="Num"/><p:nvPr><p:ph type="sldNum"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>2</a:t></a:r></a:p></p:txBody></p:sp>
            </p:spTree></p:cSld></p:notes>"#,
        );

        let bytes = zip.finish();
        let (deck, kd_src) =
            import_pptx_to_source(&bytes, ImportFormat::Kd, None).expect("import to kd");
        assert_eq!(deck.title, "Contoso Q4 Strategy");
        assert_eq!(deck.author, "Strategy Team");
        assert_eq!(deck.slides.len(), 2);
        assert!(deck.slides[0].is_cover);
        assert_eq!(deck.slides[0].title, "Q4 Board Review & Plan");
        assert_eq!(deck.slides[0].transition, SlideTransition::Fade);
        assert_eq!(deck.slides[1].transition, SlideTransition::Push);
        assert_eq!(
            deck.slides[1].notes.as_deref(),
            Some("Emphasize EMEA net retention at 142%.")
        );

        // Generated `.kd` and `.md` (with theme restyle) MUST parse & compile cleanly!
        let parsed_kd = parse_document(&kd_src).expect("reparse imported .kd");
        assert_eq!(parsed_kd.slides.len(), 2);
        assert_eq!(parsed_kd.slides[1].transition, Some(SlideTransition::Push));
        assert!(parsed_kd.slides[1].notes.as_deref().unwrap().contains("142%"));

        let (_, md_src) = import_pptx_to_source(&bytes, ImportFormat::Markdown, Some("keynote-dark"))
            .expect("import to md");
        assert!(md_src.contains("theme: keynote-dark"));
        assert!(md_src.contains("| Region | ARR |"));
        let parsed_md = parse_auto(&md_src, Some("restyled.md")).expect("reparse imported .md");
        assert_eq!(parsed_md.theme, "keynote-dark");
        assert_eq!(parsed_md.slides.len(), 2);
        assert!(parsed_md.slides[1].notes.as_deref().unwrap().contains("142%"));
    }

    #[test]
    fn roundtrips_compiled_kerndeck_pptx_to_kd_and_md() {
        let fonts = FontRegistry::load_system();
        let src = r##"
doc {
  kind: deck
  theme: executive
  size: 16:9
  title: "Executive Commercial Review"
  author: "KernDeck Lab"
  footer: "CONFIDENTIAL · 2026"
  transition: fade
}
slide cover {
  kicker: "FY2026 REVIEW"
  title: "Autonomous AI Publishing"
  subtitle: "Deterministic PPTX, PDF, SVG & PNG at 1 MB"
  meta: "Q4 Board Briefing"
  notes: "Welcome board members to the Q4 engineering review."
}
slide "Unit Economics & Platform Comparison" {
  kicker: "01 · BENCHMARKS"
  transition: wipe
  notes: "Highlight sub-1MB footprint and zero-overflow accuracy."
  bullets {
    - "Zero external runtime: no Node, Python, or Chromium required"
    - "True glyph metrics prevent overflow across Latin and CJK scripts"
    - "Editable native PowerPoint shapes, tables, and Excel-backed charts"
  }
  table {
    headers: ["Engine", "Footprint", "Overflow QA"]
    row: ["KernDeck", "0.97 MB", "100% Verified"]
    row: ["Headless HTML", "350 MB", "Manual"]
  }
}
"##;
        let orig_doc = parse_document(src).expect("parse");
        let orig_scene = layout_document(&orig_doc, &fonts);
        let pptx = compile_pptx(&orig_scene).expect("compile pptx");

        let (deck, kd_out) =
            import_pptx_to_source(&pptx, ImportFormat::Kd, Some("keynote-dark")).expect("import");
        assert_eq!(deck.slides.len(), 2);
        assert_eq!(deck.slides[1].transition, SlideTransition::Wipe);
        assert!(deck.slides[1].notes.as_deref().unwrap().contains("sub-1MB"));

        let reparsed = parse_document(&kd_out).expect("reparse .kd");
        assert_eq!(reparsed.theme, "keynote-dark");
        assert_eq!(reparsed.slides.len(), 2);
        let recompiled = compile_pptx(&layout_document(&reparsed, &fonts)).expect("recompile");
        assert!(recompiled.starts_with(b"PK\x03\x04"));
    }
}
