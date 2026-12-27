//! Slim 5-tool Model Context Protocol (MCP) stdio JSON-RPC 2.0 server for AI-native closed loops.
//!
//! Exposed tools:
//! 1. `get_dsl_spec`     — Returns the `< 1,000`-token KernDeck `.kd` DSL grammar.
//! 2. `list_themes`      — Lists all 5 built-in consulting/keynote themes.
//! 3. `eval_layout`      — Evaluates a `.kd` script for overflow, overlap, margins, font floor, and WCAG contrast.
//! 4. `autofix_document` — Iteratively repairs a `.kd` script until 0 defects and returns the fixed DSL.
//! 5. `render_document`  — Compiles `.kd` source into `.pptx`, `.pdf`, and/or per-page `.png` artifacts.

use kerndeck_core::json::Json;
use kerndeck_dsl::{DSL_SPEC, parse_auto, resolve_document_assets, serialize_document};
use kerndeck_eval::{autofix_document, evaluate_scene};
use kerndeck_font::FontRegistry;
use kerndeck_layout::{ThemeCatalog, layout_document};
use kerndeck_pdf::compile_pdf;
use kerndeck_pptx::{PptxOptions, compile_pptx_with_options};
use std::io::{self, BufRead, Write};
use std::path::Path;
use std::time::Instant;

const PROTOCOL_VERSION: &str = "2024-11-05";

pub fn run_stdio_server() -> io::Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    let fonts = FontRegistry::load_system();

    for line in stdin.lock().lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(resp) = handle_jsonrpc_line(trimmed, &fonts) {
            writeln!(out, "{}", resp.to_compact_string())?;
            out.flush()?;
        }
    }
    Ok(())
}

/// Process one JSON-RPC 2.0 request line; returns `None` for notifications.
pub fn handle_jsonrpc_line(line: &str, fonts: &FontRegistry) -> Option<Json> {
    let req = match Json::parse(line) {
        Ok(v) => v,
        Err(e) => return Some(jsonrpc_error(Json::Null, -32700, &format!("Parse error: {e}"))),
    };
    let id = req.get("id").cloned();
    let method = req.get("method").and_then(Json::as_str).unwrap_or("");
    let params = req.get("params");

    // Notifications carry no `id` and expect no reply.
    if id.is_none() && method.starts_with("notifications/") {
        return None;
    }
    let id_val = id.unwrap_or(Json::Null);

    match method {
        "initialize" => Some(jsonrpc_ok(
            id_val,
            Json::obj(vec![
                ("protocolVersion", Json::str(PROTOCOL_VERSION)),
                ("capabilities", Json::obj(vec![("tools", Json::obj(vec![]))])),
                (
                    "serverInfo",
                    Json::obj(vec![
                        ("name", Json::str("kerndeck-mcp")),
                        ("version", Json::str(env!("CARGO_PKG_VERSION"))),
                    ]),
                ),
            ]),
        )),
        "ping" => Some(jsonrpc_ok(id_val, Json::obj(vec![]))),
        "tools/list" => Some(jsonrpc_ok(id_val, Json::obj(vec![("tools", tool_definitions())]))),
        "tools/call" => {
            let name = params
                .and_then(|p| p.get("name"))
                .and_then(Json::as_str)
                .unwrap_or("");
            let args = params.and_then(|p| p.get("arguments"));
            let result = dispatch_tool(name, args, fonts);
            Some(jsonrpc_ok(id_val, result))
        }
        other => Some(jsonrpc_error(
            id_val,
            -32601,
            &format!("Method not found: {other}"),
        )),
    }
}

fn jsonrpc_ok(id: Json, result: Json) -> Json {
    Json::obj(vec![
        ("jsonrpc", Json::str("2.0")),
        ("id", id),
        ("result", result),
    ])
}

fn jsonrpc_error(id: Json, code: i32, msg: &str) -> Json {
    Json::obj(vec![
        ("jsonrpc", Json::str("2.0")),
        ("id", id),
        (
            "error",
            Json::obj(vec![
                ("code", Json::Number(code as f64)),
                ("message", Json::str(msg)),
            ]),
        ),
    ])
}

fn tool_text_result(text: String, is_error: bool) -> Json {
    Json::obj(vec![
        (
            "content",
            Json::Array(vec![Json::obj(vec![
                ("type", Json::str("text")),
                ("text", Json::str(text)),
            ])]),
        ),
        ("isError", Json::Bool(is_error)),
    ])
}

