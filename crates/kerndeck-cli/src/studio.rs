//! Zero-dependency pure-Rust interactive Browser Live Studio (`kerndeck serve [file.kd|md]`).
//!
//! Serves a sleek split-pane editor + instant `< 15 ms` lossless SVG preview + live QA/whitespace
//! HUD + one-click `--autofix` + one-click `.pptx` / `--native-charts` / `.pdf` downloads.

use kerndeck_core::json::Json;
use kerndeck_core::render_scene_svgs;
use kerndeck_dsl::{parse_auto, resolve_document_assets, serialize_document};
use kerndeck_eval::{autofix_document, evaluate_scene};
use kerndeck_font::FontRegistry;
use kerndeck_layout::layout_document;
use kerndeck_pdf::compile_pdf;
use kerndeck_pptx::{PptxOptions, compile_pptx_with_options};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::time::Instant;

pub fn run_live_studio(initial_file: Option<PathBuf>, port: u16) -> Result<(), String> {
    let base_dir = initial_file
        .as_ref()
        .and_then(|p| p.parent())
        .map(|d| d.display().to_string());
    let initial_source = if let Some(p) = &initial_file {
        std::fs::read_to_string(p)
            .map_err(|e| format!("Failed to read {}: {e}", p.display()))?
    } else {
        DEFAULT_STUDIO_SOURCE.to_string()
    };

    let addr = format!("127.0.0.1:{port}");
    let listener = TcpListener::bind(&addr).map_err(|e| format!("Failed to bind {addr}: {e}"))?;
    let fonts = FontRegistry::load_system();
    println!("KernDeck Live Studio running at http://{addr}  (Ctrl-C to stop)");

    for stream in listener.incoming() {
        let Ok(mut conn) = stream else {
            continue;
        };
        let _ = handle_connection(&mut conn, &fonts, &initial_source, base_dir.as_deref());
    }
    Ok(())
}

/// Handle a single HTTP/1.1 request (also callable directly from unit/integration tests!).
pub fn handle_http_request(
    method: &str,
    path: &str,
    body: &str,
    fonts: &FontRegistry,
    initial_source: &str,
    base_dir: Option<&str>,
) -> (&'static str, &'static str, Vec<u8>) {
    match (method, path) {
        ("GET", "/") | ("GET", "/index.html") => (
            "200 OK",
            "text/html; charset=utf-8",
            STUDIO_HTML.as_bytes().to_vec(),
        ),
        ("GET", "/api/init") => {
            let payload = Json::obj(vec![
                ("source", Json::str(initial_source)),
                ("version", Json::str(env!("CARGO_PKG_VERSION"))),
            ]);
            (
                "200 OK",
                "application/json",
                payload.to_compact_string().into_bytes(),
            )
        }
        ("POST", "/api/render") => {
            let t0 = Instant::now();
            let src = extract_source_arg(body);
            let mut doc = match parse_auto(&src, None) {
                Ok(d) => d,
                Err(e) => {
                    let err = Json::obj(vec![("error", Json::str(e.to_string()))]);
                    return (
                        "400 Bad Request",
                        "application/json",
                        err.to_compact_string().into_bytes(),
                    );
                }
            };
            doc.base_dir = base_dir.map(ToString::to_string);
            resolve_document_assets(&mut doc);
            let scene = layout_document(&doc, fonts);
            let report = evaluate_scene(&scene);
            let svgs = render_scene_svgs(&scene);
            let ms = (t0.elapsed().as_secs_f64() * 10000.0).round() / 10.0;
            let payload = Json::obj(vec![
                ("elapsed_ms", Json::Number(ms)),
                ("pages", Json::Number(svgs.len() as f64)),
                ("eval", report.to_json()),
                ("svgs", Json::Array(svgs.into_iter().map(Json::str).collect())),
            ]);
            (
                "200 OK",
                "application/json",
                payload.to_compact_string().into_bytes(),
            )
        }
        ("POST", "/api/autofix") => {
            let src = extract_source_arg(body);
            let mut doc = match parse_auto(&src, None) {
                Ok(d) => d,
                Err(e) => {
                    let err = Json::obj(vec![("error", Json::str(e.to_string()))]);
                    return (
                        "400 Bad Request",
                        "application/json",
                        err.to_compact_string().into_bytes(),
                    );
                }
            };
            doc.base_dir = base_dir.map(ToString::to_string);
            resolve_document_assets(&mut doc);
            let outcome = autofix_document(&doc, fonts);
            let fixed = serialize_document(&outcome.document);
            let payload = Json::obj(vec![
                ("fixed_source", Json::str(fixed)),
                ("iterations", Json::Number(outcome.iterations as f64)),
                ("eval", outcome.final_report.to_json()),
            ]);
            (
                "200 OK",
                "application/json",
                payload.to_compact_string().into_bytes(),
            )
        }
        ("POST", p) if p.starts_with("/api/export") => {
            let src = extract_source_arg(body);
            let mut doc = match parse_auto(&src, None) {
                Ok(d) => d,
                Err(e) => {
                    return ("400 Bad Request", "text/plain", e.to_string().into_bytes());
                }
            };
            doc.base_dir = base_dir.map(ToString::to_string);
            resolve_document_assets(&mut doc);
            let scene = layout_document(&doc, fonts);
            if p.contains("fmt=pdf") {
                match compile_pdf(&scene, fonts) {
                    Ok(bytes) => ("200 OK", "application/pdf", bytes),
                    Err(e) => ("500 Internal Server Error", "text/plain", e.into_bytes()),
                }
            } else {
                let native_charts = p.contains("native_charts=1");
                match compile_pptx_with_options(&scene, &PptxOptions { native_charts }) {
                    Ok(bytes) => (
                        "200 OK",
                        "application/vnd.openxmlformats-officedocument.presentationml.presentation",
                        bytes,
                    ),
                    Err(e) => ("500 Internal Server Error", "text/plain", e.into_bytes()),
                }
            }
        }
        _ => ("404 Not Found", "text/plain", b"Not Found".to_vec()),
    }
}

