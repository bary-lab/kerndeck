//! `kerndeck` CLI — Ultra-lightweight pure-Rust commercial PPTX, vector PDF, PNG & SVG engine.

mod mailmerge;
#[cfg(feature = "png")]
mod studio;

use kerndeck_core::json::Json;
use kerndeck_core::{BrandTheme, render_scene_html, render_scene_svgs};
use kerndeck_dsl::{
    DSL_SPEC, parse_auto, parse_document, resolve_document_assets, serialize_document,
};
use kerndeck_eval::{autofix_document, evaluate_scene};
use kerndeck_font::FontRegistry;
use kerndeck_layout::{ThemeCatalog, layout_document};
use kerndeck_pdf::{compile_handout_pdf, compile_pdf, verify_pdf_structure};
use kerndeck_pptx::{
    ImportFormat, ImportedBlock, PptxOptions, compile_pptx_with_options, extract_brand_from_pptx,
    import_pptx_to_source, inspect_pptx_archive, verify_pptx_package,
};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || matches!(args[0].as_str(), "-h" | "--help" | "help") {
        print_help();
        return ExitCode::SUCCESS;
    }
    if matches!(args[0].as_str(), "-V" | "--version" | "version") {
        let tier = if cfg!(feature = "png") { "full" } else { "lite" };
        println!("kerndeck {VERSION} ({tier})");
        return ExitCode::SUCCESS;
    }

    match args[0].as_str() {
        "spec" => {
            println!("{DSL_SPEC}");
            ExitCode::SUCCESS
        }
        "themes" => {
            cmd_themes(&args[1..]);
            ExitCode::SUCCESS
        }
        "theme" => cmd_theme(&args[1..]),
        "eval" => cmd_eval(&args[1..]),
        "build" => cmd_build(&args[1..]),
        "inspect" => cmd_inspect(&args[1..]),
        "inspect-pptx" => cmd_inspect_pptx(&args[1..]),
        "import-pptx" => cmd_import_pptx(&args[1..]),
        "mailmerge" => mailmerge::cmd_mailmerge(&args[1..], load_brand_file),
        "init" => cmd_init(&args[1..]),
        "fmt" => cmd_fmt(&args[1..]),
        "convert" => cmd_convert(&args[1..]),
        "diff" => cmd_diff(&args[1..]),
        "watch" => cmd_watch(&args[1..]),
        "serve" => cmd_serve(&args[1..]),
        "mcp" => {
            if let Err(e) = kerndeck_mcp::run_stdio_server() {
                eprintln!("kerndeck mcp error: {e}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        other => {
            eprintln!("Unknown subcommand '{other}'. Run `kerndeck --help` for usage.");
            ExitCode::FAILURE
        }
    }
}

fn print_help() {
    let tier = if cfg!(feature = "png") {
        "full (pptx+pdf+png+eval+mcp)"
    } else {
        "lite (pptx+pdf+eval+mcp)"
    };
    println!(
        "KernDeck v{VERSION} [{tier}] — Zero-Overflow Pure-Rust PPTX & PDF Typesetting Engine\n\n\
USAGE:\n\
  kerndeck build   <in.kd|md> [OPTIONS] Compile .kd or Markdown to .pptx, .pdf, .html, .svg, .png\n\
  kerndeck mailmerge <tpl> --data <csv|json> Batch-compile personalized decks in parallel\n\
  kerndeck eval    <in.kd|md> [OPTIONS] Audit layout (overflow/overlap/margin/font/WCAG)\n\
  kerndeck convert <in.md> [-o out.kd]  Convert Markdown deck/report into editable .kd source\n\
  kerndeck inspect <file.pptx|pdf>      Validate OOXML/PDF compliance and print stats\n\
  kerndeck inspect-pptx <file.pptx>     Deep audit any .pptx (theme, fonts, shapes, transitions)\n\
  kerndeck import-pptx <deck.pptx>      Reverse-import any .pptx into editable .kd or .md\n\
  kerndeck init    <template> [out.kd]  Scaffold starter deck/report/keynote/strategy\n\
  kerndeck fmt     <input.kd> [OPTIONS] Deterministically format .kd source (--write|--check)\n\
  kerndeck diff    <old.kd> <new.kd>    Compare QA defects, whitespace & layout shifts (--json)\n\
  kerndeck watch   <input.kd> [OPTIONS] Sub-40ms live-reload authoring watcher\n\
  kerndeck serve   [file.kd|md] [--port 4173] Launch local Browser Live Studio (SVG preview)\n\
  kerndeck spec                         Print compact (<1,000-token) AI DSL specification\n\
  kerndeck themes [--json]              List all 7 built-in consulting & keynote themes\n\
  kerndeck theme import <corp.pptx>     Extract corporate brand palette/fonts/logo into .kdtheme\n\
  kerndeck mcp                          Start slim 5-tool MCP stdio JSON-RPC 2.0 server\n\n\
BUILD OPTIONS:\n\
  -o, --out-dir <DIR>       Output directory (default: current directory)\n\
  -f, --formats <LIST>      Comma-separated formats: pptx,pdf,html,png,svg (default: pptx,pdf,png)\n\
  -s, --scale <FLOAT>       PNG raster scale (default: 2.0 -> 1920x1080 for 16:9)\n\
      --brand <FILE>        Apply corporate brand from any .pptx template or .kdtheme file\n\
      --autofix             Run zero-defect --autofix before compiling\n\
      --native-charts       Emit native editable DrawingML <c:chartSpace> charts in .pptx\n\
      --handout             Export portrait A4 Speaker-Notes Handout PDF (<stem>_handout.pdf)\n\
      --json                Output machine-readable JSON build report\n\n\
EVAL OPTIONS:\n\
      --autofix             Iteratively repair defects until 0 defects remain\n\
      --write <FILE.kd>     Write repaired DSL back to file\n\
      --json                Output machine-readable JSON QA report"
    );
}

fn cmd_themes(args: &[String]) {
    let as_json = args.iter().any(|a| a == "--json");
    if as_json {
        let arr: Vec<Json> = ThemeCatalog::all()
            .iter()
            .map(|t| {
                Json::obj(vec![
                    ("name", Json::str(t.name)),
                    ("display_name", Json::str(t.display_name)),
                    ("description", Json::str(t.description)),
                    ("is_dark", Json::Bool(t.is_dark)),
                    ("bg", Json::str(t.bg.to_hex_string())),
                    ("accent", Json::str(t.accent.to_hex_string())),
                ])
            })
            .collect();
        println!("{}", Json::Array(arr).to_pretty_string());
    } else {
        for t in ThemeCatalog::all() {
            println!(
                "  {:<14} {:<26} {}",
                t.name, t.display_name, t.description
            );
        }
    }
}

fn cmd_eval(args: &[String]) -> ExitCode {
    let mut input: Option<PathBuf> = None;
    let mut autofix = false;
    let mut write_path: Option<PathBuf> = None;
    let mut brand_path: Option<PathBuf> = None;
    let mut as_json = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--autofix" => autofix = true,
            "--json" => as_json = true,
            "--brand" => {
                i += 1;
                if let Some(p) = args.get(i) {
                    brand_path = Some(PathBuf::from(p));
                }
            }
            "--write" | "-w" => {
                i += 1;
                if let Some(p) = args.get(i) {
                    write_path = Some(PathBuf::from(p));
                }
            }
            arg if !arg.starts_with('-') && input.is_none() => {
                input = Some(PathBuf::from(arg));
            }
            other => {
                eprintln!("Unknown eval option: {other}");
                return ExitCode::FAILURE;
            }
        }
        i += 1;
    }

    let Some(path) = input else {
        eprintln!("Usage: kerndeck eval <input.kd> [--autofix] [--write <fixed.kd>] [--json]");
        return ExitCode::FAILURE;
    };
    let src = match std::fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Failed to read {}: {e}", path.display());
            return ExitCode::FAILURE;
        }
    };
    let mut doc = match parse_auto(&src, path.to_str()) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    doc.base_dir = path.parent().map(|p| p.display().to_string());
    resolve_document_assets(&mut doc);
    if let Some(bp) = &brand_path {
        match load_brand_file(bp) {
            Ok(bt) => doc.brand_override = Some(bt),
            Err(e) => {
                eprintln!("Failed to load brand {}: {e}", bp.display());
                return ExitCode::FAILURE;
            }
        }
    }

    let fonts = FontRegistry::load_system();
    if autofix {
        let outcome = autofix_document(&doc, &fonts);
        if let Some(wp) = &write_path {
            let fixed = serialize_document(&outcome.document);
            if let Err(e) = std::fs::write(wp, fixed) {
                eprintln!("Failed to write {}: {e}", wp.display());
                return ExitCode::FAILURE;
            }
        }
        if as_json {
            let payload = Json::obj(vec![
                ("iterations", Json::Number(outcome.iterations as f64)),
                ("initial_defects", Json::Number(outcome.initial_report.total_defects() as f64)),
                ("final_report", outcome.final_report.to_json()),
                (
                    "actions",
                    Json::Array(
                        outcome
                            .actions
                            .iter()
                            .map(|a| Json::str(&a.description))
                            .collect(),
                    ),
                ),
            ]);
            println!("{}", payload.to_pretty_string());
        } else {
            println!(
                "KernDeck Eval --autofix: {} -> {} defect(s) in {} iteration(s) (score {}/100, {} pages)",
                outcome.initial_report.total_defects(),
                outcome.final_report.total_defects(),
                outcome.iterations,
                outcome.final_report.score,
                outcome.final_report.pages,
            );
            for act in &outcome.actions {
                println!("  [iter {}] {}", act.iteration, act.description);
            }
            for d in &outcome.final_report.defects {
                println!("  [p{}] {}: {}", d.page, d.kind.as_str(), d.message);
            }
        }
        if outcome.final_report.is_clean() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }
    } else {
        let scene = layout_document(&doc, &fonts);
        let report = evaluate_scene(&scene);
        if as_json {
            println!("{}", report.to_json().to_pretty_string());
        } else {
            println!(
                "KernDeck Eval: {} page(s), {} defect(s), score {}/100",
                report.pages,
                report.total_defects(),
                report.score
            );
            for d in &report.defects {
                println!("  [p{}] {}: {}", d.page, d.kind.as_str(), d.message);
            }
        }
        if report.is_clean() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }
    }
}

