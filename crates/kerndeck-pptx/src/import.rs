//! Pure-Rust OOXML `.pptx` corporate template & brand theme extractor.
//!
//! Reads `ppt/theme/theme1.xml`, `ppt/slideMasters/slideMaster1.xml`, `ppt/slides/slide1.xml`,
//! and optional `ppt/media/*` logos from any existing PowerPoint/Keynote/WPS `.pptx` file to
//! synthesize a WCAG-safe portable `BrandTheme` (`.kdtheme`).

use crate::zip::read_zip_entries;
use kerndeck_core::{BrandTheme, Color, FontFamily, inspect_image_bytes};
use std::collections::BTreeMap;
use std::path::Path;

/// Extract brand colors, typography classification, light/dark polarity, footer text, and
/// optional brand logo image from any `.pptx` byte buffer.
pub fn extract_brand_from_pptx(
    bytes: &[u8],
    logo_out_path: Option<&Path>,
) -> Result<BrandTheme, String> {
    let entries = read_zip_entries(bytes)?;
    let map: BTreeMap<String, Vec<u8>> = entries.into_iter().map(|e| (e.name, e.data)).collect();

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
    let tag = &tail[..tag_end];
    let needle = format!(r#"{attr_name}=""#);
    let a_pos = tag.find(&needle)? + needle.len();
    let rest = &tag[a_pos..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compile_pptx;
    use kerndeck_dsl::parse_document;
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
}
