//! Parallel data-driven Mail-Merge deck automation (`kerndeck mailmerge`).
//!
//! Substitutes `{{column_name}}` (and optional `{{column_name|Fallback}}`) placeholders across
//! every row of a CSV or JSON data file, compiling N personalized decks in parallel via
//! `std::thread::scope` with automatic `--autofix` zero-overflow convergence.

use kerndeck_core::json::Json;
use kerndeck_core::{BrandTheme, render_scene_html, render_scene_svgs};
use kerndeck_dsl::{parse_auto, parse_csv_rows, resolve_document_assets};
use kerndeck_eval::{autofix_document, evaluate_scene};
use kerndeck_font::FontRegistry;
use kerndeck_layout::layout_document;
use kerndeck_pdf::{compile_handout_pdf, compile_pdf};
use kerndeck_pptx::{PptxOptions, compile_pptx_with_options};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

/// Single parsed mail-merge data record (ordered column -> value pairs).
pub type MergeRow = Vec<(String, String)>;

/// Load merge rows from RFC 4180 CSV or JSON (`[{...}, ...]` or `{"rows": [...]}`).
pub fn load_merge_rows(data_path: &Path) -> Result<Vec<MergeRow>, String> {
    let raw = std::fs::read_to_string(data_path)
        .map_err(|e| format!("failed to read {}: {e}", data_path.display()))?;
    let trimmed = raw.trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        return Err("mail-merge data file is empty".to_string());
    }
    let is_json = data_path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("json"))
        || trimmed.starts_with('[')
        || trimmed.starts_with('{');

    if is_json {
        parse_json_rows(trimmed)
    } else {
        parse_csv_merge_rows(trimmed)
    }
}

pub fn parse_csv_merge_rows(raw: &str) -> Result<Vec<MergeRow>, String> {
    let rows = parse_csv_rows(raw);
    if rows.len() < 2 {
        return Err("CSV data must include a header row and at least 1 data row".to_string());
    }
    let headers: Vec<String> = rows[0]
        .iter()
        .map(|h| h.trim_start_matches('\u{feff}').trim().to_string())
        .collect();
    if headers.is_empty() || headers.iter().all(|h| h.is_empty()) {
        return Err("CSV header row contains no column names".to_string());
    }

    let mut out = Vec::with_capacity(rows.len() - 1);
    for data_row in &rows[1..] {
        let mut record = Vec::with_capacity(headers.len());
        for (i, col) in headers.iter().enumerate() {
            if col.is_empty() {
                continue;
            }
            let val = data_row.get(i).cloned().unwrap_or_default();
            record.push((col.clone(), val));
        }
        out.push(record);
    }
    Ok(out)
}

pub fn parse_json_rows(raw: &str) -> Result<Vec<MergeRow>, String> {
    let parsed = Json::parse(raw).map_err(|e| e.to_string())?;
    let arr = match &parsed {
        Json::Array(items) => items.as_slice(),
        Json::Object(_) => parsed
            .get("rows")
            .or_else(|| parsed.get("data"))
            .and_then(Json::as_array)
            .ok_or_else(|| "JSON object must contain a 'rows' or 'data' array".to_string())?,
        _ => return Err("JSON data must be an array of row objects".to_string()),
    };
    if arr.is_empty() {
        return Err("JSON data array contains 0 rows".to_string());
    }

    let mut out = Vec::with_capacity(arr.len());
    for (idx, item) in arr.iter().enumerate() {
        let Json::Object(pairs) = item else {
            return Err(format!("JSON row {} is not an object", idx + 1));
        };
        let mut record = Vec::with_capacity(pairs.len());
        for (k, v) in pairs {
            record.push((k.clone(), json_val_to_string(v)));
        }
        out.push(record);
    }
    Ok(out)
}