fn cmd_build(args: &[String]) -> ExitCode {
    let mut input: Option<PathBuf> = None;
    let mut out_dir = PathBuf::from(".");
    let mut formats_arg: Option<String> = None;
    let mut scale = 2.0_f32;
    let mut autofix = false;
    let mut native_charts = false;
    let mut handout = false;
    let mut brand_path: Option<PathBuf> = None;
    let mut as_json = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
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
            "-s" | "--scale" => {
                i += 1;
                if let Some(s) = args.get(i)
                    && let Ok(v) = s.parse::<f32>()
                {
                    scale = v.clamp(0.5, 4.0);
                }
            }
            "--autofix" => autofix = true,
            "--native-charts" => native_charts = true,
            "--handout" => handout = true,
            "--brand" => {
                i += 1;
                if let Some(p) = args.get(i) {
                    brand_path = Some(PathBuf::from(p));
                }
            }
            "--json" => as_json = true,
            arg if !arg.starts_with('-') && input.is_none() => {
                input = Some(PathBuf::from(arg));
            }
            other => {
                eprintln!("Unknown build option: {other}");
                return ExitCode::FAILURE;
            }
        }
        i += 1;
    }

    let Some(path) = input else {
        eprintln!("Usage: kerndeck build <input.kd> [-o <dir>] [-f pptx,pdf,png] [--autofix]");
        return ExitCode::FAILURE;
    };

    let t0 = Instant::now();
    let src = match std::fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Failed to read {}: {e}", path.display());
            return ExitCode::FAILURE;
        }
    };
    let mut parsed = match parse_auto(&src, path.to_str()) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    parsed.base_dir = path.parent().map(|p| p.display().to_string());
    resolve_document_assets(&mut parsed);
    if let Some(bp) = &brand_path {
        match load_brand_file(bp) {
            Ok(bt) => parsed.brand_override = Some(bt),
            Err(e) => {
                eprintln!("Failed to load brand {}: {e}", bp.display());
                return ExitCode::FAILURE;
            }
        }
    }

    let fonts = FontRegistry::load_system();
    let (doc, autofix_summary) = if autofix {
        let outcome = autofix_document(&parsed, &fonts);
        let msg = if outcome.iterations > 0 {
            Some(format!(
                "Autofix: {} -> {} defect(s) in {} iter(s)",
                outcome.initial_report.total_defects(),
                outcome.final_report.total_defects(),
                outcome.iterations
            ))
        } else {
            None
        };
        (outcome.document, msg)
    } else {
        (parsed, None)
    };
    if let Some(msg) = &autofix_summary
        && !as_json
    {
        println!("  [fix ] {msg}");
    }
    let scene = layout_document(&doc, &fonts);
    let report = evaluate_scene(&scene);

    if let Err(e) = std::fs::create_dir_all(&out_dir) {
        eprintln!("Failed to create {}: {e}", out_dir.display());
        return ExitCode::FAILURE;
    }

    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output")
        .to_string();

    let default_fmts = if cfg!(feature = "png") {
        "pptx,pdf,png"
    } else {
        "pptx,pdf"
    };
    let fmts: Vec<String> = formats_arg
        .as_deref()
        .unwrap_or(default_fmts)
        .split(',')
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();

    let mut json_outputs = Vec::new();
    for fmt in &fmts {
        match fmt.as_str() {
            "pptx" => match compile_pptx_with_options(&scene, &PptxOptions { native_charts }) {
                Ok(bytes) => {
                    let out_path = out_dir.join(format!("{stem}.pptx"));
                    if let Err(e) = std::fs::write(&out_path, &bytes) {
                        eprintln!("Write failed: {e}");
                        return ExitCode::FAILURE;
                    }
                    record_output(&mut json_outputs, "pptx", &out_path, bytes.len(), as_json);
                }
                Err(e) => {
                    eprintln!("PPTX error: {e}");
                    return ExitCode::FAILURE;
                }
            },
            "pdf" => {
                let res = if handout {
                    compile_handout_pdf(&scene, &fonts)
                } else {
                    compile_pdf(&scene, &fonts)
                };
                match res {
                    Ok(bytes) => {
                        let fname = if handout {
                            format!("{stem}_handout.pdf")
                        } else {
                            format!("{stem}.pdf")
                        };
                        let out_path = out_dir.join(fname);
                        if let Err(e) = std::fs::write(&out_path, &bytes) {
                            eprintln!("Write failed: {e}");
                            return ExitCode::FAILURE;
                        }
                        record_output(&mut json_outputs, "pdf", &out_path, bytes.len(), as_json);
                    }
                    Err(e) => {
                        eprintln!("PDF error: {e}");
                        return ExitCode::FAILURE;
                    }
                }
            }
            "png" => {
                #[cfg(feature = "png")]
                {
                    let pngs = kerndeck_png::render_scene_pngs(&scene, &fonts, scale);
                    for (idx, bytes) in pngs.into_iter().enumerate() {
                        let out_path = out_dir.join(format!("{stem}_p{:02}.png", idx + 1));
                        if let Err(e) = std::fs::write(&out_path, &bytes) {
                            eprintln!("Write failed: {e}");
                            return ExitCode::FAILURE;
                        }
                        record_output(&mut json_outputs, "png", &out_path, bytes.len(), as_json);
                    }
                }
                #[cfg(not(feature = "png"))]
                {
                    let _ = scale;
                    eprintln!("PNG output disabled in lite build.");
                    return ExitCode::FAILURE;
                }
            }
            "svg" => {
                let svgs = render_scene_svgs(&scene);
                for (idx, svg) in svgs.into_iter().enumerate() {
                    let out_path = out_dir.join(format!("{stem}_p{:02}.svg", idx + 1));
                    if let Err(e) = std::fs::write(&out_path, svg.as_bytes()) {
                        eprintln!("Write failed: {e}");
                        return ExitCode::FAILURE;
                    }
                    record_output(&mut json_outputs, "svg", &out_path, svg.len(), as_json);
                }
            }
            "html" => {
                let html = render_scene_html(&scene);
                let out_path = out_dir.join(format!("{stem}.html"));
                if let Err(e) = std::fs::write(&out_path, html.as_bytes()) {
                    eprintln!("Write failed: {e}");
                    return ExitCode::FAILURE;
                }
                record_output(&mut json_outputs, "html", &out_path, html.len(), as_json);
            }
            other => {
                eprintln!("Unknown format '{other}' (expected pptx, pdf, html, png, or svg)");
                return ExitCode::FAILURE;
            }
        }
    }

    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    if as_json {
        let out = Json::obj(vec![
            ("pages", Json::Number(scene.pages.len() as f64)),
            ("elapsed_ms", Json::Number((elapsed_ms * 10.0).round() / 10.0)),
            ("eval", report.to_json()),
            ("outputs", Json::Array(json_outputs)),
        ]);
        println!("{}", out.to_pretty_string());
    } else {
        println!(
            "Built {} page(s) in {:.1} ms | QA: {} defect(s) (score {}/100)",
            scene.pages.len(),
            elapsed_ms,
            report.total_defects(),
            report.score
        );
    }
    ExitCode::SUCCESS
}

