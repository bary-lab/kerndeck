//! ECMA-376 / ISO 29500-1 DrawingML Chart (`<c:chartSpace>`) serializer for native
//! PowerPoint, Keynote, and WPS editable charts.

use crate::xlsx::excel_col_letter;
use kerndeck_core::xml::escape_xml;
use kerndeck_core::{Color, NativeChart, NativeChartKind, NativeChartSeries};
use std::fmt::Write as _;

const XML_DECL: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;

/// Build a schema-valid `ppt/charts/chartN.xml` part backed by embedded `Sheet1` Excel data
/// (`<c:externalData r:id="rId1"/>` + cached `<c:strRef>`/`<c:numRef>`).
pub fn build_chart_xml(chart: &NativeChart) -> String {
    let mut s = format!(
        r#"{XML_DECL}
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <c:roundedCorners val="0"/>
  <c:chart>
    <c:autoTitleDeleted val="1"/>
    <c:plotArea>
      <c:layout/>
"#
    );

    match chart.kind {
        NativeChartKind::Bar | NativeChartKind::HBar | NativeChartKind::StackedBar => {
            emit_bar_chart(&mut s, chart);
            emit_cartesian_axes(&mut s, chart, chart.kind == NativeChartKind::HBar);
        }
        NativeChartKind::Line => {
            emit_line_chart(&mut s, chart);
            emit_cartesian_axes(&mut s, chart, false);
        }
        NativeChartKind::Area => {
            emit_area_chart(&mut s, chart);
            emit_cartesian_axes(&mut s, chart, false);
        }
        NativeChartKind::Pie => {
            emit_pie_or_donut(&mut s, chart, false);
        }
        NativeChartKind::Donut => {
            emit_pie_or_donut(&mut s, chart, true);
        }
    }

    // Transparent plot area so KernDeck's styled card background shows seamlessly.
    s.push_str(
        r#"      <c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>
    </c:plotArea>
"#,
    );

    let is_pie = matches!(chart.kind, NativeChartKind::Pie | NativeChartKind::Donut);
    if chart.show_legend && (is_pie || chart.series.len() > 1) {
        let pos = if is_pie { "r" } else { "t" };
        let muted = chart.muted_color.to_hex_rgb();
        let _ = writeln!(
            s,
            r#"    <c:legend>
      <c:legendPos val="{pos}"/>
      <c:overlay val="0"/>
      <c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>
      <c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="900"><a:solidFill><a:srgbClr val="{muted}"/></a:solidFill><a:latin typeface="Helvetica Neue"/><a:ea typeface="PingFang SC"/></a:defRPr></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>
    </c:legend>"#
        );
    }

    s.push_str(
        r#"    <c:plotVisOnly val="1"/>
    <c:dispBlanksAs val="gap"/>
  </c:chart>
  <c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>
  <c:externalData r:id="rId1"><c:autoUpdate val="0"/></c:externalData>
</c:chartSpace>"#,
    );
    s
}

/// Build `ppt/charts/_rels/chartN.xml.rels` linking chart `N` to its embedded `.xlsx` workbook.
pub fn build_chart_rels_xml(xlsx_filename: &str) -> String {
    format!(
        r#"{XML_DECL}
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/package" Target="../embeddings/{xlsx_filename}"/>
</Relationships>"#
    )
}

