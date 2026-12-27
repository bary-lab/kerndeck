//! Zero-dependency standalone single-file Interactive HTML5 Presentation compiler.
//!
//! Embeds every slide's lossless vector SVG, speaker notes, and OOXML-aligned transition style
//! (`fade`, `push`, `wipe`, `none`) into a sleek offline Reveal-style HTML5 player featuring:
//! - Keyboard (`ArrowLeft`/`ArrowRight`/`Space`/`Home`/`End`) & touch-swipe navigation
//! - Presenter Speaker-Notes Mode (`S`) with current slide, next-slide preview, notes & live timer
//! - Slide Overview Grid (`G`) with instant jump-to-slide thumbnails
//! - Fullscreen (`F`), Laser Pointer (`L`), and CSS slide transitions

use crate::json::Json;
use crate::scene::Scene;
use crate::svg::render_page_svg;
use crate::xml::escape_xml;

/// Compile a unified `Scene` into a self-contained offline interactive HTML5 presentation.
pub fn render_scene_html(scene: &Scene) -> String {
    let title = if scene.title.trim().is_empty() {
        "KernDeck Presentation"
    } else {
        scene.title.as_str()
    };
    let accent = scene.theme.accents[0].to_hex_string();

    let mut slide_entries = Vec::with_capacity(scene.pages.len());
    for (idx, page) in scene.pages.iter().enumerate() {
        let svg = render_page_svg(page);
        let slide_title = if page.title.trim().is_empty() {
            format!("Slide {}", idx + 1)
        } else {
            page.title.clone()
        };
        slide_entries.push(Json::obj(vec![
            ("title", Json::str(slide_title)),
            ("notes", Json::str(page.notes.as_deref().unwrap_or(""))),
            ("transition", Json::str(page.transition.as_str())),
            ("w", Json::Number(page.size.w as f64)),
            ("h", Json::Number(page.size.h as f64)),
            ("svg", Json::str(svg)),
        ]));
    }

    let payload = Json::obj(vec![
        ("title", Json::str(title)),
        ("author", Json::str(&scene.author)),
        ("accent", Json::str(&accent)),
        ("slides", Json::Array(slide_entries)),
    ]);
    // Prevent premature `</script>` or HTML comment breakouts inside inline JSON script block.
    let safe_json = payload
        .to_compact_string()
        .replace("</", "<\\/")
        .replace("<!--", "<\\!--");

    let mut out = String::with_capacity(safe_json.len() + 6_144);
    out.push_str("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\"/>\n<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"/>\n<title>");
    out.push_str(&escape_xml(title));
    out.push_str("</title>\n<style>:root{--accent:");
    out.push_str(&accent);
    out.push_str(";--bg:#090d16;--panel:#111827;--border:#1f2937;--ink:#f8fafc;--muted:#94a3b8}");
    out.push_str(HTML_DECK_CSS);
    out.push_str("</style>\n</head>\n<body data-kerndeck-slides=\"");
    out.push_str(&scene.pages.len().to_string());
    out.push_str("\">\n");
    out.push_str(HTML_DECK_BODY);
    out.push_str("<script id=\"kd-deck-data\" type=\"application/json\">");
    out.push_str(&safe_json);
    out.push_str("</script>\n<script>");
    out.push_str(HTML_DECK_JS);
    out.push_str("</script>\n</body>\n</html>\n");
    out
}

const HTML_DECK_CSS: &str = r#"*{box-sizing:border-box;margin:0;padding:0}
html,body{width:100%;height:100%;overflow:hidden;background:var(--bg);color:var(--ink);font-family:-apple-system,BlinkMacSystemFont,"Segoe UI",Inter,"PingFang SC","Microsoft YaHei",sans-serif;-webkit-font-smoothing:antialiased}
#app{position:relative;width:100%;height:100%;display:flex;align-items:center;justify-content:center;padding:18px 18px 54px}
#stage-wrap{position:relative;width:100%;height:100%;display:flex;align-items:center;justify-content:center}
#stage{position:relative;max-width:100%;max-height:100%;aspect-ratio:16/9;background:#000;border-radius:10px;overflow:hidden;box-shadow:0 24px 64px rgba(0,0,0,.55),0 0 0 1px rgba(255,255,255,.08)}
.slide-layer{position:absolute;inset:0;display:flex;align-items:center;justify-content:center}
.slide-layer svg{width:100%;height:100%;display:block}
.tr-fade{animation:kdFade .34s ease both}
.tr-push-fwd{animation:kdPushFwd .34s cubic-bezier(.22,.8,.28,1) both}
.tr-push-bwd{animation:kdPushBwd .34s cubic-bezier(.22,.8,.28,1) both}
.tr-wipe{animation:kdWipe .38s cubic-bezier(.22,.8,.28,1) both}
@keyframes kdFade{from{opacity:0}to{opacity:1}}
@keyframes kdPushFwd{from{transform:translateX(8%);opacity:0}to{transform:none;opacity:1}}
@keyframes kdPushBwd{from{transform:translateX(-8%);opacity:0}to{transform:none;opacity:1}}
@keyframes kdWipe{from{clip-path:inset(0 100% 0 0)}to{clip-path:inset(0 0 0 0)}}
#hud{position:fixed;left:50%;bottom:12px;transform:translateX(-50%);display:flex;align-items:center;gap:6px;padding:6px 10px;border-radius:999px;background:rgba(15,23,42,.86);backdrop-filter:blur(10px);border:1px solid rgba(148,163,184,.2);z-index:30;font-size:12px}
#hud button{background:transparent;color:var(--ink);border:1px solid transparent;border-radius:999px;padding:4px 9px;cursor:pointer;font-size:12px;font-weight:600;transition:background .15s,border-color .15s}
#hud button:hover,#hud button.on{background:rgba(255,255,255,.12);border-color:rgba(255,255,255,.22)}
#hud button.on{color:#fff;background:var(--accent)}
#counter{min-width:58px;text-align:center;color:var(--muted);font-variant-numeric:tabular-nums;font-weight:600}
#progress{position:fixed;left:0;bottom:0;height:3px;background:var(--accent);transition:width .25s ease;z-index:35}
#laser{position:fixed;width:16px;height:16px;border-radius:50%;pointer-events:none;display:none;transform:translate(-50%,-50%);background:radial-gradient(circle,#fff 0%,#ff2d55 38%,rgba(255,45,85,.18) 72%,transparent 100%);box-shadow:0 0 18px 4px rgba(255,45,85,.7);z-index:60}
body.laser-on #stage{cursor:none}
body.laser-on #laser{display:block}
body.presenter #app{display:grid;grid-template-columns:minmax(0,1.55fr) minmax(280px,1fr);gap:16px;align-items:stretch;padding:16px 16px 56px}
#notes-panel{display:none;flex-direction:column;gap:12px;background:var(--panel);border:1px solid var(--border);border-radius:12px;padding:14px;overflow:hidden}
body.presenter #notes-panel{display:flex}
.np-head{display:flex;align-items:center;justify-content:space-between;gap:8px;padding-bottom:8px;border-bottom:1px solid var(--border)}
.np-timer{font-size:20px;font-weight:700;font-variant-numeric:tabular-nums;letter-spacing:.5px}
.np-btns{display:flex;gap:6px}
.np-btns button{background:#1e293b;color:var(--ink);border:1px solid #334155;border-radius:6px;padding:4px 9px;font-size:11px;font-weight:600;cursor:pointer}
.np-label{font-size:10px;font-weight:700;letter-spacing:.9px;text-transform:uppercase;color:var(--muted);margin-bottom:4px}
#next-box{width:100%;aspect-ratio:16/9;background:#020617;border-radius:8px;overflow:hidden;border:1px solid var(--border);display:flex;align-items:center;justify-content:center;color:var(--muted);font-size:12px}
#next-box svg{width:100%;height:100%;display:block}
#notes-body{flex:1;overflow-y:auto;background:#0b1220;border:1px solid var(--border);border-radius:8px;padding:12px;font-size:14px;line-height:1.65;color:#e2e8f0;white-space:pre-wrap}
#grid-overlay{position:fixed;inset:0;background:rgba(9,13,22,.94);backdrop-filter:blur(12px);z-index:45;display:none;flex-direction:column;padding:20px 24px 64px;overflow-y:auto}
body.grid-on #grid-overlay{display:flex}
.grid-top{display:flex;align-items:center;justify-content:space-between;margin-bottom:16px}
.grid-top h2{font-size:16px;font-weight:700}
#grid-cards{display:grid;grid-template-columns:repeat(auto-fill,minmax(240px,1fr));gap:16px}
.g-card{background:var(--panel);border:2px solid var(--border);border-radius:10px;overflow:hidden;cursor:pointer;transition:transform .14s,border-color .14s}
.g-card:hover{transform:translateY(-2px);border-color:rgba(255,255,255,.35)}
.g-card.active{border-color:var(--accent)}
.g-thumb{aspect-ratio:16/9;background:#000;overflow:hidden}
.g-thumb svg{width:100%;height:100%;display:block}
.g-meta{padding:8px 10px;font-size:12px;display:flex;gap:8px;align-items:center}
.g-num{color:var(--accent);font-weight:700;font-variant-numeric:tabular-nums}
.g-title{overflow:hidden;text-overflow:ellipsis;white-space:nowrap;color:#e2e8f0}
#help-box{position:fixed;right:16px;bottom:56px;background:rgba(15,23,42,.95);border:1px solid #334155;border-radius:10px;padding:12px 14px;font-size:12px;line-height:1.7;z-index:50;display:none}
body.help-on #help-box{display:block}
kbd{background:#1e293b;border:1px solid #475569;border-radius:4px;padding:1px 5px;font-family:ui-monospace,SFMono-Regular,Menlo,monospace;font-size:11px}"#;

const HTML_DECK_BODY: &str = r#"<div id="app">
  <div id="stage-wrap"><div id="stage" aria-live="polite"></div></div>
  <aside id="notes-panel" aria-label="Presenter Notes">
    <div class="np-head">
      <div><div class="np-label">Presenter Timer</div><div id="timer" class="np-timer">00:00</div></div>
      <div class="np-btns"><button id="t-toggle" type="button">Pause</button><button id="t-reset" type="button">Reset</button></div>
    </div>
    <div><div class="np-label">Next Slide</div><div id="next-box"></div></div>
    <div style="flex:1;display:flex;flex-direction:column;min-height:0">
      <div class="np-label" id="notes-slide-title">Speaker Notes</div>
      <div id="notes-body"></div>
    </div>
  </aside>
</div>
<div id="grid-overlay" aria-label="Slide Overview">
  <div class="grid-top"><h2 id="grid-heading">Slide Overview</h2><button id="grid-close" type="button" style="background:#1e293b;color:#f8fafc;border:1px solid #334155;border-radius:6px;padding:5px 11px;cursor:pointer;font-size:12px">Close (Esc)</button></div>
  <div id="grid-cards"></div>
</div>
<div id="help-box"><b>Shortcuts</b><br/><kbd>←</kbd> <kbd>→</kbd> / <kbd>Space</kbd> Navigate · <kbd>Home</kbd>/<kbd>End</kbd> First/Last<br/><kbd>S</kbd> Speaker Notes · <kbd>G</kbd> Overview Grid · <kbd>L</kbd> Laser · <kbd>F</kbd> Fullscreen · <kbd>?</kbd> Help</div>
<div id="laser"></div>
<nav id="hud" aria-label="Slide Controls">
  <button id="b-prev" type="button" title="Previous (Left)">◀</button>
  <span id="counter">1 / 1</span>
  <button id="b-next" type="button" title="Next (Right / Space)">▶</button>
  <button id="b-notes" type="button" title="Presenter Notes (S)">Notes</button>
  <button id="b-grid" type="button" title="Slide Overview (G)">Grid</button>
  <button id="b-laser" type="button" title="Laser Pointer (L)">Laser</button>
  <button id="b-fs" type="button" title="Fullscreen (F)">Full</button>
  <button id="b-help" type="button" title="Shortcuts (?)">?</button>
</nav>
<div id="progress"></div>
"#;

const HTML_DECK_JS: &str = r#"(function(){
const D=JSON.parse(document.getElementById('kd-deck-data').textContent);
const S=D.slides||[],N=S.length;
const stage=document.getElementById('stage'),cnt=document.getElementById('counter'),prog=document.getElementById('progress');
const nextBox=document.getElementById('next-box'),notesBody=document.getElementById('notes-body'),notesTitle=document.getElementById('notes-slide-title');
const gridCards=document.getElementById('grid-cards'),laser=document.getElementById('laser'),timerEl=document.getElementById('timer');
const bNotes=document.getElementById('b-notes'),bGrid=document.getElementById('b-grid'),bLaser=document.getElementById('b-laser');
let idx=0,gridBuilt=false,tSec=0,tRun=true,tx0=null;
function scopeSvg(svg,p){
  const ids=[];
  svg.replace(/\bid="([^"]+)"/g,function(_,id){ids.push(id);return '';});
  let out=svg;
  for(const id of ids){
    const nid=p+id;
    out=out.split('id="'+id+'"').join('id="'+nid+'"').split('url(#'+id+')').join('url(#'+nid+')');
  }
  return out;
}
function fitStage(s){
  if(!s)return;
  const r=s.w/(s.h||540);
  stage.style.aspectRatio=s.w+' / '+s.h;
  const wrap=document.getElementById('stage-wrap');
  const aw=wrap.clientWidth,ah=wrap.clientHeight;
  if(aw/ah>r){stage.style.height=ah+'px';stage.style.width=(ah*r)+'px';}
  else{stage.style.width=aw+'px';stage.style.height=(aw/r)+'px';}
}
function go(n,dir){
  if(!N)return;
  const target=Math.max(0,Math.min(N-1,n));
  const s=S[target];
  idx=target;
  fitStage(s);
  const tr=s.transition||'none';
  const cls=tr==='fade'?'tr-fade':tr==='wipe'?'tr-wipe':tr==='push'?(dir<0?'tr-push-bwd':'tr-push-fwd'):'';
  stage.innerHTML='<div class="slide-layer '+cls+'">'+scopeSvg(s.svg,'st_'+idx+'_')+'</div>';
  cnt.textContent=(idx+1)+' / '+N;
  prog.style.width=(((idx+1)/N)*100).toFixed(2)+'%';
  notesTitle.textContent='Speaker Notes — '+(idx+1)+'. '+s.title;
  notesBody.textContent=s.notes&&s.notes.trim()?s.notes:'No speaker notes attached to this slide.';
  if(idx+1<N){nextBox.innerHTML=scopeSvg(S[idx+1].svg,'nx_'+(idx+1)+'_');}
  else{nextBox.innerHTML='<span>End of presentation</span>';}
  if(gridBuilt){
    Array.from(gridCards.children).forEach(function(el,i){el.classList.toggle('active',i===idx);});
  }
  if(location.hash!=='#slide='+(idx+1)){try{history.replaceState(null,'','#slide='+(idx+1));}catch(_){}}
}
function toggleNotes(){
  const on=document.body.classList.toggle('presenter');
  bNotes.classList.toggle('on',on);
  setTimeout(function(){fitStage(S[idx]);},10);
}
function buildGrid(){
  if(gridBuilt)return;
  gridBuilt=true;
  document.getElementById('grid-heading').textContent=(D.title||'Slide Overview')+' ('+N+' slides)';
  S.forEach(function(s,i){
    const c=document.createElement('div');
    c.className='g-card'+(i===idx?' active':'');
    c.innerHTML='<div class="g-thumb">'+scopeSvg(s.svg,'g'+i+'_')+'</div><div class="g-meta"><span class="g-num">'+String(i+1).padStart(2,'0')+'</span><span class="g-title"></span></div>';
    c.querySelector('.g-title').textContent=s.title;
    c.onclick=function(){toggleGrid(false);go(i,i-idx);};
    gridCards.appendChild(c);
  });
}
function toggleGrid(force){
  buildGrid();
  const on=force===undefined?document.body.classList.toggle('grid-on'):(document.body.classList.toggle('grid-on',force),force);
  bGrid.classList.toggle('on',on);
}
function toggleLaser(){
  const on=document.body.classList.toggle('laser-on');
  bLaser.classList.toggle('on',on);
}
function toggleFs(){
  if(!document.fullscreenElement){document.documentElement.requestFullscreen&&document.documentElement.requestFullscreen();}
  else{document.exitFullscreen&&document.exitFullscreen();}
}
document.getElementById('b-prev').onclick=function(){go(idx-1,-1);};
document.getElementById('b-next').onclick=function(){go(idx+1,1);};
bNotes.onclick=toggleNotes;
bGrid.onclick=function(){toggleGrid();};
document.getElementById('grid-close').onclick=function(){toggleGrid(false);};
bLaser.onclick=toggleLaser;
document.getElementById('b-fs').onclick=toggleFs;
document.getElementById('b-help').onclick=function(){document.body.classList.toggle('help-on');};
document.getElementById('t-toggle').onclick=function(){tRun=!tRun;this.textContent=tRun?'Pause':'Resume';};
document.getElementById('t-reset').onclick=function(){tSec=0;timerEl.textContent='00:00';};
setInterval(function(){
  if(!tRun||!document.body.classList.contains('presenter'))return;
  tSec++;
  timerEl.textContent=String(Math.floor(tSec/60)).padStart(2,'0')+':'+String(tSec%60).padStart(2,'0');
},1000);
window.addEventListener('mousemove',function(e){
  if(!document.body.classList.contains('laser-on'))return;
  laser.style.left=e.clientX+'px';laser.style.top=e.clientY+'px';
});
window.addEventListener('resize',function(){fitStage(S[idx]);});
window.addEventListener('touchstart',function(e){if(e.touches.length===1)tx0=e.touches[0].clientX;},{passive:true});
window.addEventListener('touchend',function(e){
  if(tx0===null||!e.changedTouches.length)return;
  const dx=e.changedTouches[0].clientX-tx0;tx0=null;
  if(Math.abs(dx)>42)go(idx+(dx<0?1:-1),dx<0?1:-1);
},{passive:true});
window.addEventListener('keydown',function(e){
  if(e.metaKey||e.ctrlKey||e.altKey)return;
  const k=e.key;
  if(k==='ArrowRight'||k===' '||k==='PageDown'||k==='Enter'){e.preventDefault();go(idx+1,1);}
  else if(k==='ArrowLeft'||k==='PageUp'||k==='Backspace'){e.preventDefault();go(idx-1,-1);}
  else if(k==='Home'){e.preventDefault();go(0,-1);}
  else if(k==='End'){e.preventDefault();go(N-1,1);}
  else if(k==='s'||k==='S'){e.preventDefault();toggleNotes();}
  else if(k==='g'||k==='G'){e.preventDefault();toggleGrid();}
  else if(k==='f'||k==='F'){e.preventDefault();toggleFs();}
  else if(k==='l'||k==='L'){e.preventDefault();toggleLaser();}
  else if(k==='r'||k==='R'){tSec=0;timerEl.textContent='00:00';}
  else if(k==='?'){document.body.classList.toggle('help-on');}
  else if(k==='Escape'){toggleGrid(false);document.body.classList.remove('help-on','laser-on');bLaser.classList.remove('on');}
});
const m=location.hash.match(/slide=(\d+)/);
go(m?parseInt(m[1],10)-1:0,1);
})();"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Color;
    use crate::geom::{Edges, Rect, Size};
    use crate::scene::{DocKind, DrawCmd, Fill, FontFamily, PageScene, SceneTheme, SlideTransition};

    #[test]
    fn renders_standalone_interactive_html5_deck_with_notes_transitions_and_safe_escaping() {
        let scene = Scene {
            title: "Q4 Keynote <Script> & Co.".to_string(),
            subtitle: String::new(),
            author: "KernDeck Lab".to_string(),
            subject: String::new(),
            keywords: String::new(),
            kind: DocKind::Deck,
            theme_name: "keynote-dark".to_string(),
            theme: SceneTheme {
                name: "keynote-dark".to_string(),
                dk1: Color::rgb(15, 23, 42),
                lt1: Color::WHITE,
                dk2: Color::rgb(30, 41, 59),
                lt2: Color::rgb(241, 245, 249),
                accents: [
                    Color::rgb(56, 189, 248),
                    Color::rgb(16, 185, 129),
                    Color::rgb(245, 158, 11),
                    Color::rgb(99, 102, 241),
                    Color::rgb(236, 72, 153),
                    Color::rgb(20, 184, 166),
                ],
                hlink: Color::rgb(56, 189, 248),
                heading_family: FontFamily::Sans,
                body_family: FontFamily::Sans,
            },
            pages: vec![
                PageScene {
                    index: 0,
                    title: "Opening".to_string(),
                    size: Size::new(960.0, 540.0),
                    margin: Edges::uniform(36.0),
                    background: Fill::Solid(Color::rgb(11, 17, 32)),
                    bg_base_color: Color::rgb(11, 17, 32),
                    commands: vec![DrawCmd::Rect {
                        rect: Rect::new(40.0, 40.0, 200.0, 80.0),
                        radius: 8.0,
                        fill: Some(Fill::Solid(Color::rgb(56, 189, 248))),
                        stroke: None,
                        shadow: None,
                    }],
                    boxes: Vec::new(),
                    annotations: Vec::new(),
                    charts: Vec::new(),
                    notes: Some("Say hello! Avoid </script> injection cleanly.".to_string()),
                    transition: SlideTransition::Fade,
                },
                PageScene {
                    index: 1,
                    title: "Architecture".to_string(),
                    size: Size::new(960.0, 540.0),
                    margin: Edges::uniform(36.0),
                    background: Fill::Solid(Color::rgb(11, 17, 32)),
                    bg_base_color: Color::rgb(11, 17, 32),
                    commands: Vec::new(),
                    boxes: Vec::new(),
                    annotations: Vec::new(),
                    charts: Vec::new(),
                    notes: Some("Highlight sub-1MB footprint.".to_string()),
                    transition: SlideTransition::Wipe,
                },
            ],
        };

        let html = render_scene_html(&scene);
        assert!(html.starts_with("<!DOCTYPE html>"));
        assert!(html.contains("<title>Q4 Keynote &lt;Script&gt; &amp; Co.</title>"));
        assert!(html.contains(r#"data-kerndeck-slides="2""#));
        assert!(html.contains(r#""transition":"fade""#));
        assert!(html.contains(r#""transition":"wipe""#));
        assert!(html.contains("Highlight sub-1MB footprint."));
        // Ensure embedded `</script>` inside notes was safely escaped as `<\/script>`
        assert!(html.contains(r#"<\/script>"#));
        assert_eq!(html.matches("</script>").count(), 2);
        // Verify interactive player features exist
        for feature in ["toggleNotes", "toggleGrid", "toggleLaser", "toggleFs", "ArrowRight", "tr-wipe"] {
            assert!(html.contains(feature), "missing player feature: {feature}");
        }
    }
}