fn cmd_inspect(args: &[String]) -> ExitCode {
    let as_json = args.iter().any(|a| a == "--json");
    let Some(path) = args.iter().find(|a| !a.starts_with('-')) else {
        eprintln!("Usage: kerndeck inspect <file.pptx|file.pdf> [--json]");
        return ExitCode::FAILURE;
    };
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("Failed to read {path}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".pptx") || bytes.starts_with(b"PK\x03\x04") {
        match verify_pptx_package(&bytes) {
            Ok(audit) => {
                if as_json {
                    let j = Json::obj(vec![
                        ("format", Json::str("pptx")),
                        ("valid", Json::Bool(true)),
                        ("bytes", Json::Number(bytes.len() as f64)),
                        ("zip_entries", Json::Number(audit.total_entries as f64)),
                        ("slides", Json::Number(audit.slide_count as f64)),
                        ("shapes", Json::Number(audit.shape_count as f64)),
                        ("connectors", Json::Number(audit.connector_count as f64)),
                        ("text_boxes", Json::Number(audit.text_box_count as f64)),
                        ("native_tables", Json::Number(audit.native_table_count as f64)),
                        ("native_charts", Json::Number(audit.native_chart_count as f64)),
                        ("embedded_xlsx", Json::Number(audit.embedded_xlsx_count as f64)),
                        ("groups", Json::Number(audit.group_count as f64)),
                        ("images", Json::Number(audit.image_count as f64)),
                        ("notes_slides", Json::Number(audit.notes_count as f64)),
                        ("transitions", Json::Number(audit.transition_count as f64)),
                    ]);
                    println!("{}", j.to_pretty_string());
                } else {
                    println!(
                        "OOXML PPTX VALID: {} ({:.1} KB) | {} slide(s), {} shape(s), {} editable text box(es), {} native table(s), {} native chart(s) ({} embedded xlsx), {} group(s), {} image(s), {} notes",
                        path,
                        bytes.len() as f64 / 1024.0,
                        audit.slide_count,
                        audit.shape_count,
                        audit.text_box_count,
                        audit.native_table_count,
                        audit.native_chart_count,
                        audit.embedded_xlsx_count,
                        audit.group_count,
                        audit.image_count,
                        audit.notes_count
                    );
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("OOXML PPTX INVALID: {e}");
                ExitCode::FAILURE
            }
        }
    } else if lower.ends_with(".pdf") || bytes.starts_with(b"%PDF-") {
        match verify_pdf_structure(&bytes) {
            Ok(audit) => {
                if as_json {
                    let j = Json::obj(vec![
                        ("format", Json::str("pdf")),
                        ("valid", Json::Bool(true)),
                        ("version", Json::str(&audit.version)),
                        ("bytes", Json::Number(audit.bytes as f64)),
                        ("objects", Json::Number(audit.total_objects as f64)),
                        ("pages", Json::Number(audit.page_count as f64)),
                        ("embedded_cid_fonts", Json::Number(audit.embedded_fonts as f64)),
                        ("tounicode_cmaps", Json::Number(audit.tounicode_cmaps as f64)),
                    ]);
                    println!("{}", j.to_pretty_string());
                } else {
                    println!(
                        "PDF {} VALID: {} ({:.1} KB) | {} page(s), {} object(s), {} embedded TrueType CIDFont(s), {} ToUnicode CMap(s)",
                        audit.version,
                        path,
                        audit.bytes as f64 / 1024.0,
                        audit.page_count,
                        audit.total_objects,
                        audit.embedded_fonts,
                        audit.tounicode_cmaps
                    );
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("PDF INVALID: {e}");
                ExitCode::FAILURE
            }
        }
    } else {
        eprintln!("Unsupported file format (expected .pptx or .pdf)");
        ExitCode::FAILURE
    }
}

fn cmd_inspect_pptx(args: &[String]) -> ExitCode {
    let as_json = args.iter().any(|a| a == "--json");
    let Some(path) = args.iter().find(|a| !a.starts_with('-')) else {
        eprintln!("Usage: kerndeck inspect-pptx <file.pptx> [--json]");
        return ExitCode::FAILURE;
    };
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("Failed to read {path}: {e}");
            return ExitCode::FAILURE;
        }
    };
    match inspect_pptx_archive(&bytes) {
        Ok(info) => {
            let a = &info.audit;
            if as_json {
                let theme_json = if let Some(b) = &info.brand {
                    Json::obj(vec![
                        ("name", Json::str(&b.name)),
                        ("is_dark", Json::Bool(b.is_dark)),
                        ("bg", Json::str(&b.bg)),
                        ("surface", Json::str(&b.surface)),
                        ("ink", Json::str(&b.ink)),
                        ("accent", Json::str(&b.accent)),
                        ("accent_secondary", Json::str(&b.accent_secondary)),
                        (
                            "major_font",
                            info.major_font
                                .as_deref()
                                .map_or(Json::Null, Json::str),
                        ),
                        (
                            "minor_font",
                            info.minor_font
                                .as_deref()
                                .map_or(Json::Null, Json::str),
                        ),
                        (
                            "chart_palette",
                            Json::Array(b.chart_palette.iter().map(Json::str).collect()),
                        ),
                    ])
                } else {
                    Json::Null
                };
                let payload = Json::obj(vec![
                    ("file", Json::str(path)),
                    ("valid_zip", Json::Bool(true)),
                    ("valid_xml", Json::Bool(true)),
                    ("valid_opc", Json::Bool(info.valid_opc)),
                    ("bytes", Json::Number(info.bytes as f64)),
                    ("zip_entries", Json::Number(a.total_entries as f64)),
                    ("slides", Json::Number(a.slide_count as f64)),
                    ("shapes", Json::Number(a.shape_count as f64)),
                    ("connectors", Json::Number(a.connector_count as f64)),
                    ("text_boxes", Json::Number(a.text_box_count as f64)),
                    ("native_tables", Json::Number(a.native_table_count as f64)),
                    ("native_charts", Json::Number(a.native_chart_count as f64)),
                    ("embedded_xlsx", Json::Number(a.embedded_xlsx_count as f64)),
                    ("groups", Json::Number(a.group_count as f64)),
                    ("images", Json::Number(a.image_count as f64)),
                    ("notes_slides", Json::Number(a.notes_count as f64)),
                    ("transitions", Json::Number(a.transition_count as f64)),
                    ("theme", theme_json),
                    (
                        "warnings",
                        Json::Array(info.warnings.iter().map(Json::str).collect()),
                    ),
                ]);
                println!("{}", payload.to_pretty_string());
            } else {
                let status = if info.valid_opc { "VALID OPC" } else { "VALID ZIP/XML (WARNINGS)" };
                println!(
                    "PPTX AUDIT [{status}]: {} ({:.1} KB, {} ZIP entries)",
                    path,
                    info.bytes as f64 / 1024.0,
                    a.total_entries
                );
                println!(
                    "  Slides: {} | Shapes: {} ({} connectors) | TextBoxes: {} | Groups: {} | Transitions: {}",
                    a.slide_count,
                    a.shape_count,
                    a.connector_count,
                    a.text_box_count,
                    a.group_count,
                    a.transition_count
                );
                println!(
                    "  Tables: {} | Native Charts: {} ({} embedded .xlsx) | Images: {} | Notes: {}",
                    a.native_table_count,
                    a.native_chart_count,
                    a.embedded_xlsx_count,
                    a.image_count,
                    a.notes_count
                );
                if let Some(b) = &info.brand {
                    println!(
                        "  Theme: '{}' ({}) | bg={} accent={} | Fonts: major='{}' minor='{}'",
                        b.name,
                        if b.is_dark { "dark" } else { "light" },
                        b.bg,
                        b.accent,
                        info.major_font.as_deref().unwrap_or("unknown"),
                        info.minor_font.as_deref().unwrap_or("unknown")
                    );
                }
                for w in &info.warnings {
                    println!("  Warning: {w}");
                }
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("PPTX AUDIT FAILED: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_import_pptx(args: &[String]) -> ExitCode {
    let mut input: Option<PathBuf> = None;
    let mut out_path: Option<PathBuf> = None;
    let mut fmt_opt: Option<ImportFormat> = None;
    let mut theme_override: Option<String> = None;
    let mut as_json = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--out" => {
                i += 1;
                if let Some(p) = args.get(i) {
                    out_path = Some(PathBuf::from(p));
                }
            }
            "-f" | "--format" => {
                i += 1;
                let Some(raw) = args.get(i) else {
                    eprintln!("Missing value for --format (expected kd or md)");
                    return ExitCode::FAILURE;
                };
                match ImportFormat::parse(raw) {
                    Some(f) => fmt_opt = Some(f),
                    None => {
                        eprintln!("Unknown import format '{raw}' (expected kd or md)");
                        return ExitCode::FAILURE;
                    }
                }
            }
            "--theme" => {
                i += 1;
                if let Some(t) = args.get(i) {
                    theme_override = Some(t.clone());
                }
            }
            "--json" => as_json = true,
            a if !a.starts_with('-') && input.is_none() => input = Some(PathBuf::from(a)),
            other => {
                eprintln!("Unknown import-pptx option: {other}");
                return ExitCode::FAILURE;
            }
        }
        i += 1;
    }

    let Some(src_path) = input else {
        eprintln!(
            "Usage: kerndeck import-pptx <deck.pptx> [-o <out.kd|out.md>] [--format kd|md] [--theme <name>] [--json]"
        );
        return ExitCode::FAILURE;
    };

    let fmt = fmt_opt.unwrap_or_else(|| {
        out_path
            .as_ref()
            .and_then(|p| p.extension().and_then(|e| e.to_str()))
            .map(|e| e.to_ascii_lowercase())
            .filter(|e| e == "md" || e == "markdown")
            .map(|_| ImportFormat::Markdown)
            .unwrap_or(ImportFormat::Kd)
    });

    let bytes = match std::fs::read(&src_path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("Failed to read {}: {e}", src_path.display());
            return ExitCode::FAILURE;
        }
    };

    let (deck, source) = match import_pptx_to_source(&bytes, fmt, theme_override.as_deref()) {
        Ok(res) => res,
        Err(e) => {
            eprintln!("Failed to import {}: {e}", src_path.display());
            return ExitCode::FAILURE;
        }
    };

    if let Some(op) = &out_path {
        if let Some(parent) = op.parent()
            && !parent.as_os_str().is_empty()
            && let Err(e) = std::fs::create_dir_all(parent)
        {
            eprintln!("Failed to create {}: {e}", parent.display());
            return ExitCode::FAILURE;
        }
        if let Err(e) = std::fs::write(op, &source) {
            eprintln!("Failed to write {}: {e}", op.display());
            return ExitCode::FAILURE;
        }
    }

    let fmt_str = match fmt {
        ImportFormat::Kd => "kd",
        ImportFormat::Markdown => "md",
    };
    let table_count: usize = deck
        .slides
        .iter()
        .flat_map(|s| s.blocks.iter())
        .filter(|b| matches!(b, ImportedBlock::Table(_)))
        .count();
    let notes_count: usize = deck.slides.iter().filter(|s| s.notes.is_some()).count();
    let effective_theme = theme_override.as_deref().unwrap_or(&deck.theme_name);

    if as_json {
        let mut fields = vec![
            ("input", Json::str(src_path.display().to_string())),
            ("format", Json::str(fmt_str)),
            ("theme", Json::str(effective_theme)),
            ("title", Json::str(&deck.title)),
            ("slides", Json::Number(deck.slides.len() as f64)),
            ("tables", Json::Number(table_count as f64)),
            ("notes_slides", Json::Number(notes_count as f64)),
            ("bytes", Json::Number(source.len() as f64)),
        ];
        if let Some(op) = &out_path {
            fields.push(("output", Json::str(op.display().to_string())));
        } else {
            fields.push(("source", Json::str(&source)));
        }
        println!("{}", Json::obj(fields).to_pretty_string());
    } else if let Some(op) = &out_path {
        println!(
            "Imported {} ({} slide(s), {} table(s), {} notes, theme '{}') -> {} ({:.1} KB)",
            src_path.display(),
            deck.slides.len(),
            table_count,
            notes_count,
            effective_theme,
            op.display(),
            source.len() as f64 / 1024.0
        );
    } else {
        print!("{source}");
    }
    ExitCode::SUCCESS
}

