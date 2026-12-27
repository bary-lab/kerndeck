//! Deep ECMA-376 / ISO 29500-2 OPC & OOXML package structural validator.

use crate::zip::read_zip_entries;
use kerndeck_core::xml::validate_xml_well_formed;
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct PptxAudit {
    pub total_entries: usize,
    pub slide_count: usize,
    pub shape_count: usize,
    pub text_box_count: usize,
    pub native_table_count: usize,
    pub native_chart_count: usize,
    pub embedded_xlsx_count: usize,
    pub group_count: usize,
    pub image_count: usize,
    pub notes_count: usize,
}

/// Strictly validate an OOXML `.pptx` byte buffer (ZIP CRC32, XML well-formedness, OPC targets,
/// Content_Types overrides, and DrawingML structural integrity).
pub fn verify_pptx_package(bytes: &[u8]) -> Result<PptxAudit, String> {
    if !bytes.starts_with(b"PK\x03\x04") {
        return Err("invalid ZIP magic header".to_string());
    }
    let entries = read_zip_entries(bytes)?;
    let map: BTreeMap<String, Vec<u8>> = entries.into_iter().map(|e| (e.name, e.data)).collect();

    for req in [
        "[Content_Types].xml",
        "_rels/.rels",
        "ppt/presentation.xml",
        "ppt/_rels/presentation.xml.rels",
        "ppt/slideMasters/slideMaster1.xml",
        "ppt/slideLayouts/slideLayout1.xml",
        "ppt/theme/theme1.xml",
    ] {
        if !map.contains_key(req) {
            return Err(format!("missing required OPC part: {req}"));
        }
    }

    let mut slide_count = 0usize;
    let mut shape_count = 0usize;
    let mut text_box_count = 0usize;
    let mut native_table_count = 0usize;
    let mut native_chart_count = 0usize;
    let mut embedded_xlsx_count = 0usize;
    let mut group_count = 0usize;
    let mut image_count = 0usize;
    let mut notes_count = 0usize;

    for (name, data) in &map {
        if name.ends_with(".xml") || name.ends_with(".rels") {
            let xml = std::str::from_utf8(data)
                .map_err(|e| format!("non-UTF8 XML in {name}: {e}"))?;
            validate_xml_well_formed(xml)
                .map_err(|e| format!("malformed XML in {name}: {e}"))?;

            if name.starts_with("ppt/slides/slide") && name.ends_with(".xml") {
                slide_count += 1;
                shape_count += xml.matches("<p:sp>").count() + xml.matches("<p:cxnSp>").count();
                text_box_count += xml.matches(r#"txBox="1""#).count();
                native_table_count += xml.matches("<a:tbl>").count();
                group_count += xml.matches("<p:grpSp>").count();
                image_count += xml.matches("<p:pic>").count();
                if xml.contains(r#"cx="-"#) || xml.contains(r#"cy="-"#) {
                    return Err(format!("negative EMU extent found in {name}"));
                }
            }
            if name.starts_with("ppt/notesSlides/notesSlide") && name.ends_with(".xml") {
                notes_count += 1;
            }
            if name.starts_with("ppt/charts/chart") && name.ends_with(".xml") {
                if !xml.contains("<c:chartSpace") {
                    return Err(format!("invalid chartSpace root in {name}"));
                }
                native_chart_count += 1;
            }
            if name.ends_with(".rels") {
                verify_rels_targets(name, xml, &map)?;
            }
        } else if name.starts_with("ppt/embeddings/") && name.ends_with(".xlsx") {
            // Recursively audit embedded SpreadsheetML `.xlsx` ZIP & XML integrity!
            let xlsx_entries = read_zip_entries(data)
                .map_err(|e| format!("invalid embedded xlsx zip {name}: {e}"))?;
            for xe in &xlsx_entries {
                if xe.name.ends_with(".xml") || xe.name.ends_with(".rels") {
                    let xxml = std::str::from_utf8(&xe.data)
                        .map_err(|e| format!("non-UTF8 XML in {name}!{}: {e}", xe.name))?;
                    validate_xml_well_formed(xxml)
                        .map_err(|e| format!("malformed XML in {name}!{}: {e}", xe.name))?;
                }
            }
            embedded_xlsx_count += 1;
        }
    }

    // Verify every Override PartName in `[Content_Types].xml` exists in the ZIP archive.
    let ct_xml = std::str::from_utf8(map.get("[Content_Types].xml").unwrap()).unwrap();
    let mut rest = ct_xml;
    while let Some(pos) = rest.find(r#"PartName="/"#) {
        rest = &rest[pos + 11..];
        if let Some(end) = rest.find('"') {
            let part = &rest[..end];
            if !map.contains_key(part) {
                return Err(format!("[Content_Types].xml references missing part '{part}'"));
            }
            rest = &rest[end + 1..];
        }
    }

    if slide_count == 0 {
        return Err("presentation has 0 slides".to_string());
    }

    Ok(PptxAudit {
        total_entries: map.len(),
        slide_count,
        shape_count,
        text_box_count,
        native_table_count,
        native_chart_count,
        embedded_xlsx_count,
        group_count,
        image_count,
        notes_count,
    })
}

fn verify_rels_targets(
    rels_path: &str,
    xml: &str,
    map: &BTreeMap<String, Vec<u8>>,
) -> Result<(), String> {
    // Base directory of the source part owning this `.rels` file.
    let base_dir = if rels_path == "_rels/.rels" {
        ""
    } else if let Some(prefix) = rels_path.strip_suffix(".rels") {
        // e.g. `ppt/slides/_rels/slide1.xml` -> `ppt/slides`
        prefix
            .rsplit_once("/_rels/")
            .map(|(d, _)| d)
            .unwrap_or("")
    } else {
        ""
    };

    let mut rest = xml;
    while let Some(pos) = rest.find(r#"Target=""#) {
        rest = &rest[pos + 8..];
        if let Some(end) = rest.find('"') {
            let target = &rest[..end];
            let tail = &rest[end + 1..];
            let tag_end = tail.find('>').unwrap_or(tail.len());
            let is_external = tail[..tag_end].contains(r#"TargetMode="External""#);
            if !is_external {
                let resolved = resolve_opc_path(base_dir, target);
                if !map.contains_key(&resolved) {
                    return Err(format!(
                        "broken relationship in {rels_path}: Target='{target}' resolved to missing '{resolved}'"
                    ));
                }
            }
            rest = &rest[end + 1..];
        }
    }
    Ok(())
}

fn resolve_opc_path(base_dir: &str, target: &str) -> String {
    let mut parts: Vec<&str> = if base_dir.is_empty() {
        Vec::new()
    } else {
        base_dir.split('/').collect()
    };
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
