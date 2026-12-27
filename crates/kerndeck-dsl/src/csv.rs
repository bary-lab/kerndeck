//! Pure-Rust RFC 4180 CSV parser for live `data="file.csv"` table/chart binding and Markdown chart fences.

use crate::ast::{ChartNode, ChartSeries, TableNode};

/// Parse CSV text into rows of unescaped cell strings (skips blank lines).
pub fn parse_csv_rows(input: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut cur_row: Vec<String> = Vec::new();
    let mut cur_cell = String::new();
    let mut in_quotes = false;
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    cur_cell.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                cur_cell.push(ch);
            }
        } else {
            match ch {
                '"' if cur_cell.is_empty() => in_quotes = true,
                ',' => {
                    cur_row.push(cur_cell.trim().to_string());
                    cur_cell.clear();
                }
                '\n' => {
                    cur_row.push(cur_cell.trim().to_string());
                    cur_cell.clear();
                    if cur_row.iter().any(|c| !c.is_empty()) {
                        rows.push(std::mem::take(&mut cur_row));
                    } else {
                        cur_row.clear();
                    }
                }
                '\r' => {}
                other => cur_cell.push(other),
            }
        }
    }
    if !cur_cell.is_empty() || !cur_row.is_empty() {
        cur_row.push(cur_cell.trim().to_string());
        if cur_row.iter().any(|c| !c.is_empty()) {
            rows.push(cur_row);
        }
    }
    rows
}

/// Populate a `TableNode` from CSV text (row 0 = headers, subsequent rows = body rows).
pub fn populate_table_from_csv(table: &mut TableNode, csv_text: &str) {
    let rows = parse_csv_rows(csv_text);
    if let Some((first, rest)) = rows.split_first() {
        table.headers = first.clone();
        table.rows = rest.to_vec();
    }
}

/// Populate a `ChartNode` from CSV text:
/// - Column 0 = category labels (e.g. `Quarter,ARR,Gross Profit`)
/// - Columns 1..N = numeric series (non-numeric values default to `0.0`).
pub fn populate_chart_from_csv(chart: &mut ChartNode, csv_text: &str) {
    let rows = parse_csv_rows(csv_text);
    if rows.len() < 2 {
        return;
    }
    let headers = &rows[0];
    let num_series = headers.len().saturating_sub(1);
    if num_series == 0 {
        return;
    }

    let mut labels = Vec::with_capacity(rows.len() - 1);
    let mut series: Vec<ChartSeries> = headers[1..]
        .iter()
        .map(|h| ChartSeries {
            name: h.clone(),
            color: None,
            values: Vec::with_capacity(rows.len() - 1),
        })
        .collect();

    for row in &rows[1..] {
        labels.push(row.first().cloned().unwrap_or_default());
        for (si, ser) in series.iter_mut().enumerate() {
            let raw = row.get(si + 1).map(|s| s.as_str()).unwrap_or("0");
            let cleaned: String = raw
                .chars()
                .filter(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+'))
                .collect();
            let v = cleaned.parse::<f64>().unwrap_or(0.0);
            ser.values.push(v);
        }
    }

    chart.labels = labels;
    chart.series = series;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quoted_csv_into_table_and_chart() {
        let csv = "Quarter,\"Total ARR\",Margin\nQ1,$15.4M,72.1%\nQ2,$24.8M,75.4%\nQ3,$35.6M,78.4%\n";
        let mut tbl = TableNode::default();
        populate_table_from_csv(&mut tbl, csv);
        assert_eq!(tbl.headers, vec!["Quarter", "Total ARR", "Margin"]);
        assert_eq!(tbl.rows.len(), 3);

        let mut ch = ChartNode::default();
        populate_chart_from_csv(&mut ch, csv);
        assert_eq!(ch.labels, vec!["Q1", "Q2", "Q3"]);
        assert_eq!(ch.series.len(), 2);
        assert_eq!(ch.series[0].name, "Total ARR");
        assert!((ch.series[0].values[2] - 35.6).abs() < 1e-6);
    }
}