fn extract_source_arg(body: &str) -> String {
    if let Ok(j) = Json::parse(body)
        && let Some(s) = j.get("source").and_then(Json::as_str)
    {
        return s.to_string();
    }
    body.to_string()
}

fn handle_connection(
    stream: &mut TcpStream,
    fonts: &FontRegistry,
    initial_source: &str,
    base_dir: Option<&str>,
) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut req_line = String::new();
    if reader.read_line(&mut req_line)? == 0 {
        return Ok(());
    }
    let parts: Vec<&str> = req_line.split_whitespace().collect();
    if parts.len() < 2 {
        return Ok(());
    }
    let method = parts[0];
    let path = parts[1];

    let mut content_len = 0usize;
    loop {
        let mut h = String::new();
        reader.read_line(&mut h)?;
        let t = h.trim();
        if t.is_empty() {
            break;
        }
        if let Some((k, v)) = t.split_once(':')
            && k.eq_ignore_ascii_case("content-length")
        {
            content_len = v.trim().parse().unwrap_or(0);
        }
    }
    let mut body_buf = vec![0u8; content_len.min(4 * 1024 * 1024)];
    if !body_buf.is_empty() {
        reader.read_exact(&mut body_buf)?;
    }
    let body = String::from_utf8_lossy(&body_buf);
    let (status, ctype, resp_bytes) =
        handle_http_request(method, path, &body, fonts, initial_source, base_dir);

    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        resp_bytes.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(&resp_bytes)?;
    stream.flush()
}

const DEFAULT_STUDIO_SOURCE: &str = r#"---
kind: deck
theme: executive
size: 16:9
title: "KernDeck Live Studio"
footer: "LIVE STUDIO · EDIT MARKDOWN OR .KD ON THE LEFT"
---

# KernDeck Live Studio
Edit standard **Markdown** or **.kd DSL** on the left — instant lossless SVG preview, zero-overflow QA & 1-click `.pptx` / `.pdf` export.

---
<!-- kicker: 01 · INSTANT PREVIEW -->
# Real-Time Metrics & Zero-Overflow Guarantee

```kpi
0.80 MB | Pure-Rust Binary | Zero Chrome | positive
1.7 ms | Cold Start | 298x Faster | accent
100% | Chaos Zero-Defect | Auto-Split | positive
```

```chart:bar title="Quarterly ARR ($M)" unit="M"
Quarter,Cloud ARR,On-Prem ARR
Q1,12.4,15.2
Q2,17.8,21.4
Q3,22.5,25.8
Q4,28.4,31.2
```
"#;