fn record_output(list: &mut Vec<Json>, fmt: &str, path: &Path, bytes: usize, quiet: bool) {
    if !quiet {
        println!(
            "  [{fmt:<4}] {} ({:.1} KB)",
            path.display(),
            bytes as f64 / 1024.0
        );
    }
    list.push(Json::obj(vec![
        ("format", Json::str(fmt)),
        ("path", Json::str(path.display().to_string())),
        ("bytes", Json::Number(bytes as f64)),
    ]));
}

fn cmd_init(args: &[String]) -> ExitCode {
    let kind = args.first().map(|s| s.as_str()).unwrap_or("deck");
    let (default_name, template) = match kind.to_ascii_lowercase().as_str() {
        "report" => (
            "research_report.kd",
            r##"doc {
  kind: report
  theme: editorial
  size: a4
  title: "Q4 2026 Industry Research Report"
  author: "Research Desk · 2026"
  subject: "Technical & Financial Deep Dive"
  footer: "INSTITUTIONAL RESEARCH · CONFIDENTIAL"
}

page "Executive Summary & Contents" {
  kicker: "SECTION 00 · OVERVIEW"
  toc title="Report Contents"
  callout title="Investment Thesis" tone=accent "Zero-overflow multi-target publishing eliminates manual layout polish across PDF and PowerPoint."
  footnote "Source: Internal benchmark analysis and public financial filings (2026)."
}

page "Unit Economics & Forecast" {
  kicker: "SECTION 01 · FINANCIAL MODEL"
  row gap=12 {
    kpi "$48.2M" label="Ending ARR" delta="+138% YoY" tone=positive spark=[12, 20, 32, 48]
    kpi "78.4%" label="Gross Margin" delta="+7.2 pts" tone=accent
    kpi "142%" label="Net Retention" delta="Best-in-Class" tone=positive
  }
  chart waterfall title="FY2026 ARR Bridge ($M)" unit="M" height=210 {
    labels: ["FY25", "New Logo", "Expand", "Churn", "FY26"]
    series "ARR": [20.2, 18.4, 11.8, -2.2, 48.2]
  }
  footnote "Note: Figures represent non-GAAP recurring software revenue."
}
"##,
        ),
        "keynote" => (
            "launch_keynote.kd",
            r##"doc {
  kind: deck
  theme: keynote-dark
  size: 16:9
  title: "Next-Gen Product Keynote"
  author: "Product Launch · 2026"
  footer: "KEYNOTE 2026"
}

slide cover {
  kicker: "INTRODUCING"
  title: "Zero-Latency Edge Intelligence"
  subtitle: "Built from silicon to compiler for deterministic performance."
  meta: "Winter Launch Keynote · 2026"
}

slide hero {
  kicker: "BREAKTHROUGH EFFICIENCY"
  title: "120 TOPS in 7 Watts."
  subtitle: "Real-time reasoning without fan noise or cloud round-trips."
  grid cols=3 gap=14 {
    kpi "120 TOPS" label="Dense FP4 Compute" delta="+3.8x Gen-1" tone=accent spark=[24, 48, 84, 120]
    kpi "7.0 W" label="Thermal Envelope" delta="Silent Fanless" tone=positive
    kpi "68 tok/s" label="14B Local Reasoning" delta="32K Context" tone=positive
  }
}
"##,
        ),
        "strategy" => (
            "strategy_bridge.kd",
            r##"doc {
  kind: deck
  theme: financial
  size: 16:9
  title: "Executive Strategy & Value Bridge"
  author: "Corporate Strategy · Q4 2026"
  footer: "BOARD OF DIRECTORS · CONFIDENTIAL"
}