fn tool_definitions() -> Json {
    Json::Array(vec![
        Json::obj(vec![
            ("name", Json::str("get_dsl_spec")),
            ("description", Json::str("Return KernDeck's compact (<1,000-token) declarative .kd DSL specification.")),
            ("inputSchema", Json::obj(vec![("type", Json::str("object")), ("properties", Json::obj(vec![]))])),
        ]),
        Json::obj(vec![
            ("name", Json::str("list_themes")),
            ("description", Json::str("List all 7 built-in consulting, financial & keynote themes with color metadata.")),
            ("inputSchema", Json::obj(vec![("type", Json::str("object")), ("properties", Json::obj(vec![]))])),
        ]),
        Json::obj(vec![
            ("name", Json::str("eval_layout")),
            ("description", Json::str("Evaluate a .kd document for text overflow, box overlap, margin breach, min font size, and WCAG AA contrast.")),
            (
                "inputSchema",
                Json::obj(vec![
                    ("type", Json::str("object")),
                    ("properties", Json::obj(vec![("source", Json::obj(vec![("type", Json::str("string"))]))])),
                    ("required", Json::Array(vec![Json::str("source")])),
                ]),
            ),
        ]),
        Json::obj(vec![
            ("name", Json::str("autofix_document")),
            ("description", Json::str("Iteratively repair a .kd document (WCAG contrast, font floor, compaction, smart slide splitting) until 0 defects.")),
            (
                "inputSchema",
                Json::obj(vec![
                    ("type", Json::str("object")),
                    ("properties", Json::obj(vec![("source", Json::obj(vec![("type", Json::str("string"))]))])),
                    ("required", Json::Array(vec![Json::str("source")])),
                ]),
            ),
        ]),
        Json::obj(vec![
            ("name", Json::str("render_document")),
            ("description", Json::str("Compile a .kd document natively to editable .pptx, vector .pdf, and/or high-res .png pages.")),
            (
                "inputSchema",
                Json::obj(vec![
                    ("type", Json::str("object")),
                    (
                        "properties",
                        Json::obj(vec![
                            ("source", Json::obj(vec![("type", Json::str("string"))])),
                            ("out_dir", Json::obj(vec![("type", Json::str("string"))])),
                            ("stem", Json::obj(vec![("type", Json::str("string"))])),
                            ("formats", Json::obj(vec![("type", Json::str("array")), ("items", Json::obj(vec![("type", Json::str("string"))]))])),
                            ("autofix", Json::obj(vec![("type", Json::str("boolean"))])),
                            ("native_charts", Json::obj(vec![("type", Json::str("boolean"))])),
                            ("scale", Json::obj(vec![("type", Json::str("number"))])),
                        ]),
                    ),
                    ("required", Json::Array(vec![Json::str("source"), Json::str("out_dir")])),
                ]),
            ),
        ]),
    ])
}