fn emit_bar_chart(s: &mut String, chart: &NativeChart) {
    let dir = if chart.kind == NativeChartKind::HBar {
        "bar"
    } else {
        "col"
    };
    let grouping = if chart.kind == NativeChartKind::StackedBar {
        "stacked"
    } else {
        "clustered"
    };
    let _ = writeln!(
        s,
        r#"      <c:barChart>
        <c:barDir val="{dir}"/>
        <c:grouping val="{grouping}"/>
        <c:varyColors val="0"/>"#
    );
    for (idx, ser) in chart.series.iter().enumerate() {
        let hex = ser.color.to_hex_rgb();
        let col = excel_col_letter(idx + 1);
        let _ = writeln!(
            s,
            r#"        <c:ser>
          <c:idx val="{idx}"/>
          <c:order val="{idx}"/>
          <c:tx><c:strRef><c:f>Sheet1!${col}$1</c:f><c:strCache><c:ptCount val="1"/><c:pt idx="0"><c:v>{}</c:v></c:pt></c:strCache></c:strRef></c:tx>
          <c:spPr><a:solidFill><a:srgbClr val="{hex}"/></a:solidFill><a:ln><a:noFill/></a:ln></c:spPr>"#,
            escape_xml(&ser.name)
        );
        emit_cat_str_ref(s, &chart.labels);
        emit_val_num_ref(s, ser, &col, &chart.unit);
        s.push_str("        </c:ser>\n");
    }
    emit_dlbls(s, chart.show_values && chart.kind != NativeChartKind::StackedBar, false, chart.ink_color);
    s.push_str(r#"        <c:gapWidth val="85"/>"#);
    s.push('\n');
    if chart.kind == NativeChartKind::StackedBar {
        s.push_str(r#"        <c:overlap val="100"/>"#);
        s.push('\n');
    }
    s.push_str(
        r#"        <c:axId val="1001"/>
        <c:axId val="1002"/>
      </c:barChart>
"#,
    );
}

fn emit_line_chart(s: &mut String, chart: &NativeChart) {
    s.push_str(
        r#"      <c:lineChart>
        <c:grouping val="standard"/>
        <c:varyColors val="0"/>
"#,
    );
    for (idx, ser) in chart.series.iter().enumerate() {
        let hex = ser.color.to_hex_rgb();
        let col = excel_col_letter(idx + 1);
        let _ = writeln!(
            s,
            r#"        <c:ser>
          <c:idx val="{idx}"/>
          <c:order val="{idx}"/>
          <c:tx><c:strRef><c:f>Sheet1!${col}$1</c:f><c:strCache><c:ptCount val="1"/><c:pt idx="0"><c:v>{}</c:v></c:pt></c:strCache></c:strRef></c:tx>
          <c:spPr><a:ln w="28575" cap="rnd"><a:solidFill><a:srgbClr val="{hex}"/></a:solidFill></a:ln></c:spPr>
          <c:marker><c:symbol val="circle"/><c:size val="6"/><c:spPr><a:solidFill><a:srgbClr val="{hex}"/></a:solidFill><a:ln w="12700"><a:solidFill><a:srgbClr val="{}"/></a:solidFill></a:ln></c:spPr></c:marker>"#,
            escape_xml(&ser.name),
            chart.bg_color.to_hex_rgb()
        );
        emit_cat_str_ref(s, &chart.labels);
        emit_val_num_ref(s, ser, &col, &chart.unit);
        s.push_str(
            r#"          <c:smooth val="0"/>
        </c:ser>
"#,
        );
    }
    emit_dlbls(s, false, false, chart.ink_color);
    s.push_str(
        r#"        <c:marker val="1"/>
        <c:axId val="1001"/>
        <c:axId val="1002"/>
      </c:lineChart>
"#,
    );
}

fn emit_area_chart(s: &mut String, chart: &NativeChart) {
    s.push_str(
        r#"      <c:areaChart>
        <c:grouping val="standard"/>
        <c:varyColors val="0"/>
"#,
    );
    for (idx, ser) in chart.series.iter().enumerate() {
        let hex = ser.color.to_hex_rgb();
        let col = excel_col_letter(idx + 1);
        let _ = writeln!(
            s,
            r#"        <c:ser>
          <c:idx val="{idx}"/>
          <c:order val="{idx}"/>
          <c:tx><c:strRef><c:f>Sheet1!${col}$1</c:f><c:strCache><c:ptCount val="1"/><c:pt idx="0"><c:v>{}</c:v></c:pt></c:strCache></c:strRef></c:tx>
          <c:spPr><a:solidFill><a:srgbClr val="{hex}"><a:alpha val="45000"/></a:srgbClr></a:solidFill><a:ln w="25400"><a:solidFill><a:srgbClr val="{hex}"/></a:solidFill></a:ln></c:spPr>"#,
            escape_xml(&ser.name)
        );
        emit_cat_str_ref(s, &chart.labels);
        emit_val_num_ref(s, ser, &col, &chart.unit);
        s.push_str("        </c:ser>\n");
    }
    emit_dlbls(s, false, false, chart.ink_color);
    s.push_str(
        r#"        <c:axId val="1001"/>
        <c:axId val="1002"/>
      </c:areaChart>
"#,
    );
}

fn emit_pie_or_donut(s: &mut String, chart: &NativeChart, is_donut: bool) {
    let tag = if is_donut { "doughnutChart" } else { "pieChart" };
    let _ = writeln!(s, r#"      <c:{tag}>"#);
    s.push_str(r#"        <c:varyColors val="1"/>"#);
    s.push('\n');
    if let Some(ser) = chart.series.first() {
        let _ = writeln!(
            s,
            r#"        <c:ser>
          <c:idx val="0"/>
          <c:order val="0"/>
          <c:tx><c:strRef><c:f>Sheet1!$B$1</c:f><c:strCache><c:ptCount val="1"/><c:pt idx="0"><c:v>{}</c:v></c:pt></c:strCache></c:strRef></c:tx>"#,
            escape_xml(&ser.name)
        );
        let bg_hex = chart.bg_color.to_hex_rgb();
        for i in 0..ser.values.len() {
            let col = chart
                .palette
                .get(i % chart.palette.len().max(1))
                .copied()
                .unwrap_or(ser.color);
            let _ = writeln!(
                s,
                r#"          <c:dPt><c:idx val="{i}"/><c:spPr><a:solidFill><a:srgbClr val="{}"/></a:solidFill><a:ln w="19050"><a:solidFill><a:srgbClr val="{bg_hex}"/></a:solidFill></a:ln></c:spPr></c:dPt>"#,
                col.to_hex_rgb()
            );
        }
        emit_cat_str_ref(s, &chart.labels);
        emit_val_num_ref(s, ser, "B", &chart.unit);
        s.push_str("        </c:ser>\n");
    }
    emit_dlbls(s, false, true, chart.ink_color);
    s.push_str(r#"        <c:firstSliceAng val="0"/>"#);
    s.push('\n');
    if is_donut {
        s.push_str(r#"        <c:holeSize val="55"/>"#);
        s.push('\n');
    }
    let _ = writeln!(s, r#"      </c:{tag}>"#);
}

fn emit_cartesian_axes(s: &mut String, chart: &NativeChart, horizontal: bool) {
    let (cat_pos, val_pos) = if horizontal { ("l", "b") } else { ("b", "l") };
    let muted = chart.muted_color.to_hex_rgb();
    let grid = chart.grid_color.to_hex_rgb();
    let _ = write!(
        s,
        r#"      <c:catAx>
        <c:axId val="1001"/>
        <c:scaling><c:orientation val="minMax"/></c:scaling>
        <c:delete val="0"/>
        <c:axPos val="{cat_pos}"/>
        <c:majorTickMark val="none"/>
        <c:minorTickMark val="none"/>
        <c:tickLblPos val="nextTo"/>
        <c:spPr><a:ln w="9525"><a:solidFill><a:srgbClr val="{grid}"/></a:solidFill></a:ln></c:spPr>
        <c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="850"><a:solidFill><a:srgbClr val="{muted}"/></a:solidFill><a:latin typeface="Helvetica Neue"/><a:ea typeface="PingFang SC"/></a:defRPr></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>
        <c:crossAx val="1002"/>
        <c:crosses val="autoZero"/>
        <c:auto val="1"/>
        <c:lblAlgn val="ctr"/>
        <c:lblOffset val="100"/>
      </c:catAx>
      <c:valAx>
        <c:axId val="1002"/>
        <c:scaling><c:orientation val="minMax"/></c:scaling>
        <c:delete val="0"/>
        <c:axPos val="{val_pos}"/>
        <c:majorGridlines><c:spPr><a:ln w="6350"><a:solidFill><a:srgbClr val="{grid}"/></a:solidFill><a:prstDash val="dash"/></a:ln></c:spPr></c:majorGridlines>
        <c:majorTickMark val="none"/>
        <c:minorTickMark val="none"/>
        <c:tickLblPos val="nextTo"/>
        <c:spPr><a:ln><a:noFill/></a:ln></c:spPr>
        <c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="850"><a:solidFill><a:srgbClr val="{muted}"/></a:solidFill><a:latin typeface="Helvetica Neue"/><a:ea typeface="PingFang SC"/></a:defRPr></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>
        <c:crossAx val="1001"/>
        <c:crosses val="autoZero"/>
        <c:crossBetween val="between"/>
      </c:valAx>
"#
    );
}

fn emit_cat_str_ref(s: &mut String, labels: &[String]) {
    let last_row = labels.len() + 1;
    let _ = writeln!(
        s,
        r#"          <c:cat><c:strRef><c:f>Sheet1!$A$2:$A${last_row}</c:f><c:strCache><c:ptCount val="{}"/>"#,
        labels.len()
    );
    for (i, lbl) in labels.iter().enumerate() {
        let _ = writeln!(
            s,
            r#"            <c:pt idx="{i}"><c:v>{}</c:v></c:pt>"#,
            escape_xml(lbl)
        );
    }
    s.push_str("          </c:strCache></c:strRef></c:cat>\n");
}

fn emit_val_num_ref(s: &mut String, ser: &NativeChartSeries, col: &str, unit: &str) {
    let trimmed = unit.trim();
    let fmt_code: String = if trimmed == "%" {
        "0\"%\"".to_string()
    } else if trimmed == "$" {
        "\"$\"#,##0.00".to_string()
    } else if !trimmed.is_empty() && !trimmed.contains('"') {
        format!("#,##0.#\"{trimmed}\"")
    } else {
        "General".to_string()
    };
    let last_row = ser.values.len() + 1;
    let _ = writeln!(
        s,
        r#"          <c:val><c:numRef><c:f>Sheet1!${col}$2:${col}${last_row}</c:f><c:numCache><c:formatCode>{}</c:formatCode><c:ptCount val="{}"/>"#,
        escape_xml(&fmt_code),
        ser.values.len()
    );
    for (i, v) in ser.values.iter().enumerate() {
        let _ = writeln!(s, r#"            <c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#);
    }
    s.push_str("          </c:numCache></c:numRef></c:val>\n");
}

fn emit_dlbls(s: &mut String, show_val: bool, show_percent: bool, color: Color) {
    let sv = i32::from(show_val);
    let sp = i32::from(show_percent);
    let hex = color.to_hex_rgb();
    let _ = writeln!(
        s,
        r#"        <c:dLbls>
          <c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="800" b="1"><a:solidFill><a:srgbClr val="{hex}"/></a:solidFill><a:latin typeface="Helvetica Neue"/><a:ea typeface="PingFang SC"/></a:defRPr></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>
          <c:showLegendKey val="0"/>
          <c:showVal val="{sv}"/>
          <c:showCatName val="0"/>
          <c:showSerName val="0"/>
          <c:showPercent val="{sp}"/>
          <c:showBubbleSize val="0"/>
        </c:dLbls>"#
    );
}