slide cover {
  kicker: "BOARD STRATEGY REVIEW"
  title: "FY2026 Value Creation & Margin Bridge"
  subtitle: "Operating leverage, capital allocation, and 3-year strategic roadmap."
  meta: "Q4 2026 Board Packet"
}

slide "EBITDA Expansion & Operational OKRs" {
  kicker: "01 · VALUE BRIDGE"
  grid cols=2 weights=[1.1, 0.9] gap=14 grow=1 {
    chart waterfall title="Adjusted EBITDA Bridge ($M)" unit="M" height=230 grow=1 {
      labels: ["FY25", "Volume", "Pricing", "OpEx", "FY26"]
      series "EBITDA": [42.0, 28.5, 14.2, -11.7, 73.0]
    }
    col gap=12 grow=1 {
      progress title="Strategic Execution Scorecards" {
        item "Enterprise Migration" value=86 max=100 display="86%" tone=positive
        item "Gross Margin Target (80%)" value=78.4 max=80 display="78.4%" tone=accent
        item "SLA Reliability" value=99.98 max=100 display="99.98%" tone=positive
      }
      quote "Disciplined pricing and kernel-level automation lifted operating margin by 940 bps." author="Chief Financial Officer" role="Q4 Earnings Brief" tone=accent
    }
  }
  footnote "Source: Audited FY25 actuals and FY26 management forecast."
}
"##,
        ),
        "deck" => (
            "pitch_deck.kd",
            r##"doc {
  kind: deck
  theme: executive
  size: 16:9
  title: "Series B Investor Deck"
  author: "Founding Team · 2026"
  footer: "CONFIDENTIAL · INVESTOR PRESENTATION"
}

slide cover {
  kicker: "SERIES B FINANCING"
  title: "Next-Generation AI Infrastructure"
  subtitle: "Zero-copy distributed inference with deterministic P99 latency."
  meta: "2026 Investor Presentation"
}

slide "Traction & Unit Economics" {
  kicker: "01 · COMMERCIAL MOMENTUM"
  row gap=12 {
    kpi "$48.2M" label="Annualized ARR" delta="+380% YoY" tone=positive spark=[8, 15, 29, 48]
    kpi "142%" label="Net Retention" delta="+18 pts" tone=positive
    kpi "78.4%" label="Gross Margin" delta="+9.2 pts" tone=accent
  }
  grid cols=2 gap=14 grow=1 {
    chart bar title="Quarterly ARR ($M)" unit="M" height=210 grow=1 {
      labels: ["Q1", "Q2", "Q3", "Q4"]
      series "ARR" color="#1D4ED8": [15.4, 24.8, 35.6, 48.2]
    }
    card title="Why We Win" tone=soft grow=1 {
      bullets size=12.5 gap=7 {
        - "**3.4x Throughput:** Disaggregated prefill & decode kernels."
        - "**Zero Vendor Lock-in:** Runs across NVIDIA, AMD, and custom ASICs."
        - "**Enterprise Ready:** SOC 2 Type II and sovereign air-gapped deployment."
      }
    }
  }
}
"##,
        ),
        other => {
            eprintln!("Unknown template '{other}'. Available templates: deck, report, keynote, strategy");
            return ExitCode::FAILURE;
        }
    };

    let out_path = args
        .get(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(default_name));
    let canonical = parse_document(template)
        .map(|d| serialize_document(&d))
        .unwrap_or_else(|_| template.to_string());
    if let Err(e) = std::fs::write(&out_path, canonical) {
        eprintln!("Failed to write {}: {e}", out_path.display());
        return ExitCode::FAILURE;
    }
    println!(
        "Initialized KernDeck '{kind}' template -> {}",
        out_path.display()
    );
    ExitCode::SUCCESS
}

fn cmd_fmt(args: &[String]) -> ExitCode {
    let mut input: Option<PathBuf> = None;
    let mut write_in_place = false;
    let mut check_only = false;

    for arg in args {
        match arg.as_str() {
            "-w" | "--write" => write_in_place = true,
            "--check" => check_only = true,
            a if !a.starts_with('-') && input.is_none() => input = Some(PathBuf::from(a)),
            other => {
                eprintln!("Unknown fmt option: {other}");
                return ExitCode::FAILURE;
            }
        }
    }
    let Some(path) = input else {
        eprintln!("Usage: kerndeck fmt <input.kd> [--write] [--check]");
        return ExitCode::FAILURE;
    };
    let src = match std::fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Failed to read {}: {e}", path.display());
            return ExitCode::FAILURE;
        }
    };
    let doc = match parse_document(&src) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let formatted = serialize_document(&doc);
    if check_only {
        if src == formatted {
            println!("OK: {} is canonically formatted", path.display());
            return ExitCode::SUCCESS;
        }
        eprintln!("DIFF: {} needs formatting (run `kerndeck fmt --write`)", path.display());
        return ExitCode::FAILURE;
    }
    if write_in_place {
        if let Err(e) = std::fs::write(&path, &formatted) {
            eprintln!("Failed to write {}: {e}", path.display());
            return ExitCode::FAILURE;
        }
        println!("Formatted {}", path.display());
    } else {
        print!("{formatted}");
    }
    ExitCode::SUCCESS
}

fn cmd_watch(args: &[String]) -> ExitCode {
    let Some(input_str) = args.iter().find(|a| !a.starts_with('-')) else {
        eprintln!("Usage: kerndeck watch <input.kd> [-o DIR] [-f pptx,pdf,png] [--autofix]");
        return ExitCode::FAILURE;
    };
    let input_path = PathBuf::from(input_str);
    if !input_path.exists() {
        eprintln!("File not found: {}", input_path.display());
        return ExitCode::FAILURE;
    }

    let mut interval_ms = 250u64;
    let mut build_args = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--interval-ms" {
            i += 1;
            if let Some(v) = args.get(i).and_then(|s| s.parse::<u64>().ok()) {
                interval_ms = v.clamp(50, 5000);
            }
        } else {
            build_args.push(args[i].clone());
        }
        i += 1;
    }

    println!(
        "Watching {} (poll {}ms, Ctrl-C to stop)...",
        input_path.display(),
        interval_ms
    );
    let mut last_mtime = std::fs::metadata(&input_path).and_then(|m| m.modified()).ok();
    let _ = cmd_build(&build_args);

    loop {
        std::thread::sleep(std::time::Duration::from_millis(interval_ms));
        let cur_mtime = std::fs::metadata(&input_path).and_then(|m| m.modified()).ok();
        if cur_mtime != last_mtime {
            last_mtime = cur_mtime;
            println!("\n[watch] Change detected -> rebuilding...");
            let _ = cmd_build(&build_args);
        }
    }
}

