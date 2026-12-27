//! End-to-end 5-tool MCP JSON-RPC 2.0 closed-loop verification test.

use kerndeck_core::json::Json;
use kerndeck_font::FontRegistry;
use kerndeck_mcp::handle_jsonrpc_line;

fn extract_tool_text(resp: &Json) -> String {
    assert_eq!(
        resp.get("result").and_then(|r| r.get("isError")).and_then(Json::as_bool),
        Some(false),
        "MCP tool returned error: {}",
        resp.to_pretty_string()
    );
    resp.get("result")
        .and_then(|r| r.get("content"))
        .and_then(Json::as_array)
        .and_then(|a| a.first())
        .and_then(|c| c.get("text"))
        .and_then(Json::as_str)
        .expect("missing tool text")
        .to_string()
}

#[test]
fn mcp_closed_loop_eval_autofix_and_render_three_formats() {
    let fonts = FontRegistry::load_system();

    // 1. list_themes returns all 7 themes
    let themes_resp = handle_jsonrpc_line(
        r#"{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"list_themes","arguments":{}}}"#,
        &fonts,
    )
    .unwrap();
    let themes_json = Json::parse(&extract_tool_text(&themes_resp)).unwrap();
    assert_eq!(themes_json.as_array().unwrap().len(), 7);

    // 2. Deliberately broken deck (low contrast + tiny font + 18 overflowing bullets)
    let mut bullets = String::new();
    for i in 1..=18 {
        bullets.push_str(&format!("- \\\"**Point {i}:** AI 推理集群零溢出排版测试内容。\\\"\\n"));
    }
    let broken_src = format!(
        "doc {{ kind: deck theme: executive size: 16:9 title: \\\"MCP Loop\\\" }}\\nslide \\\"Broken\\\" {{\\n  text \\\"Tiny\\\" size=6 color=\\\"#E2E8F0\\\"\\n  bullets {{\\n{bullets}  }}\\n}}"
    );

    let eval_req = format!(
        r#"{{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{{"name":"eval_layout","arguments":{{"source":"{broken_src}"}}}}}}"#
    );
    let eval_resp = handle_jsonrpc_line(&eval_req, &fonts).unwrap();
    let eval_json = Json::parse(&extract_tool_text(&eval_resp)).unwrap();
    assert!(
        eval_json.get("total_defects").and_then(Json::as_i64).unwrap() >= 2,
        "expected broken deck to report defects"
    );

    // 3. autofix_document repairs it to 0 defects!
    let fix_req = format!(
        r#"{{"jsonrpc":"2.0","id":12,"method":"tools/call","params":{{"name":"autofix_document","arguments":{{"source":"{broken_src}"}}}}}}"#
    );
    let fix_resp = handle_jsonrpc_line(&fix_req, &fonts).unwrap();
    let fix_json = Json::parse(&extract_tool_text(&fix_resp)).unwrap();
    assert_eq!(
        fix_json.get("final_defects").and_then(Json::as_i64),
        Some(0),
        "MCP autofix must reach 0 defects: {}",
        fix_json.to_pretty_string()
    );

    // 4. render_document compiles fixed deck to PPTX + PDF (+ PNG when feature enabled) in temp dir!
    let out_dir = std::env::temp_dir().join(format!("kerndeck_mcp_e2e_out_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out_dir);
    let fixed_src = fix_json
        .get("fixed_source")
        .and_then(Json::as_str)
        .unwrap();

    #[cfg(feature = "png")]
    let formats = vec![Json::str("pptx"), Json::str("pdf"), Json::str("png")];
    #[cfg(not(feature = "png"))]
    let formats = vec![Json::str("pptx"), Json::str("pdf")];

    let render_req = Json::obj(vec![
        ("jsonrpc", Json::str("2.0")),
        ("id", Json::Number(13.0)),
        ("method", Json::str("tools/call")),
        (
            "params",
            Json::obj(vec![
                ("name", Json::str("render_document")),
                (
                    "arguments",
                    Json::obj(vec![
                        ("source", Json::str(fixed_src)),
                        ("out_dir", Json::str(out_dir.display().to_string())),
                        ("stem", Json::str("mcp_test")),
                        ("formats", Json::Array(formats)),
                        ("scale", Json::Number(1.0)),
                    ]),
                ),
            ]),
        ),
    ]);
    let render_resp = handle_jsonrpc_line(&render_req.to_compact_string(), &fonts).unwrap();
    let render_json = Json::parse(&extract_tool_text(&render_resp)).unwrap();
    assert_eq!(
        render_json
            .get("eval")
            .and_then(|e| e.get("total_defects"))
            .and_then(Json::as_i64),
        Some(0)
    );
    assert!(out_dir.join("mcp_test.pptx").exists());
    assert!(out_dir.join("mcp_test.pdf").exists());
    #[cfg(feature = "png")]
    assert!(out_dir.join("mcp_test_p01.png").exists());

    // In lite builds (without `png` feature), requesting PNG must fail cleanly with isError=true.
    #[cfg(not(feature = "png"))]
    {
        let png_req = Json::obj(vec![
            ("jsonrpc", Json::str("2.0")),
            ("id", Json::Number(14.0)),
            ("method", Json::str("tools/call")),
            (
                "params",
                Json::obj(vec![
                    ("name", Json::str("render_document")),
                    (
                        "arguments",
                        Json::obj(vec![
                            ("source", Json::str(fixed_src)),
                            ("out_dir", Json::str(out_dir.display().to_string())),
                            ("stem", Json::str("mcp_test_lite")),
                            ("formats", Json::Array(vec![Json::str("png")])),
                        ]),
                    ),
                ]),
            ),
        ]);
        let png_resp = handle_jsonrpc_line(&png_req.to_compact_string(), &fonts).unwrap();
        assert_eq!(
            png_resp
                .get("result")
                .and_then(|r| r.get("isError"))
                .and_then(Json::as_bool),
            Some(true),
            "lite build should report structured MCP error for disabled png format"
        );
    }

    let _ = std::fs::remove_dir_all(&out_dir);
}