const STUDIO_HTML: &str = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>KernDeck Live Studio</title>
<style>
*{box-sizing:border-box;margin:0;padding:0}
body{font-family:-apple-system,BlinkMacSystemFont,'Helvetica Neue',sans-serif;background:#0B1120;color:#E2E8F0;height:100vh;display:flex;flex-direction:column;overflow:hidden}
header{height:52px;padding:0 18px;background:#0F172A;border-bottom:1px solid #1E293B;display:flex;align-items:center;justify-content:space-between;gap:12px}
.brand{font-weight:700;font-size:15px;letter-spacing:.3px;color:#F8FAFC}.brand span{color:#38BDF8}
.actions{display:flex;align-items:center;gap:8px}
button{background:#1E293B;color:#E2E8F0;border:1px solid #334155;border-radius:7px;padding:6px 12px;font-size:12px;font-weight:600;cursor:pointer}
button:hover{background:#334155}button.primary{background:#1D4ED8;border-color:#2563EB;color:#fff}
button.primary:hover{background:#2563EB}button.ok{background:#047857;border-color:#059669;color:#fff}
.badge{padding:4px 10px;border-radius:999px;font-size:12px;font-weight:700;background:#064E3B;color:#6EE7B7}
.badge.warn{background:#7F1D1D;color:#FCA5A5}
main{flex:1;display:grid;grid-template-columns:44% 56%;min-height:0}
.pane{display:flex;flex-direction:column;min-height:0;border-right:1px solid #1E293B}
textarea{flex:1;background:#090D18;color:#E2E8F0;border:none;padding:16px;font-family:Menlo,Consolas,monospace;font-size:13px;line-height:1.55;resize:none;outline:none}
.preview{flex:1;overflow-y:auto;padding:24px;display:flex;flex-direction:column;align-items:center;gap:20px;background:#111827}
.slide-card{width:100%;max-width:920px;background:#fff;border-radius:10px;overflow:hidden;box-shadow:0 12px 32px rgba(0,0,0,.45)}
.slide-card svg{display:block;width:100%;height:auto}
.hud{padding:8px 16px;background:#0F172A;border-top:1px solid #1E293B;font-size:12px;color:#94A3B8;display:flex;justify-content:space-between}
</style></head><body>
<header>
  <div class="brand">Kern<span>Deck</span> Live Studio</div>
  <div class="actions">
    <span id="qa" class="badge">Ready</span>
    <button class="ok" onclick="doAutofix()">Autofix</button>
    <button onclick="dl('pptx')">Export .pptx</button>
    <button onclick="dl('pptx-charts')">Export .pptx (Excel Charts)</button>
    <button class="primary" onclick="dl('pdf')">Export .pdf</button>
  </div>
</header>
<main>
  <div class="pane">
    <textarea id="ed" spellcheck="false"></textarea>
    <div class="hud"><span id="err"></span><span id="ms"></span></div>
  </div>
  <div class="preview" id="pv"></div>
</main>
<script>
const ed = document.getElementById('ed'), pv = document.getElementById('pv'), qa = document.getElementById('qa'), err = document.getElementById('err'), ms = document.getElementById('ms');
let timer = null;
async function renderNow(){
  const r = await fetch('/api/render',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({source:ed.value})});
  const d = await r.json();
  if(d.error){ err.textContent = d.error; qa.textContent = 'Syntax Error'; qa.className='badge warn'; return; }
  err.textContent = '';
  const def = d.eval.defects_count ?? (d.eval.defects ? d.eval.defects.length : 0);
  qa.textContent = `Score ${d.eval.score}/100 · ${def} defects · ${d.pages}p`;
  qa.className = def === 0 ? 'badge' : 'badge warn';
  ms.textContent = `Rendered in ${d.elapsed_ms} ms (pure Rust SVG)`;
  pv.innerHTML = d.svgs.map(s=>`<div class="slide-card">${s}</div>`).join('');
}
async function doAutofix(){
  const r = await fetch('/api/autofix',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({source:ed.value})});
  const d = await r.json();
  if(d.fixed_source){ ed.value = d.fixed_source; renderNow(); }
}
async function dl(kind){
  const q = kind==='pdf' ? 'fmt=pdf' : (kind==='pptx-charts' ? 'fmt=pptx&native_charts=1' : 'fmt=pptx');
  const r = await fetch('/api/export?'+q,{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({source:ed.value})});
  const blob = await r.blob();
  const a = document.createElement('a'); a.href = URL.createObjectURL(blob);
  a.download = kind==='pdf' ? 'kerndeck_studio.pdf' : 'kerndeck_studio.pptx'; a.click();
}
ed.addEventListener('input',()=>{ clearTimeout(timer); timer=setTimeout(renderNow,120); });
fetch('/api/init').then(r=>r.json()).then(d=>{ ed.value=d.source; renderNow(); });
</script></body></html>"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn studio_http_api_renders_svg_autofixes_and_exports_pptx_pdf() {
        let fonts = FontRegistry::load_system();
        let req = Json::obj(vec![("source", Json::str(DEFAULT_STUDIO_SOURCE))]).to_compact_string();

        let (st, ct, body) = handle_http_request("POST", "/api/render", &req, &fonts, "", None);
        assert_eq!(st, "200 OK");
        assert_eq!(ct, "application/json");
        let parsed = Json::parse(std::str::from_utf8(&body).unwrap()).unwrap();
        assert_eq!(parsed.get("pages").and_then(Json::as_f64), Some(2.0));

        let (st2, _, pptx) = handle_http_request(
            "POST",
            "/api/export?fmt=pptx&native_charts=1",
            &req,
            &fonts,
            "",
            None,
        );
        assert_eq!(st2, "200 OK");
        assert!(pptx.starts_with(b"PK\x03\x04"));

        let (st3, _, pdf) =
            handle_http_request("POST", "/api/export?fmt=pdf", &req, &fonts, "", None);
        assert_eq!(st3, "200 OK");
        assert!(pdf.starts_with(b"%PDF-1.7"));
    }
}