fn cmd_diff(args: &[String]) -> ExitCode {
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut as_json = false;
    let mut strict = false;

    for arg in args {
        match arg.as_str() {
            "--json" => as_json = true,
            "--strict" => strict = true,
            a if !a.starts_with('-') => paths.push(PathBuf::from(a)),
            other => {
                eprintln!("Unknown diff option: {other}");
                return ExitCode::FAILURE;
            }
        }
    }
    if paths.len() != 2 {
        eprintln!("Usage: kerndeck diff <old.kd> <new.kd> [--json] [--strict]");
        return ExitCode::FAILURE;
    }

    let load_scene = |p: &Path, fonts: &FontRegistry| -> Result<kerndeck_core::Scene, String> {
        let src = std::fs::read_to_string(p)
            .map_err(|e| format!("Failed to read {}: {e}", p.display()))?;
        let mut doc = parse_auto(&src, p.to_str()).map_err(|e| e.to_string())?;
        doc.base_dir = p.parent().map(|d| d.display().to_string());
        resolve_document_assets(&mut doc);
        Ok(layout_document(&doc, fonts))
    };

    let fonts = FontRegistry::load_system();
    let old_scene = match load_scene(&paths[0], &fonts) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let new_scene = match load_scene(&paths[1], &fonts) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };

    let old_rep = evaluate_scene(&old_scene);
    let new_rep = evaluate_scene(&new_scene);
    let page_delta = new_scene.pages.len() as i64 - old_scene.pages.len() as i64;
    let defect_delta = new_rep.total_defects() as i64 - old_rep.total_defects() as i64;
    let score_delta = new_rep.score as i64 - old_rep.score as i64;

    let max_pages = old_scene.pages.len().max(new_scene.pages.len());
    let mut page_diffs = Vec::new();
    let mut changed_count = 0usize;

    for idx in 0..max_pages {
        let pno = idx + 1;
        let old_p = old_scene.pages.get(idx);
        let new_p = new_scene.pages.get(idx);
        let old_c = old_rep.composition.get(idx);
        let new_c = new_rep.composition.get(idx);
        let old_def = old_rep.defects.iter().filter(|d| d.page == pno).count() as i64;
        let new_def = new_rep.defects.iter().filter(|d| d.page == pno).count() as i64;

        let (status, max_shift_pt, ws_delta, word_delta, title_new) = match (old_p, new_p) {
            (None, Some(np)) => (
                "added",
                0.0_f32,
                new_c.map_or(0.0, |c| c.whitespace_pct),
                new_c.map_or(0_i64, |c| c.word_count as i64),
                np.title.clone(),
            ),
            (Some(op), None) => (
                "removed",
                0.0_f32,
                -old_c.map_or(0.0, |c| c.whitespace_pct),
                -old_c.map_or(0_i64, |c| c.word_count as i64),
                op.title.clone(),
            ),
            (Some(op), Some(np)) => {
                let mut old_by_key: std::collections::HashMap<(u8, String, usize), kerndeck_core::Rect> =
                    std::collections::HashMap::new();
                let mut old_counts: std::collections::HashMap<(u8, String), usize> =
                    std::collections::HashMap::new();
                for ob in &op.boxes {
                    let k = (ob.kind as u8, ob.label.clone());
                    let occ = *old_counts.entry(k.clone()).and_modify(|c| *c += 1).or_insert(0);
                    old_by_key.insert((k.0, k.1, occ), ob.rect);
                }
                let mut new_counts: std::collections::HashMap<(u8, String), usize> =
                    std::collections::HashMap::new();
                let mut shift = 0.0_f32;
                for nb in &np.boxes {
                    let k = (nb.kind as u8, nb.label.clone());
                    let occ = *new_counts.entry(k.clone()).and_modify(|c| *c += 1).or_insert(0);
                    if let Some(orect) = old_by_key.get(&(k.0, k.1, occ)) {
                        let d = (nb.rect.x - orect.x)
                            .abs()
                            .max((nb.rect.y - orect.y).abs())
                            .max((nb.rect.w - orect.w).abs())
                            .max((nb.rect.h - orect.h).abs());
                        if d > shift {
                            shift = d;
                        }
                    }
                }
                let ws_d = new_c.map_or(0.0, |c| c.whitespace_pct)
                    - old_c.map_or(0.0, |c| c.whitespace_pct);
                let w_d = new_c.map_or(0_i64, |c| c.word_count as i64)
                    - old_c.map_or(0_i64, |c| c.word_count as i64);
                let changed = op.title != np.title
                    || old_def != new_def
                    || shift > 0.5
                    || ws_d.abs() > 0.5
                    || w_d != 0
                    || op.boxes.len() != np.boxes.len();
                (
                    if changed { "modified" } else { "unchanged" },
                    shift,
                    ws_d,
                    w_d,
                    np.title.clone(),
                )
            }
            (None, None) => continue,
        };
        if status != "unchanged" {
            changed_count += 1;
        }
        page_diffs.push(Json::obj(vec![
            ("page", Json::Number(pno as f64)),
            ("status", Json::str(status)),
            ("title", Json::str(title_new)),
            ("defect_delta", Json::Number(new_def.saturating_sub(old_def) as f64)),
            ("max_shift_pt", Json::Number((max_shift_pt as f64 * 10.0).round() / 10.0)),
            ("whitespace_delta_pct", Json::Number((ws_delta as f64 * 10.0).round() / 10.0)),
            ("word_delta", Json::Number(word_delta as f64)),
        ]));
    }

    if as_json {
        let out = Json::obj(vec![
            ("old_pages", Json::Number(old_scene.pages.len() as f64)),
            ("new_pages", Json::Number(new_scene.pages.len() as f64)),
            ("page_delta", Json::Number(page_delta as f64)),
            ("old_defects", Json::Number(old_rep.total_defects() as f64)),
            ("new_defects", Json::Number(new_rep.total_defects() as f64)),
            ("defect_delta", Json::Number(defect_delta as f64)),
            ("old_score", Json::Number(old_rep.score as f64)),
            ("new_score", Json::Number(new_rep.score as f64)),
            ("score_delta", Json::Number(score_delta as f64)),
            ("changed_pages", Json::Number(changed_count as f64)),
            ("pages", Json::Array(page_diffs)),
        ]);
        println!("{}", out.to_pretty_string());
    } else {
        println!(
            "KernDeck Diff: {} -> {} page(s) ({:+}), defects {} -> {} ({:+}), score {} -> {} ({:+}) | {} page(s) changed",
            old_scene.pages.len(),
            new_scene.pages.len(),
            page_delta,
            old_rep.total_defects(),
            new_rep.total_defects(),
            defect_delta,
            old_rep.score,
            new_rep.score,
            score_delta,
            changed_count
        );
        for p in &page_diffs {
            let st = p.get("status").and_then(Json::as_str).unwrap_or("unchanged");
            if st == "unchanged" {
                continue;
            }
            let pno = p.get("page").and_then(Json::as_f64).unwrap_or(0.0) as usize;
            let title = p.get("title").and_then(Json::as_str).unwrap_or("");
            let dd = p.get("defect_delta").and_then(Json::as_f64).unwrap_or(0.0) as i64;
            let sh = p.get("max_shift_pt").and_then(Json::as_f64).unwrap_or(0.0);
            let wd = p.get("word_delta").and_then(Json::as_f64).unwrap_or(0.0) as i64;
            let ws = p
                .get("whitespace_delta_pct")
                .and_then(Json::as_f64)
                .unwrap_or(0.0);
            println!(
                "  [p{pno:02} {st:<8}] \"{title}\" | defects {:+}, shift {:.1}pt, words {:+}, whitespace {:+.1}%",
                dd, sh, wd, ws
            );
        }
    }

    if strict && defect_delta > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn load_brand_file(path: &Path) -> Result<BrandTheme, String> {
    let lower = path.to_string_lossy().to_ascii_lowercase();
    if lower.ends_with(".pptx") {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        extract_brand_from_pptx(&bytes, None)
    } else {
        let raw = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        BrandTheme::from_json_str(&raw)
    }
}