fn json_val_to_string(v: &Json) -> String {
    match v {
        Json::Null => String::new(),
        Json::Bool(b) => if *b { "true" } else { "false" }.to_string(),
        Json::Number(n) => {
            if n.fract() == 0.0 && n.abs() < 9_007_199_254_740_992.0 {
                format!("{}", *n as i64)
            } else {
                format!("{n}")
            }
        }
        Json::String(s) => s.clone(),
        other => other.to_compact_string(),
    }
}

/// Substitute `{{column}}` and `{{column|Fallback}}` placeholders safely for `.kd` or `.md`.
pub fn substitute_template(template: &str, row: &MergeRow, is_markdown: bool) -> String {
    let mut out = String::with_capacity(template.len() + 256);
    let mut in_triple_quotes = false;

    for line in template.split_inclusive('\n') {
        let trimmed = line.trim_start();
        let is_md_table_row = is_markdown && trimmed.starts_with('|');
        let mut in_double_quotes = false;
        let mut escaped = false;
        let mut cursor = 0;

        while cursor < line.len() {
            let rest = &line[cursor..];
            if !is_markdown && rest.starts_with("\"\"\"") && !escaped {
                in_triple_quotes = !in_triple_quotes;
                out.push_str("\"\"\"");
                cursor += 3;
                escaped = false;
                continue;
            }
            if rest.starts_with("{{")
                && let Some(end_rel) = rest[2..].find("}}")
            {
                let inner = rest[2..2 + end_rel].trim();
                let (key, fallback) = match inner.split_once('|') {
                    Some((k, fb)) => (k.trim(), Some(fb.trim())),
                    None => (inner, None),
                };
                let raw_val = lookup_row(row, key)
                    .filter(|v| !v.is_empty())
                    .or(fallback)
                    .unwrap_or("");
                if !is_markdown && in_double_quotes && !in_triple_quotes {
                    push_kd_escaped(&mut out, raw_val);
                } else if is_md_table_row {
                    out.push_str(&raw_val.replace('|', "\\|").replace(['\r', '\n'], " "));
                } else {
                    out.push_str(raw_val);
                }
                cursor += 2 + end_rel + 2;
                escaped = false;
                continue;
            }

            let ch = rest.chars().next().unwrap();
            if !is_markdown && !in_triple_quotes {
                if ch == '"' && !escaped {
                    in_double_quotes = !in_double_quotes;
                }
                escaped = ch == '\\' && !escaped;
            }
            out.push(ch);
            cursor += ch.len_utf8();
        }
    }
    out
}

fn lookup_row<'a>(row: &'a MergeRow, key: &str) -> Option<&'a str> {
    row.iter()
        .find(|(k, _)| k == key || k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v.as_str())
}

fn push_kd_escaped(out: &mut String, s: &str) {
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            c => out.push(c),
        }
    }
}

/// Build deterministic, cross-platform safe, collision-free output stems for all rows.
pub fn assign_row_slugs(rows: &[MergeRow], name_col: Option<&str>) -> Vec<String> {
    let mut used: Vec<String> = Vec::with_capacity(rows.len());
    let mut slugs = Vec::with_capacity(rows.len());

    for (idx, row) in rows.iter().enumerate() {
        let raw_name = name_col
            .and_then(|c| lookup_row(row, c))
            .or_else(|| row.first().map(|(_, v)| v.as_str()))
            .unwrap_or("");
        let base = sanitize_slug(raw_name, idx + 1);
        let mut cand = base.clone();
        let mut suffix = 2usize;
        while used.iter().any(|u| u == &cand) {
            cand = format!("{base}_{suffix}");
            suffix += 1;
        }
        used.push(cand.clone());
        slugs.push(cand);
    }
    slugs
}

fn sanitize_slug(raw: &str, row_num: usize) -> String {
    let mut out = String::new();
    let mut prev_us = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_us = false;
        } else if (ch == '-' || ch == '_' || ch.is_whitespace() || ch == '.') && !prev_us && !out.is_empty() {
            out.push('_');
            prev_us = true;
        }
    }
    let trimmed = out.trim_matches('_').to_string();
    if trimmed.is_empty() {
        format!("row_{row_num:03}")
    } else {
        trimmed
    }
}