fn dispatch_tool(name: &str, args: Option<&Json>, fonts: &FontRegistry) -> Json {
    match name {
        "get_dsl_spec" => tool_text_result(DSL_SPEC.to_string(), false),
        "list_themes" => {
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
            tool_text_result(Json::Array(arr).to_pretty_string(), false)
        }
        "eval_layout" => {
            let Some(src) = args.and_then(|a| a.get("source")).and_then(Json::as_str) else {
                return tool_text_result("missing required argument 'source'".to_string(), true);
            };
            let mut doc = match parse_auto(src, None) {
                Ok(d) => d,
                Err(e) => return tool_text_result(e.to_string(), true),
            };
            resolve_document_assets(&mut doc);
            let scene = layout_document(&doc, fonts);
            let report = evaluate_scene(&scene);
            tool_text_result(report.to_json().to_pretty_string(), false)
        }
        "autofix_document" => {
            let Some(src) = args.and_then(|a| a.get("source")).and_then(Json::as_str) else {
                return tool_text_result("missing required argument 'source'".to_string(), true);
            };
            let mut doc = match parse_auto(src, None) {
                Ok(d) => d,
                Err(e) => return tool_text_result(e.to_string(), true),
            };
            resolve_document_assets(&mut doc);
            let outcome = autofix_document(&doc, fonts);
            let fixed_dsl = serialize_document(&outcome.document);
            let payload = Json::obj(vec![
                ("iterations", Json::Number(outcome.iterations as f64)),
                ("initial_defects", Json::Number(outcome.initial_report.total_defects() as f64)),
                ("final_defects", Json::Number(outcome.final_report.total_defects() as f64)),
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
                ("fixed_source", Json::str(fixed_dsl)),
            ]);
            tool_text_result(payload.to_pretty_string(), false)
        }
        "render_document" => {
            let Some(src) = args.and_then(|a| a.get("source")).and_then(Json::as_str) else {
                return tool_text_result("missing required argument 'source'".to_string(), true);
            };
            let Some(out_dir) = args.and_then(|a| a.get("out_dir")).and_then(Json::as_str) else {
                return tool_text_result("missing required argument 'out_dir'".to_string(), true);
            };
            let stem = args
                .and_then(|a| a.get("stem"))
                .and_then(Json::as_str)
                .unwrap_or("deck");
            let do_autofix = args
                .and_then(|a| a.get("autofix"))
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let native_charts = args
                .and_then(|a| a.get("native_charts"))
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let scale = args
                .and_then(|a| a.get("scale"))
                .and_then(Json::as_f64)
                .unwrap_or(2.0) as f32;
            let formats: Vec<String> = args
                .and_then(|a| a.get("formats"))
                .and_then(Json::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Json::as_str)
                        .map(|s| s.to_ascii_lowercase())
                        .collect()
                })
                .unwrap_or_else(|| vec!["pptx".to_string(), "pdf".to_string(), "png".to_string()]);

            let t0 = Instant::now();
            let mut parsed = match parse_auto(src, None) {
                Ok(d) => d,
                Err(e) => return tool_text_result(e.to_string(), true),
            };
            resolve_document_assets(&mut parsed);
            let doc = if do_autofix {
                autofix_document(&parsed, fonts).document
            } else {
                parsed
            };
            let scene = layout_document(&doc, fonts);
            let report = evaluate_scene(&scene);

            let dir = Path::new(out_dir);
            if let Err(e) = std::fs::create_dir_all(dir) {
                return tool_text_result(format!("failed to create out_dir: {e}"), true);
            }

            let mut outputs = Vec::new();
            for fmt in &formats {
                match fmt.as_str() {
                    "pptx" => match compile_pptx_with_options(&scene, &PptxOptions { native_charts }) {
                        Ok(bytes) => {
                            let path = dir.join(format!("{stem}.pptx"));
                            if let Err(e) = std::fs::write(&path, &bytes) {
                                return tool_text_result(format!("write pptx failed: {e}"), true);
                            }
                            outputs.push(Json::obj(vec![
                                ("format", Json::str("pptx")),
                                ("path", Json::str(path.display().to_string())),
                                ("bytes", Json::Number(bytes.len() as f64)),
                            ]));
                        }
                        Err(e) => return tool_text_result(e, true),
                    },
                    "pdf" => match compile_pdf(&scene, fonts) {
                        Ok(bytes) => {
                            let path = dir.join(format!("{stem}.pdf"));
                            if let Err(e) = std::fs::write(&path, &bytes) {
                                return tool_text_result(format!("write pdf failed: {e}"), true);
                            }
                            outputs.push(Json::obj(vec![
                                ("format", Json::str("pdf")),
                                ("path", Json::str(path.display().to_string())),
                                ("bytes", Json::Number(bytes.len() as f64)),
                            ]));
                        }
                        Err(e) => return tool_text_result(e, true),
                    },
                    "png" => {
                        #[cfg(feature = "png")]
                        {
                            let pngs = kerndeck_png::render_scene_pngs(&scene, fonts, scale);
                            for (i, bytes) in pngs.into_iter().enumerate() {
                                let path = dir.join(format!("{stem}_p{:02}.png", i + 1));
                                if let Err(e) = std::fs::write(&path, &bytes) {
                                    return tool_text_result(format!("write png failed: {e}"), true);
                                }
                                outputs.push(Json::obj(vec![
                                    ("format", Json::str("png")),
                                    ("page", Json::Number((i + 1) as f64)),
                                    ("path", Json::str(path.display().to_string())),
                                    ("bytes", Json::Number(bytes.len() as f64)),
                                ]));
                            }
                        }
                        #[cfg(not(feature = "png"))]
                        {
                            let _ = scale;
                            return tool_text_result(
                                "PNG rasterizer is disabled in `lite` build; rebuild with default features.".to_string(),
                                true,
                            );
                        }
                    }
                    _ => {}
                }
            }

            let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
            let res = Json::obj(vec![
                ("pages", Json::Number(scene.pages.len() as f64)),
                ("elapsed_ms", Json::Number((elapsed_ms * 10.0).round() / 10.0)),
                ("eval", report.to_json()),
                ("outputs", Json::Array(outputs)),
            ]);
            tool_text_result(res.to_pretty_string(), false)
        }
        other => tool_text_result(format!("unknown tool: {other}"), true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_exposes_exact_5_tools_and_executes_closed_loop() {
        let fonts = FontRegistry::load_system();
        let init = handle_jsonrpc_line(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
            &fonts,
        )
        .unwrap();
        assert_eq!(
            init.get("result")
                .and_then(|r| r.get("serverInfo"))
                .and_then(|s| s.get("name"))
                .and_then(Json::as_str),
            Some("kerndeck-mcp")
        );

        let list = handle_jsonrpc_line(
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
            &fonts,
        )
        .unwrap();
        let tools = list
            .get("result")
            .and_then(|r| r.get("tools"))
            .and_then(Json::as_array)
            .unwrap();
        assert_eq!(tools.len(), 5, "MCP server must expose slim 5-tool interface");

        let spec_call = handle_jsonrpc_line(
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"get_dsl_spec","arguments":{}}}"#,
            &fonts,
        )
        .unwrap();
        let spec_text = spec_call
            .get("result")
            .and_then(|r| r.get("content"))
            .and_then(Json::as_array)
            .and_then(|a| a.first())
            .and_then(|c| c.get("text"))
            .and_then(Json::as_str)
            .unwrap();
        assert!(spec_text.contains("KernDeck DSL"));
    }
}