fn cmd_theme(args: &[String]) -> ExitCode {
    if args.first().map(|s| s.as_str()) != Some("import") {
        eprintln!("Usage: kerndeck theme import <corp.pptx> [-o brand.kdtheme] [--logo-out logo.png] [--json]");
        return ExitCode::FAILURE;
    }
    let mut pptx_path: Option<PathBuf> = None;
    let mut out_path: Option<PathBuf> = None;
    let mut logo_out: Option<PathBuf> = None;
    let mut as_json = false;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--out" => {
                i += 1;
                if let Some(p) = args.get(i) {
                    out_path = Some(PathBuf::from(p));
                }
            }
            "--logo-out" => {
                i += 1;
                if let Some(p) = args.get(i) {
                    logo_out = Some(PathBuf::from(p));
                }
            }
            "--json" => as_json = true,
            a if !a.starts_with('-') && pptx_path.is_none() => {
                pptx_path = Some(PathBuf::from(a));
            }
            other => {
                eprintln!("Unknown theme import option: {other}");
                return ExitCode::FAILURE;
            }
        }
        i += 1;
    }

    let Some(src_path) = pptx_path else {
        eprintln!("Usage: kerndeck theme import <corp.pptx> [-o brand.kdtheme] [--logo-out logo.png] [--json]");
        return ExitCode::FAILURE;
    };
    let bytes = match std::fs::read(&src_path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("Failed to read {}: {e}", src_path.display());
            return ExitCode::FAILURE;
        }
    };
    let brand = match extract_brand_from_pptx(&bytes, logo_out.as_deref()) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("Failed to extract brand from {}: {e}", src_path.display());
            return ExitCode::FAILURE;
        }
    };
    let pretty = brand.to_json().to_pretty_string();
    if let Some(op) = &out_path
        && let Err(e) = std::fs::write(op, &pretty)
    {
        eprintln!("Failed to write {}: {e}", op.display());
        return ExitCode::FAILURE;
    }
    if as_json || out_path.is_none() {
        println!("{pretty}");
    } else if let Some(op) = &out_path {
        println!(
            "Extracted corporate brand '{}' ({}, accent {}, {}) -> {}",
            brand.name,
            if brand.is_dark { "dark" } else { "light" },
            brand.accent,
            match brand.heading_family {
                kerndeck_core::FontFamily::Serif => "serif",
                kerndeck_core::FontFamily::Mono => "mono",
                kerndeck_core::FontFamily::Sans => "sans",
            },
            op.display()
        );
    }
    ExitCode::SUCCESS
}

fn cmd_convert(args: &[String]) -> ExitCode {
    let mut input: Option<PathBuf> = None;
    let mut out_path: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--out" => {
                i += 1;
                if let Some(p) = args.get(i) {
                    out_path = Some(PathBuf::from(p));
                }
            }
            a if !a.starts_with('-') && input.is_none() => input = Some(PathBuf::from(a)),
            other => {
                eprintln!("Unknown convert option: {other}");
                return ExitCode::FAILURE;
            }
        }
        i += 1;
    }
    let Some(path) = input else {
        eprintln!("Usage: kerndeck convert <input.md> [-o output.kd]");
        return ExitCode::FAILURE;
    };
    let src = match std::fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Failed to read {}: {e}", path.display());
            return ExitCode::FAILURE;
        }
    };
    let mut doc = match parse_auto(&src, path.to_str()) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    doc.base_dir = path.parent().map(|p| p.display().to_string());
    resolve_document_assets(&mut doc);
    let kd = serialize_document(&doc);
    if let Some(op) = &out_path {
        if let Err(e) = std::fs::write(op, &kd) {
            eprintln!("Failed to write {}: {e}", op.display());
            return ExitCode::FAILURE;
        }
        println!("Converted {} -> {}", path.display(), op.display());
    } else {
        print!("{kd}");
    }
    ExitCode::SUCCESS
}