struct RowOutcome {
    index: usize,
    name: String,
    pages: usize,
    initial_defects: usize,
    final_defects: usize,
    score: u8,
    elapsed_ms: f64,
    outputs: Vec<(String, String, usize)>, // (fmt, path, bytes)
    error: Option<String>,
}

pub fn cmd_mailmerge(
    args: &[String],
    load_brand: fn(&Path) -> Result<BrandTheme, String>,
) -> ExitCode {
    let mut template_path: Option<PathBuf> = None;
    let mut data_path: Option<PathBuf> = None;
    let mut out_dir = PathBuf::from("out_mailmerge");
    let mut formats_arg: Option<String> = None;
    let mut name_col: Option<String> = None;
    let mut brand_path: Option<PathBuf> = None;
    let mut scale = 2.0_f32;
    let mut autofix = true;
    let mut native_charts = false;
    let mut handout = false;
    let mut as_json = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--data" | "-d" => {
                i += 1;
                if let Some(p) = args.get(i) {
                    data_path = Some(PathBuf::from(p));
                }
            }
            "-o" | "--out-dir" => {
                i += 1;
                if let Some(p) = args.get(i) {
                    out_dir = PathBuf::from(p);
                }
            }
            "-f" | "--formats" => {
                i += 1;
                if let Some(f) = args.get(i) {
                    formats_arg = Some(f.clone());
                }
            }
            "--name-col" => {
                i += 1;
                if let Some(c) = args.get(i) {
                    name_col = Some(c.clone());
                }
            }
            "--brand" => {
                i += 1;
                if let Some(p) = args.get(i) {
                    brand_path = Some(PathBuf::from(p));
                }
            }
            "-s" | "--scale" => {
                i += 1;
                if let Some(s) = args.get(i)
                    && let Ok(v) = s.parse::<f32>()
                {
                    scale = v.clamp(0.5, 4.0);
                }
            }
            "--autofix" => autofix = true,
            "--no-autofix" => autofix = false,
            "--native-charts" => native_charts = true,
            "--handout" => handout = true,
            "--json" => as_json = true,
            a if !a.starts_with('-') && template_path.is_none() => {
                template_path = Some(PathBuf::from(a));
            }
            other => {
                eprintln!("Unknown mailmerge option: {other}");
                return ExitCode::FAILURE;
            }
        }
        i += 1;
    }

    let (Some(tpl_path), Some(rows_path)) = (template_path, data_path) else {
        eprintln!(
            "Usage: kerndeck mailmerge <template.kd|md> --data <rows.csv|rows.json> -o <out_dir> [-f pptx,pdf,html] [--name-col <col>] [--json]"
        );
        return ExitCode::FAILURE;
    };

    let template = match std::fs::read_to_string(&tpl_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Failed to read template {}: {e}", tpl_path.display());
            return ExitCode::FAILURE;
        }
    };
    let rows = match load_merge_rows(&rows_path) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("Failed to load merge data {}: {e}", rows_path.display());
            return ExitCode::FAILURE;
        }
    };
    let brand_override = if let Some(bp) = &brand_path {
        match load_brand(bp) {
            Ok(bt) => Some(bt),
            Err(e) => {
                eprintln!("Failed to load brand {}: {e}", bp.display());
                return ExitCode::FAILURE;
            }
        }
    } else {
        None
    };

    let fmts: Vec<String> = formats_arg
        .as_deref()
        .unwrap_or("pptx,pdf,html")
        .split(',')
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    if fmts.is_empty() {
        eprintln!("No output formats specified for mailmerge");
        return ExitCode::FAILURE;
    }
    for f in &fmts {
        if !matches!(f.as_str(), "pptx" | "pdf" | "html" | "svg" | "png") {
            eprintln!("Unknown format '{f}' (expected pptx, pdf, html, png, or svg)");
            return ExitCode::FAILURE;
        }
        #[cfg(not(feature = "png"))]
        if f == "png" {
            let _ = scale;
            eprintln!("PNG output disabled in lite build.");
            return ExitCode::FAILURE;
        }
    }

    if let Err(e) = std::fs::create_dir_all(&out_dir) {
        eprintln!("Failed to create {}: {e}", out_dir.display());
        return ExitCode::FAILURE;
    }

    let is_markdown = tpl_path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"));
    let base_dir = tpl_path.parent().map(|p| p.display().to_string());
    let path_hint = tpl_path.to_str().map(str::to_string);
    let slugs = assign_row_slugs(&rows, name_col.as_deref());

    let t_start = Instant::now();
    let fonts = FontRegistry::load_system();
    let workers = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(rows.len())
        .max(1);
    let next_idx = AtomicUsize::new(0);
    let results: Mutex<Vec<RowOutcome>> = Mutex::new(Vec::with_capacity(rows.len()));

    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| loop {
                let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                if idx >= rows.len() {
                    break;
                }
                let row = &rows[idx];
                let slug = &slugs[idx];
                let r0 = Instant::now();
                let outcome = compile_single_row(
                    idx,
                    slug,
                    &template,
                    row,
                    is_markdown,
                    path_hint.as_deref(),
                    base_dir.as_deref(),
                    brand_override.as_ref(),
                    &fonts,
                    &out_dir,
                    &fmts,
                    scale,
                    autofix,
                    native_charts,
                    handout,
                    r0,
                );
                results.lock().unwrap().push(outcome);
            });
        }
    });

    let mut outcomes = results.into_inner().unwrap();
    outcomes.sort_by_key(|o| o.index);

    let total_ms = t_start.elapsed().as_secs_f64() * 1000.0;
    let total_rows = outcomes.len();
    let succeeded = outcomes.iter().filter(|o| o.error.is_none()).count();
    let failed = total_rows - succeeded;
    let zero_defect_rows = outcomes
        .iter()
        .filter(|o| o.error.is_none() && o.final_defects == 0)
        .count();
    let avg_ms = if total_rows > 0 {
        total_ms / total_rows as f64
    } else {
        0.0
    };
    let pass_pct = if total_rows > 0 {
        (zero_defect_rows as f64 / total_rows as f64) * 100.0
    } else {
        0.0
    };

    if as_json {
        let row_json: Vec<Json> = outcomes
            .iter()
            .map(|o| {
                let outs = o
                    .outputs
                    .iter()
                    .map(|(fmt, p, b)| {
                        Json::obj(vec![
                            ("format", Json::str(fmt)),
                            ("path", Json::str(p)),
                            ("bytes", Json::Number(*b as f64)),
                        ])
                    })
                    .collect();
                Json::obj(vec![
                    ("row", Json::Number((o.index + 1) as f64)),
                    ("name", Json::str(&o.name)),
                    ("pages", Json::Number(o.pages as f64)),
                    ("initial_defects", Json::Number(o.initial_defects as f64)),
                    ("final_defects", Json::Number(o.final_defects as f64)),
                    ("score", Json::Number(o.score as f64)),
                    ("elapsed_ms", Json::Number((o.elapsed_ms * 10.0).round() / 10.0)),
                    ("outputs", Json::Array(outs)),
                    (
                        "error",
                        o.error.as_deref().map_or(Json::Null, Json::str),
                    ),
                ])
            })
            .collect();
        let payload = Json::obj(vec![
            ("template", Json::str(tpl_path.display().to_string())),
            ("data", Json::str(rows_path.display().to_string())),
            ("out_dir", Json::str(out_dir.display().to_string())),
            ("total_rows", Json::Number(total_rows as f64)),
            ("succeeded", Json::Number(succeeded as f64)),
            ("failed", Json::Number(failed as f64)),
            ("zero_defect_rows", Json::Number(zero_defect_rows as f64)),
            ("pass_rate_pct", Json::Number((pass_pct * 10.0).round() / 10.0)),
            ("workers", Json::Number(workers as f64)),
            ("total_ms", Json::Number((total_ms * 10.0).round() / 10.0)),
            ("avg_ms_per_deck", Json::Number((avg_ms * 10.0).round() / 10.0)),
            ("rows", Json::Array(row_json)),
        ]);
        println!("{}", payload.to_pretty_string());
    } else {
        println!(
            "KernDeck Mail-Merge: {succeeded}/{total_rows} deck(s) compiled across {workers} thread(s) in {total_ms:.1} ms (avg {avg_ms:.1} ms/deck, {zero_defect_rows}/{total_rows} zero-defect = {pass_pct:.1}%)"
        );
        for o in &outcomes {
            if let Some(err) = &o.error {
                println!("  [row {:02} FAIL] {}: {err}", o.index + 1, o.name);
            } else {
                let total_kb: f64 = o.outputs.iter().map(|(_, _, b)| *b as f64).sum::<f64>() / 1024.0;
                println!(
                    "  [row {:02} OK  ] {:<24} | {} pg | QA {}->{} ({}/100) | {} file(s) ({:.1} KB) | {:.1} ms",
                    o.index + 1,
                    o.name,
                    o.pages,
                    o.initial_defects,
                    o.final_defects,
                    o.score,
                    o.outputs.len(),
                    total_kb,
                    o.elapsed_ms
                );
            }
        }
    }

    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[allow(clippy::too_many_arguments)]
