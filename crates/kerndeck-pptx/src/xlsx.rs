//! Pure-Rust ISO/IEC 29500 SpreadsheetML `.xlsx` generator embedded inside OOXML `.pptx`
//! (`ppt/embeddings/Microsoft_Excel_WorksheetN.xlsx`) so PowerPoint's "Edit Data in Excel"
//! opens live editable cells for every `--native-charts` chart.

use crate::zip::ZipWriter;
use kerndeck_core::NativeChart;
use kerndeck_core::xml::escape_xml;
use std::fmt::Write as _;

const XML_DECL: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;

/// Convert 0-based column index (`0 -> A`, `1 -> B`, ..., `26 -> AA`) into Excel column letters.
pub fn excel_col_letter(mut col: usize) -> String {
    let mut out = Vec::new();
    loop {
        out.push((b'A' + (col % 26) as u8) as char);
        if col < 26 {
            break;
        }
        col = col / 26 - 1;
    }
    out.into_iter().rev().collect()
}

/// Compile a `NativeChart`'s categories + series into a minimal, strictly spec-valid `.xlsx`
/// workbook (`Sheet1` with column A = categories, columns B.. = series values).
pub fn build_chart_xlsx(chart: &NativeChart) -> Vec<u8> {
    let mut zip = ZipWriter::new();

    zip.add_file("[Content_Types].xml", XLSX_CONTENT_TYPES.as_bytes());
    zip.add_file("_rels/.rels", XLSX_ROOT_RELS.as_bytes());
    zip.add_file("xl/workbook.xml", XLSX_WORKBOOK.as_bytes());
    zip.add_file("xl/_rels/workbook.xml.rels", XLSX_WORKBOOK_RELS.as_bytes());
    zip.add_file("xl/styles.xml", XLSX_STYLES.as_bytes());
    zip.add_file("xl/worksheets/sheet1.xml", build_sheet1_xml(chart).as_bytes());

    zip.finish()
}

fn build_sheet1_xml(chart: &NativeChart) -> String {
    let max_rows = chart.labels.len().max(
        chart
            .series
            .iter()
            .map(|s| s.values.len())
            .max()
            .unwrap_or(0),
    );
    let last_col = excel_col_letter(chart.series.len());
    let last_row = max_rows + 1;

    let mut s = format!(
        r#"{XML_DECL}
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <dimension ref="A1:{last_col}{last_row}"/>
  <sheetViews><sheetView workbookViewId="0"/></sheetViews>
  <sheetFormatPr defaultRowHeight="15"/>
  <sheetData>
    <row r="1">
      <c r="A1" t="inlineStr"><is><t>Category</t></is></c>
"#
    );

    for (si, ser) in chart.series.iter().enumerate() {
        let col = excel_col_letter(si + 1);
        let _ = writeln!(
            s,
            r#"      <c r="{col}1" t="inlineStr"><is><t>{}</t></is></c>"#,
            escape_xml(&ser.name)
        );
    }
    s.push_str("    </row>\n");

    for row_idx in 0..max_rows {
        let r = row_idx + 2;
        let lbl = chart
            .labels
            .get(row_idx)
            .map(|x| x.as_str())
            .unwrap_or("");
        let _ = writeln!(
            s,
            r#"    <row r="{r}">
      <c r="A{r}" t="inlineStr"><is><t>{}</t></is></c>"#,
            escape_xml(lbl)
        );
        for (si, ser) in chart.series.iter().enumerate() {
            let col = excel_col_letter(si + 1);
            let val = ser.values.get(row_idx).copied().unwrap_or(0.0);
            let _ = writeln!(s, r#"      <c r="{col}{r}"><v>{val}</v></c>"#);
        }
        s.push_str("    </row>\n");
    }

    s.push_str(
        r#"  </sheetData>
</worksheet>"#,
    );
    s
}

const XLSX_CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
  <Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
  <Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>
</Types>"#;

const XLSX_ROOT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#;

const XLSX_WORKBOOK: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <sheets>
    <sheet name="Sheet1" sheetId="1" r:id="rId1"/>
  </sheets>
</workbook>"#;

const XLSX_WORKBOOK_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
</Relationships>"#;

const XLSX_STYLES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <fonts count="1"><font><sz val="11"/><name val="Calibri"/></font></fonts>
  <fills count="1"><fill><patternFill patternType="none"/></fill></fills>
  <borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders>
  <cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>
  <cellXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/></cellXfs>
</styleSheet>"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zip::read_zip_entries;
    use kerndeck_core::xml::validate_xml_well_formed;
    use kerndeck_core::{Color, NativeChartKind, NativeChartSeries, Rect};

    #[test]
    fn generates_valid_embedded_xlsx_workbook_for_chart() {
        let chart = NativeChart {
            group_id: "p1_plot_1".into(),
            rect: Rect::new(0.0, 0.0, 400.0, 200.0),
            kind: NativeChartKind::Bar,
            title: "ARR".into(),
            unit: "M".into(),
            labels: vec!["Q1".into(), "Q2".into(), "Q3".into()],
            series: vec![NativeChartSeries {
                name: "Cloud".into(),
                color: Color::rgb(29, 78, 216),
                values: vec![12.0, 24.5, 41.0],
            }],
            palette: vec![Color::rgb(29, 78, 216)],
            show_legend: true,
            show_values: true,
            bg_color: Color::WHITE,
            ink_color: Color::BLACK,
            muted_color: Color::rgb(100, 116, 139),
            grid_color: Color::rgb(226, 232, 240),
        };
        let bytes = build_chart_xlsx(&chart);
        assert!(bytes.starts_with(b"PK\x03\x04"));
        let entries = read_zip_entries(&bytes).expect("valid xlsx zip");
        assert_eq!(entries.len(), 6);
        for e in &entries {
            let xml = std::str::from_utf8(&e.data).unwrap();
            validate_xml_well_formed(xml).unwrap_or_else(|err| panic!("{}: {err}", e.name));
        }
        let sheet = entries
            .iter()
            .find(|e| e.name == "xl/worksheets/sheet1.xml")
            .unwrap();
        let s = std::str::from_utf8(&sheet.data).unwrap();
        assert!(s.contains("<c r=\"B1\""));
        assert!(s.contains("<v>41</v>"));
    }
}
