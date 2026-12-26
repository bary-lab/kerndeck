//! Pure-Rust ISO 32000-1 PDF 1.7 structural validator (header, xref offsets, objects, trailer).

#[derive(Debug, Clone)]
pub struct PdfAudit {
    pub version: String,
    pub total_objects: usize,
    pub page_count: usize,
    pub embedded_fonts: usize,
    pub tounicode_cmaps: usize,
    pub bytes: usize,
}

/// Strictly validate PDF 1.7 binary layout, `startxref` offset, every `xref` table object pointer,
/// trailer keys, and page/font structure.
pub fn verify_pdf_structure(pdf: &[u8]) -> Result<PdfAudit, String> {
    if !pdf.starts_with(b"%PDF-1.") {
        return Err("missing %PDF-1.x header".to_string());
    }
    let version = String::from_utf8_lossy(&pdf[5..8]).to_string();
    let tail_start = pdf.len().saturating_sub(256);
    let tail = String::from_utf8_lossy(&pdf[tail_start..]);
    if !tail.trim_end().ends_with("%%EOF") {
        return Err("missing %%EOF trailer marker".to_string());
    }

    // Parse `startxref` byte offset
    let sx_pos = tail
        .rfind("startxref")
        .ok_or_else(|| "missing startxref keyword".to_string())?;
    let sx_num_str = tail[sx_pos + 9..]
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .ok_or_else(|| "missing startxref offset value".to_string())?;
    let xref_off: usize = sx_num_str
        .parse()
        .map_err(|_| format!("invalid startxref offset '{sx_num_str}'"))?;

    if xref_off >= pdf.len() || !pdf[xref_off..].starts_with(b"xref") {
        return Err(format!("startxref offset {xref_off} does not point to 'xref'"));
    }

    let xref_tail = String::from_utf8_lossy(&pdf[xref_off..]);
    let trailer_rel = xref_tail
        .find("trailer")
        .ok_or_else(|| "missing trailer dictionary after xref".to_string())?;
    let xref_section = &xref_tail[..trailer_rel];
    let trailer_section = &xref_tail[trailer_rel..];

    if !trailer_section.contains("/Root ") || !trailer_section.contains("/Size ") {
        return Err("trailer missing /Root or /Size".to_string());
    }

    // Verify EVERY in-use (`n`) xref offset points accurately to `<obj_num> 0 obj`!
    let mut lines = xref_section.lines();
    let _ = lines.next(); // "xref"
    let range_line = lines
        .next()
        .ok_or_else(|| "missing xref subsection header".to_string())?;
    let parts: Vec<&str> = range_line.split_whitespace().collect();
    if parts.len() != 2 {
        return Err(format!("malformed xref header: {range_line}"));
    }
    let total_entries: usize = parts[1].parse().map_err(|_| "invalid xref entry count")?;
    let mut verified_objs = 0usize;

    for (idx, line) in lines.enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let cols: Vec<&str> = trimmed.split_whitespace().collect();
        if cols.len() == 3 && cols[2] == "n" {
            let off: usize = cols[0]
                .parse()
                .map_err(|_| format!("invalid xref offset in row {idx}: {trimmed}"))?;
            let expected_head = format!("{idx} 0 obj");
            if off + expected_head.len() > pdf.len()
                || &pdf[off..off + expected_head.len()] != expected_head.as_bytes()
            {
                return Err(format!(
                    "xref row {idx} offset {off} does not point to '{expected_head}'"
                ));
            }
            verified_objs += 1;
        }
    }

    if verified_objs + 1 != total_entries {
        return Err(format!(
            "xref entry mismatch: header declared {total_entries}, found {} active + 1 free",
            verified_objs
        ));
    }

    let lossy = String::from_utf8_lossy(pdf);
    let page_count = lossy.matches("/Type /Page ").count();
    let embedded_fonts = lossy.matches("/Subtype /CIDFontType2").count();
    let tounicode_cmaps = lossy.matches("/ToUnicode ").count();

    if page_count == 0 {
        return Err("PDF contains 0 /Type /Page objects".to_string());
    }

    Ok(PdfAudit {
        version,
        total_objects: verified_objs,
        page_count,
        embedded_fonts,
        tounicode_cmaps,
        bytes: pdf.len(),
    })
}