fn compile_single_row(
    index: usize,
    slug: &str,
    template: &str,
    row: &MergeRow,
    is_markdown: bool,
    path_hint: Option<&str>,
    base_dir: Option<&str>,
    brand_override: Option<&BrandTheme>,
    fonts: &FontRegistry,
    out_dir: &Path,
    fmts: &[String],
    scale: f32,
    autofix: bool,
    native_charts: bool,
    handout: bool,
    t0: Instant,
) -> RowOutcome {
    let fail = |msg: String| RowOutcome {
        index,
        name: slug.to_string(),
        pages: 0,
        initial_defects: 0,
        final_defects: 0,
        score: 0,
        elapsed_ms: t0.elapsed().as_secs_f64() * 1000.0,
        outputs: Vec::new(),
        error: Some(msg),
    };

    let filled = substitute_template(template, row, is_markdown);
    let mut parsed = match parse_auto(&filled, path_hint) {
        Ok(d) => d,
        Err(e) => return fail(e.to_string()),
    };
    parsed.base_dir = base_dir.map(str::to_string);
    resolve_document_assets(&mut parsed);
    if let Some(bt) = brand_override {
        parsed.brand_override = Some(bt.clone());
    }

    let (doc, initial_defects) = if autofix {
        let out = autofix_document(&parsed, fonts);
        (out.document, out.initial_report.total_defects())
    } else {
        let sc = layout_document(&parsed, fonts);
        let init = evaluate_scene(&sc).total_defects();
        (parsed, init)
    };

    let scene = layout_document(&doc, fonts);
    let report = evaluate_scene(&scene);
    let mut outputs = Vec::new();

    for fmt in fmts {
        match fmt.as_str() {
            "pptx" => match compile_pptx_with_options(&scene, &PptxOptions { native_charts }) {
                Ok(bytes) => {
                    let p = out_dir.join(format!("{slug}.pptx"));
                    if let Err(e) = std::fs::write(&p, &bytes) {
                        return fail(format!("write pptx failed: {e}"));
                    }
                    outputs.push(("pptx".to_string(), p.display().to_string(), bytes.len()));
                }
                Err(e) => return fail(format!("pptx error: {e}")),
            },
            "pdf" => {
                let res = if handout {
                    compile_handout_pdf(&scene, fonts)
                } else {
                    compile_pdf(&scene, fonts)
                };
                match res {
                    Ok(bytes) => {
                        let fname = if handout {
                            format!("{slug}_handout.pdf")
                        } else {
                            format!("{slug}.pdf")
                        };
                        let p = out_dir.join(fname);
                        if let Err(e) = std::fs::write(&p, &bytes) {
                            return fail(format!("write pdf failed: {e}"));
                        }
                        outputs.push(("pdf".to_string(), p.display().to_string(), bytes.len()));
                    }
                    Err(e) => return fail(format!("pdf error: {e}")),
                }
            }
            "html" => {
                let html = render_scene_html(&scene);
                let p = out_dir.join(format!("{slug}.html"));
                if let Err(e) = std::fs::write(&p, html.as_bytes()) {
                    return fail(format!("write html failed: {e}"));
                }
                outputs.push(("html".to_string(), p.display().to_string(), html.len()));
            }
            "svg" => {
                for (pi, svg) in render_scene_svgs(&scene).into_iter().enumerate() {
                    let p = out_dir.join(format!("{slug}_p{:02}.svg", pi + 1));
                    if let Err(e) = std::fs::write(&p, svg.as_bytes()) {
                        return fail(format!("write svg failed: {e}"));
                    }
                    outputs.push(("svg".to_string(), p.display().to_string(), svg.len()));
                }
            }
            "png" => {
                #[cfg(feature = "png")]
                {
                    for (pi, bytes) in kerndeck_png::render_scene_pngs(&scene, fonts, scale)
                        .into_iter()
                        .enumerate()
                    {
                        let p = out_dir.join(format!("{slug}_p{:02}.png", pi + 1));
                        if let Err(e) = std::fs::write(&p, &bytes) {
                            return fail(format!("write png failed: {e}"));
                        }
                        outputs.push(("png".to_string(), p.display().to_string(), bytes.len()));
                    }
                }
                #[cfg(not(feature = "png"))]
                {
                    let _ = scale;
                    return fail("PNG output disabled in lite build.".to_string());
                }
            }
            other => return fail(format!("unknown format '{other}'")),
        }
    }

    RowOutcome {
        index,
        name: slug.to_string(),
        pages: scene.pages.len(),
        initial_defects,
        final_defects: report.total_defects(),
        score: report.score,
        elapsed_ms: t0.elapsed().as_secs_f64() * 1000.0,
        outputs,
        error: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn substitutes_placeholders_with_safe_kd_quoting_and_fallbacks() {
        let row: MergeRow = vec![
            ("account".to_string(), "Acme \"Global\" Corp".to_string()),
            ("q1".to_string(), "14.5".to_string()),
            ("empty_col".to_string(), String::new()),
        ];
        let tpl = "doc { title: \"{{account}} QBR\" }\n// fallback: \"{{missing|Default Org}}\" \"{{empty_col|N/A}}\"\nseries \"ARR\": [{{q1}}, 20]\n";
        let out = substitute_template(tpl, &row, false);
        assert!(out.contains(r#"title: "Acme \"Global\" Corp QBR""#));
        assert!(out.contains(r#""Default Org" "N/A""#));
        assert!(out.contains("series \"ARR\": [14.5, 20]"));
    }

    #[test]
    fn loads_csv_and_json_rows_and_assigns_unique_slugs() {
        let csv_rows = parse_csv_merge_rows("account,arr\nApex Cloud,$14.8M\nApex Cloud,$15.2M\n\"\",$9.0M\n")
            .expect("parse csv");
        assert_eq!(csv_rows.len(), 3);
        let slugs = assign_row_slugs(&csv_rows, Some("account"));
        assert_eq!(slugs, vec!["apex_cloud", "apex_cloud_2", "row_003"]);

        let json_rows = parse_json_rows(
            r#"{"rows":[{"account":"Nova Semi","arr":22.6,"active":true},{"account":"Helios","arr":9.2,"active":false}]}"#,
        )
        .expect("parse json");
        assert_eq!(json_rows.len(), 2);
        assert_eq!(lookup_row(&json_rows[0], "arr"), Some("22.6"));
        assert_eq!(lookup_row(&json_rows[0], "active"), Some("true"));
    }
}