fn cmd_serve(args: &[String]) -> ExitCode {
    #[cfg(feature = "png")]
    {
        let mut file: Option<PathBuf> = None;
        let mut port = 4173u16;
        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "-p" | "--port" => {
                    i += 1;
                    if let Some(p) = args.get(i).and_then(|s| s.parse::<u16>().ok()) {
                        port = p;
                    }
                }
                a if !a.starts_with('-') && file.is_none() => file = Some(PathBuf::from(a)),
                other => {
                    eprintln!("Unknown serve option: {other}");
                    return ExitCode::FAILURE;
                }
            }
            i += 1;
        }
        if let Err(e) = studio::run_live_studio(file, port) {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
        ExitCode::SUCCESS
    }
    #[cfg(not(feature = "png"))]
    {
        let _ = args;
        eprintln!("`kerndeck serve` is disabled in lite build; rebuild with default features.");
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_version_matches_cargo_package_version() {
        assert_eq!(VERSION, "6.5.0");
    }

    #[test]
    fn cli_brand_loader_and_build_reject_corrupt_and_empty_pptx_cleanly() {
        let dir = std::env::temp_dir().join(format!("kerndeck_cli_brand_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");

        let empty_pptx = dir.join("empty.pptx");
        std::fs::write(&empty_pptx, b"").expect("write empty pptx");
        assert!(load_brand_file(&empty_pptx).is_err());

        let corrupt_pptx = dir.join("corrupt.pptx");
        std::fs::write(&corrupt_pptx, b"PK\x03\x04corrupted_garbage_bytes").expect("write corrupt pptx");
        assert!(load_brand_file(&corrupt_pptx).is_err());

        let corrupt_theme = dir.join("corrupt.kdtheme");
        std::fs::write(&corrupt_theme, "{ invalid json").expect("write corrupt kdtheme");
        assert!(load_brand_file(&corrupt_theme).is_err());

        let deck_path = dir.join("sample.kd");
        std::fs::write(
            &deck_path,
            "doc { kind: deck theme: executive size: 16:9 title: \"Test\" }\nslide \"S1\" {\n  notes: \"Presenter talking point for S1.\"\n  text \"Hello\"\n}\n",
        )
        .expect("write sample kd");

        let out_dir = dir.join("out");
        let build_args = vec![
            deck_path.display().to_string(),
            "-o".to_string(),
            out_dir.display().to_string(),
            "-f".to_string(),
            "pptx,pdf,svg".to_string(),
            "--brand".to_string(),
            corrupt_pptx.display().to_string(),
        ];
        assert_eq!(cmd_build(&build_args), ExitCode::FAILURE);

        let eval_args = vec![
            deck_path.display().to_string(),
            "--brand".to_string(),
            empty_pptx.display().to_string(),
        ];
        assert_eq!(cmd_eval(&eval_args), ExitCode::FAILURE);

        // Valid build works under both full and lite builds (pptx, pdf, svg)
        let ok_args = vec![
            deck_path.display().to_string(),
            "-o".to_string(),
            out_dir.display().to_string(),
            "-f".to_string(),
            "pptx,pdf,svg".to_string(),
        ];
        assert_eq!(cmd_build(&ok_args), ExitCode::SUCCESS);
        assert!(out_dir.join("sample.pptx").exists());
        assert!(out_dir.join("sample.pdf").exists());
        assert!(out_dir.join("sample_p01.svg").exists());

        // `--handout` emits portrait A4 Speaker-Notes Handout PDF (`sample_handout.pdf`)
        let handout_args = vec![
            deck_path.display().to_string(),
            "-o".to_string(),
            out_dir.display().to_string(),
            "-f".to_string(),
            "pdf".to_string(),
            "--handout".to_string(),
        ];
        assert_eq!(cmd_build(&handout_args), ExitCode::SUCCESS);
        let handout_pdf = out_dir.join("sample_handout.pdf");
        assert!(handout_pdf.exists());
        let handout_bytes = std::fs::read(&handout_pdf).expect("read handout pdf");
        assert!(verify_pdf_structure(&handout_bytes).is_ok());

        // `inspect-pptx` succeeds on valid deck (text & JSON) and rejects corrupt zip cleanly
        let pptx_str = out_dir.join("sample.pptx").display().to_string();
        assert_eq!(
            cmd_inspect_pptx(&[pptx_str.clone(), "--json".to_string()]),
            ExitCode::SUCCESS
        );
        assert_eq!(cmd_inspect_pptx(std::slice::from_ref(&pptx_str)), ExitCode::SUCCESS);
        assert_eq!(
            cmd_inspect_pptx(&[corrupt_pptx.display().to_string()]),
            ExitCode::FAILURE
        );

        // `import-pptx` reverse-imports into .kd and .md (with theme restyle) and rejects corrupt zip
        let imported_kd = dir.join("imported.kd");
        let imported_md = dir.join("imported.md");
        assert_eq!(
            cmd_import_pptx(&[
                pptx_str.clone(),
                "-o".to_string(),
                imported_kd.display().to_string(),
                "--theme".to_string(),
                "keynote-dark".to_string(),
                "--json".to_string(),
            ]),
            ExitCode::SUCCESS
        );
        assert!(imported_kd.exists());
        let kd_text = std::fs::read_to_string(&imported_kd).expect("read imported kd");
        assert!(kd_text.contains("theme: keynote-dark"));
        assert!(kd_text.contains("Presenter talking point for S1."));
        assert_eq!(cmd_eval(&[imported_kd.display().to_string()]), ExitCode::SUCCESS);

        assert_eq!(
            cmd_import_pptx(&[
                pptx_str,
                "-o".to_string(),
                imported_md.display().to_string(),
            ]),
            ExitCode::SUCCESS
        );
        assert!(imported_md.exists());
        let md_text = std::fs::read_to_string(&imported_md).expect("read imported md");
        assert!(md_text.contains("<!-- notes:"));
        assert_eq!(cmd_eval(&[imported_md.display().to_string()]), ExitCode::SUCCESS);

        assert_eq!(
            cmd_import_pptx(&[corrupt_pptx.display().to_string()]),
            ExitCode::FAILURE
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cli_html5_build_and_parallel_mailmerge_csv_and_json_e2e() {
        let dir = std::env::temp_dir().join(format!(
            "kerndeck_cli_v65_html_mm_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");

        let tpl_path = dir.join("qbr_tpl.kd");
        std::fs::write(
            &tpl_path,
            r##"doc {
  kind: deck
  theme: {{theme|executive}}
  size: 16:9
  title: "{{account}} — Q4 Business Review"
  author: "Enterprise Success"
  transition: push
}
slide cover {
  kicker: "STRATEGIC QBR"
  title: "{{account}}"
  subtitle: "ARR {{arr}} · Net Retention {{nrr}}"
  notes: "Open with {{account}} renewal roadmap and {{note}}."
}
slide "Quarterly Expansion & Metrics" transition=wipe {
  kicker: "01 · PERFORMANCE"
  notes: "Highlight {{arr}} annualized run-rate for {{account}}."
  row gap=12 {
    kpi "{{arr}}" label="Annualized ARR" delta="{{yoy}}" tone=positive
    kpi "{{nrr}}" label="Net Retention" delta="Top Decile" tone=accent
  }
  chart bar title="Quarterly ARR ($M)" unit="M" height=190 {
    labels: ["Q1", "Q2", "Q3", "Q4"]
    series "ARR": [{{q1}}, {{q2}}, {{q3}}, {{q4}}]
  }
}
"##,
        )
        .expect("write template");

        // 1. CSV parallel mail-merge (with quoted account name containing quotes + CJK)
        let csv_path = dir.join("accounts.csv");
        std::fs::write(
            &csv_path,
            "account,theme,arr,nrr,yoy,q1,q2,q3,q4,note\n\
             \"Apex \"\"Cloud\"\" Inc\",executive,$14.8M,148%,+92%,8.2,10.4,12.6,14.8,sovereign rollout\n\
             Nova Semi,keynote-dark,$22.6M,161%,+118%,11.0,14.5,18.2,22.6,亚太扩张\n",
        )
        .expect("write csv");

        let csv_out = dir.join("out_csv");
        let csv_args = vec![
            tpl_path.display().to_string(),
            "--data".to_string(),
            csv_path.display().to_string(),
            "-o".to_string(),
            csv_out.display().to_string(),
            "-f".to_string(),
            "pptx,pdf,html".to_string(),
            "--name-col".to_string(),
            "account".to_string(),
            "--json".to_string(),
        ];
        assert_eq!(
            mailmerge::cmd_mailmerge(&csv_args, load_brand_file),
            ExitCode::SUCCESS
        );

        for slug in ["apex_cloud_inc", "nova_semi"] {
            let pptx_bytes = std::fs::read(csv_out.join(format!("{slug}.pptx"))).expect("read pptx");
            assert_eq!(verify_pptx_package(&pptx_bytes).expect("valid pptx").slide_count, 2);

            let pdf_path = csv_out.join(format!("{slug}.pdf"));
            let pdf_bytes = std::fs::read(&pdf_path).expect("read pdf");
            assert_eq!(verify_pdf_structure(&pdf_bytes).expect("valid pdf").page_count, 2);

            let html = std::fs::read_to_string(csv_out.join(format!("{slug}.html"))).expect("read html");
            assert!(html.starts_with("<!DOCTYPE html>"));
            assert!(html.contains(r#"data-kerndeck-slides="2""#));
            assert!(html.contains(r#""transition":"wipe""#));
            assert!(html.contains("toggleNotes"));
            assert!(html.contains("toggleGrid"));
            assert!(html.contains("toggleLaser"));
        }

        // Cross-check PDF text extraction with `-enc UTF-8` when Poppler is available
        let nova_pdf = csv_out.join("nova_semi.pdf");
        if let Ok(out) = std::process::Command::new("pdftotext")
            .args(["-enc", "UTF-8"])
            .arg(&nova_pdf)
            .arg("-")
            .output()
            && out.status.success()
        {
            let txt = String::from_utf8_lossy(&out.stdout);
            let fonts = FontRegistry::load_system();
            if fonts.has_truetype(kerndeck_font::FontSlot::LatinSansRegular) {
                assert!(txt.contains("Nova Semi"), "missing substituted account in pdf: {txt}");
                assert!(txt.contains("$22.6M"), "missing substituted ARR in pdf: {txt}");
            }
        }

        // 2. JSON parallel mail-merge + standalone `-f html` build
        let json_path = dir.join("accounts.json");
        std::fs::write(
            &json_path,
            r#"[
              {"account":"Helios BioLabs","theme":"financial","arr":"$9.2M","nrr":"134%","yoy":"+68%","q1":5.4,"q2":6.6,"q3":7.9,"q4":9.2,"note":"FDA Q4 milestone"},
              {"account":"Pacific FinTech","theme":"venture","arr":"$11.4M","nrr":"142%","yoy":"+85%","q1":6.1,"q2":7.8,"q3":9.5,"q4":11.4,"note":"low-latency settlement"}
            ]"#,
        )
        .expect("write json");

        let json_out = dir.join("out_json");
        let json_args = vec![
            tpl_path.display().to_string(),
            "--data".to_string(),
            json_path.display().to_string(),
            "-o".to_string(),
            json_out.display().to_string(),
            "-f".to_string(),
            "pptx,html".to_string(),
            "--name-col".to_string(),
            "account".to_string(),
        ];
        assert_eq!(
            mailmerge::cmd_mailmerge(&json_args, load_brand_file),
            ExitCode::SUCCESS
        );
        let helios_html = std::fs::read_to_string(json_out.join("helios_biolabs.html")).expect("helios html");
        assert!(helios_html.contains("Helios BioLabs"));
        assert!(helios_html.contains("FDA Q4 milestone"));

        // Direct `kerndeck build ... -f html` test
        let standalone_kd = dir.join("single.kd");
        std::fs::write(
            &standalone_kd,
            "doc { kind: deck theme: executive size: 16:9 title: \"HTML5 Deck\" transition: fade }\nslide \"Intro\" { notes: \"Welcome presenter\" text \"Hello HTML5\" }\n",
        )
        .expect("write single kd");
        let single_out = dir.join("single_out");
        assert_eq!(
            cmd_build(&[
                standalone_kd.display().to_string(),
                "-o".to_string(),
                single_out.display().to_string(),
                "-f".to_string(),
                "html".to_string(),
            ]),
            ExitCode::SUCCESS
        );
        let single_html = std::fs::read_to_string(single_out.join("single.html")).expect("read single html");
        assert!(single_html.contains("Welcome presenter"));
        assert!(single_html.contains("Hello HTML5"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
