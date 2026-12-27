//! ECMA-376 / ISO 29500 PresentationML & DrawingML serializer for editable `.pptx` decks.

use crate::charts_xml::{build_chart_rels_xml, build_chart_xml};
use crate::xlsx::build_chart_xlsx;
use crate::zip::ZipWriter;
use kerndeck_core::compress::crc32;
use kerndeck_core::geom::pt_to_emu;
use kerndeck_core::xml::escape_xml;
use kerndeck_core::{
    Color, DrawCmd, Fill, FontFamily, Gradient, ImageCmd, ImageFormat, NativeChart, PageScene,
    PathOp, Point, Scene, SceneTheme, Shadow, ShapeKind, SlideTransition, Stroke, TableCmd,
    TextAlign, TextBoxCmd, TextStyle, compute_image_fit,
};
use std::collections::BTreeMap;
use std::fmt::Write as _;

const XML_DECL: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;

/// Options controlling PPTX compilation behavior.
#[derive(Debug, Clone, Copy, Default)]
pub struct PptxOptions {
    /// Emit native editable DrawingML `<c:chartSpace>` parts (`ppt/charts/chartN.xml`)
    /// for Bar, HBar, Stacked, Line, Area, Pie, and Donut charts instead of vector shapes.
    pub native_charts: bool,
}

/// Registry of native DrawingML chart parts (`ppt/charts/chartN.xml`) + embedded Excel `.xlsx` workbooks.
struct ChartRegistry {
    files: Vec<(String, String, String, String, Vec<u8>)>, // (chart_fname, chart_xml, rels_xml, xlsx_fname, xlsx_bytes)
}

impl ChartRegistry {
    fn new() -> Self {
        Self { files: Vec::new() }
    }

    fn register(&mut self, chart: &NativeChart) -> String {
        let idx = self.files.len() + 1;
        let filename = format!("chart{idx}.xml");
        let xlsx_fname = format!("Microsoft_Excel_Worksheet{idx}.xlsx");
        let xml = build_chart_xml(chart);
        let rels_xml = build_chart_rels_xml(&xlsx_fname);
        let xlsx_bytes = build_chart_xlsx(chart);
        self.files
            .push((filename.clone(), xml, rels_xml, xlsx_fname, xlsx_bytes));
        filename
    }
}

/// Deduplicated media registry (`ppt/media/imageN.{png|jpg}`) shared across all slides.
struct MediaRegistry {
    by_key: BTreeMap<(u64, u32), String>,
    files: Vec<(String, Vec<u8>)>,
    has_png: bool,
    has_jpg: bool,
}

impl MediaRegistry {
    fn new() -> Self {
        Self {
            by_key: BTreeMap::new(),
            files: Vec::new(),
            has_png: false,
            has_jpg: false,
        }
    }

    fn register(&mut self, fmt: ImageFormat, bytes: &[u8]) -> String {
        let key = (bytes.len() as u64, crc32(bytes));
        if let Some(existing) = self.by_key.get(&key) {
            return existing.clone();
        }
        let idx = self.files.len() + 1;
        let filename = format!("image{idx}.{}", fmt.ext());
        match fmt {
            ImageFormat::Png => self.has_png = true,
            ImageFormat::Jpeg => self.has_jpg = true,
        }
        self.by_key.insert(key, filename.clone());
        self.files.push((filename.clone(), bytes.to_vec()));
        filename
    }
}

/// Compile a unified `Scene` into an editable, spec-compliant `.pptx` byte buffer.
pub fn compile_pptx(scene: &Scene) -> Result<Vec<u8>, String> {
    compile_pptx_with_options(scene, &PptxOptions::default())
}

/// Compile a unified `Scene` into `.pptx` with explicit options (e.g. `--native-charts`).
pub fn compile_pptx_with_options(scene: &Scene, opts: &PptxOptions) -> Result<Vec<u8>, String> {
    let mut zip = ZipWriter::new();
    let slide_count = scene.pages.len().max(1);
    let page_size = scene
        .pages
        .first()
        .map_or(kerndeck_core::Size::new(960.0, 540.0), |p| p.size);

    let has_notes: Vec<bool> = scene
        .pages
        .iter()
        .map(|p| p.notes.as_ref().is_some_and(|n| !n.trim().is_empty()))
        .collect();

    let mut media = MediaRegistry::new();
    let mut charts = ChartRegistry::new();

    // Pre-build slides first so MediaRegistry and ChartRegistry know all embedded parts.
    let mut built_slides: Vec<(String, String)> = Vec::with_capacity(slide_count);
    if scene.pages.is_empty() {
        let empty = PageScene {
            index: 0,
            title: scene.title.clone(),
            size: page_size,
            margin: kerndeck_core::Edges::uniform(36.0),
            background: Fill::Solid(Color::WHITE),
            bg_base_color: Color::WHITE,
            commands: Vec::new(),
            boxes: Vec::new(),
            annotations: Vec::new(),
            charts: Vec::new(),
            notes: None,
            transition: SlideTransition::None,
        };
        let (xml, rels) = build_slide_xml(&empty, false, 1, &mut media, &mut charts, opts);
        built_slides.push((xml, rels));
    } else {
        for (idx, page) in scene.pages.iter().enumerate() {
            let n = idx + 1;
            let notes_present = has_notes.get(idx).copied().unwrap_or(false);
            let (xml, rels) = build_slide_xml(page, notes_present, n, &mut media, &mut charts, opts);
            built_slides.push((xml, rels));
        }
    }

    zip.add_file(
        "[Content_Types].xml",
        build_content_types(
            slide_count,
            &has_notes,
            media.has_png,
            media.has_jpg,
            charts.files.len(),
        )
        .as_bytes(),
    );
    zip.add_file("_rels/.rels", ROOT_RELS.as_bytes());
    zip.add_file(
        "docProps/core.xml",
        build_core_props(&scene.title, &scene.author, &scene.subject, &scene.keywords).as_bytes(),
    );
    zip.add_file(
        "docProps/app.xml",
        build_app_props(slide_count).as_bytes(),
    );
    zip.add_file("ppt/presProps.xml", PRES_PROPS.as_bytes());
    zip.add_file("ppt/viewProps.xml", VIEW_PROPS.as_bytes());
    zip.add_file("ppt/tableStyles.xml", TABLE_STYLES.as_bytes());
    zip.add_file(
        "ppt/theme/theme1.xml",
        build_theme_xml(&scene.theme).as_bytes(),
    );
    zip.add_file("ppt/slideMasters/slideMaster1.xml", SLIDE_MASTER_XML.as_bytes());
    zip.add_file(
        "ppt/slideMasters/_rels/slideMaster1.xml.rels",
        SLIDE_MASTER_RELS.as_bytes(),
    );
    zip.add_file("ppt/slideLayouts/slideLayout1.xml", SLIDE_LAYOUT_XML.as_bytes());
    zip.add_file(
        "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
        SLIDE_LAYOUT_RELS.as_bytes(),
    );
    zip.add_file(
        "ppt/presentation.xml",
        build_presentation_xml(slide_count, page_size).as_bytes(),
    );
    zip.add_file(
        "ppt/_rels/presentation.xml.rels",
        build_presentation_rels(slide_count).as_bytes(),
    );

    for (fname, data) in &media.files {
        zip.add_file(&format!("ppt/media/{fname}"), data);
    }
    for (fname, xml, rels_xml, xlsx_fname, xlsx_bytes) in &charts.files {
        zip.add_file(&format!("ppt/charts/{fname}"), xml.as_bytes());
        zip.add_file(&format!("ppt/charts/_rels/{fname}.rels"), rels_xml.as_bytes());
        zip.add_file(&format!("ppt/embeddings/{xlsx_fname}"), xlsx_bytes);
    }

    for (idx, (slide_xml, slide_rels)) in built_slides.into_iter().enumerate() {
        let n = idx + 1;
        zip.add_file(&format!("ppt/slides/slide{n}.xml"), slide_xml.as_bytes());
        zip.add_file(
            &format!("ppt/slides/_rels/slide{n}.xml.rels"),
            slide_rels.as_bytes(),
        );
        if let Some(page) = scene.pages.get(idx)
            && has_notes.get(idx).copied().unwrap_or(false)
            && let Some(notes_text) = &page.notes
        {
            zip.add_file(
                &format!("ppt/notesSlides/notesSlide{n}.xml"),
                build_notes_slide_xml(notes_text).as_bytes(),
            );
            zip.add_file(
                &format!("ppt/notesSlides/_rels/notesSlide{n}.xml.rels"),
                build_notes_rels(n).as_bytes(),
            );
        }
    }

    Ok(zip.finish())
}

fn build_content_types(
    slides: usize,
    has_notes: &[bool],
    has_png: bool,
    has_jpg: bool,
    chart_count: usize,
) -> String {
    let mut s = format!(
        r#"{XML_DECL}
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
"#
    );
    if has_png {
        s.push_str(r#"  <Default Extension="png" ContentType="image/png"/>"#);
        s.push('\n');
    }
    if has_jpg {
        s.push_str(r#"  <Default Extension="jpg" ContentType="image/jpeg"/>"#);
        s.push('\n');
    }
    if chart_count > 0 {
        s.push_str(r#"  <Default Extension="xlsx" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"/>"#);
        s.push('\n');
    }
    s.push_str(
        r#"  <Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/>
  <Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml"/>
  <Override PartName="/ppt/slideLayouts/slideLayout1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml"/>
  <Override PartName="/ppt/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/>
  <Override PartName="/ppt/presProps.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presProps+xml"/>
  <Override PartName="/ppt/viewProps.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.viewProps+xml"/>
  <Override PartName="/ppt/tableStyles.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.tableStyles+xml"/>
  <Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/>
  <Override PartName="/docProps/app.xml" ContentType="application/vnd.openxmlformats-officedocument.extended-properties+xml"/>
"#,
    );
    for n in 1..=slides {
        let _ = writeln!(
            s,
            r#"  <Override PartName="/ppt/slides/slide{n}.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/>"#
        );
        if has_notes.get(n - 1).copied().unwrap_or(false) {
            let _ = writeln!(
                s,
                r#"  <Override PartName="/ppt/notesSlides/notesSlide{n}.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.notesSlide+xml"/>"#
            );
        }
    }
    for c in 1..=chart_count {
        let _ = writeln!(
            s,
            r#"  <Override PartName="/ppt/charts/chart{c}.xml" ContentType="application/vnd.openxmlformats-officedocument.drawingml.chart+xml"/>"#
        );
    }
    s.push_str("</Types>");
    s
}

const ROOT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="ppt/presentation.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/>
  <Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties" Target="docProps/app.xml"/>
</Relationships>"#;

fn build_core_props(title: &str, author: &str, subject: &str, keywords: &str) -> String {
    format!(
        r#"{XML_DECL}
<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
  <dc:title>{}</dc:title>
  <dc:subject>{}</dc:subject>
  <dc:creator>{}</dc:creator>
  <cp:keywords>{}</cp:keywords>
  <cp:lastModifiedBy>KernDeck</cp:lastModifiedBy>
</cp:coreProperties>"#,
        escape_xml(title),
        escape_xml(subject),
        escape_xml(author),
        escape_xml(keywords),
    )
}

fn build_app_props(slides: usize) -> String {
    format!(
        r#"{XML_DECL}
<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties">
  <Application>KernDeck Pure-Rust Engine</Application>
  <Slides>{slides}</Slides>
  <PresentationFormat>On-screen Show (16:9)</PresentationFormat>
</Properties>"#
    )
}

fn build_presentation_xml(slides: usize, size: kerndeck_core::Size) -> String {
    let cx = pt_to_emu(size.w);
    let cy = pt_to_emu(size.h);
    let mut s = format!(
        r#"{XML_DECL}
<p:presentation xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" saveSubsetFonts="1">
  <p:sldMasterIdLst>
    <p:sldMasterId id="2147483648" r:id="rId1"/>
  </p:sldMasterIdLst>
  <p:sldIdLst>
"#
    );
    for n in 1..=slides {
        let sld_id = 255 + n;
        let rid = n + 4; // rId1=master, rId2=presProps, rId3=viewProps, rId4=tableStyles
        let _ = writeln!(s, r#"    <p:sldId id="{sld_id}" r:id="rId{rid}"/>"#);
    }
    let _ = write!(
        s,
        r#"  </p:sldIdLst>
  <p:sldSz cx="{cx}" cy="{cy}"/>
  <p:notesSz cx="6858000" cy="9144000"/>
</p:presentation>"#
    );
    s
}

fn build_presentation_rels(slides: usize) -> String {
    let mut s = format!(
        r#"{XML_DECL}
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="slideMasters/slideMaster1.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/presProps" Target="presProps.xml"/>
  <Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/viewProps" Target="viewProps.xml"/>
  <Relationship Id="rId4" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/tableStyles" Target="tableStyles.xml"/>
"#
    );
    for n in 1..=slides {
        let rid = n + 4;
        let _ = writeln!(
            s,
            r#"  <Relationship Id="rId{rid}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide{n}.xml"/>"#
        );
    }
    s.push_str("</Relationships>");
    s
}

fn build_slide_rels(
    has_notes: bool,
    n: usize,
    media_rels: &[(String, String)],
    chart_rels: &[(String, String)],
    link_rels: &[(String, String)],
) -> String {
    let mut s = format!(
        r#"{XML_DECL}
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>
"#
    );
    if has_notes {
        let _ = writeln!(
            s,
            r#"  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesSlide" Target="../notesSlides/notesSlide{n}.xml"/>"#
        );
    }
    for (rid, fname) in media_rels {
        let _ = writeln!(
            s,
            r#"  <Relationship Id="{rid}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/{fname}"/>"#
        );
    }
    for (rid, fname) in chart_rels {
        let _ = writeln!(
            s,
            r#"  <Relationship Id="{rid}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart" Target="../charts/{fname}"/>"#
        );
    }
    for (rid, uri) in link_rels {
        let _ = writeln!(
            s,
            r#"  <Relationship Id="{rid}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="{}" TargetMode="External"/>"#,
            escape_xml(uri)
        );
    }
    s.push_str("</Relationships>");
    s
}

fn build_notes_rels(n: usize) -> String {
    format!(
        r#"{XML_DECL}
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="../slides/slide{n}.xml"/>
</Relationships>"#
    )
}

fn build_notes_slide_xml(notes: &str) -> String {
    format!(
        r#"{XML_DECL}
<p:notes xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
  <p:cSld>
    <p:spTree>
      <p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>
      <p:grpSpPr/>
      <p:sp>
        <p:nvSpPr><p:cNvPr id="2" name="Notes"/><p:cNvSpPr txBox="1"/><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr>
        <p:spPr/>
        <p:txBody>
          <a:bodyPr/>
          <a:lstStyle/>
          <a:p><a:r><a:rPr lang="en-US" sz="1200"/><a:t>{}</a:t></a:r></a:p>
        </p:txBody>
      </p:sp>
    </p:spTree>
  </p:cSld>
</p:notes>"#,
        escape_xml(notes)
    )
}

const PRES_PROPS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:presentationPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"/>"#;

const VIEW_PROPS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:viewPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
  <p:normalViewPr><p:restoredLeft sz="15620"/><p:restoredTop sz="94660"/></p:normalViewPr>
</p:viewPr>"#;

const TABLE_STYLES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<a:tblStyleLst xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" def="{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}"/>"#;

const SLIDE_MASTER_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="../theme/theme1.xml"/>
</Relationships>"#;

const SLIDE_LAYOUT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="../slideMasters/slideMaster1.xml"/>
</Relationships>"#;

const SLIDE_MASTER_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldMaster xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
  <p:cSld>
    <p:bg><p:bgRef idx="1001"><a:schemeClr val="bg1"/></p:bgRef></p:bg>
    <p:spTree>
      <p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>
      <p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>
    </p:spTree>
  </p:cSld>
  <p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>
  <p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst>
</p:sldMaster>"#;

const SLIDE_LAYOUT_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldLayout xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" type="blank" preserve="1">
  <p:cSld name="Blank">
    <p:spTree>
      <p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>
      <p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>
    </p:spTree>
  </p:cSld>
  <p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>
</p:sldLayout>"#;

fn build_theme_xml(t: &SceneTheme) -> String {
    let (maj_lat, maj_ea) = match t.heading_family {
        FontFamily::Serif => ("Georgia", "Songti SC"),
        FontFamily::Mono => ("Menlo", "PingFang SC"),
        FontFamily::Sans => ("Helvetica Neue", "PingFang SC"),
    };
    let (min_lat, min_ea) = match t.body_family {
        FontFamily::Serif => ("Georgia", "Songti SC"),
        FontFamily::Mono => ("Menlo", "PingFang SC"),
        FontFamily::Sans => ("Helvetica Neue", "PingFang SC"),
    };
    let fol = t.hlink.lerp(t.dk1, 0.25);
    format!(
        r#"{XML_DECL}
<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="{}">
  <a:themeElements>
    <a:clrScheme name="{}">
      <a:dk1><a:srgbClr val="{}"/></a:dk1>
      <a:lt1><a:srgbClr val="{}"/></a:lt1>
      <a:dk2><a:srgbClr val="{}"/></a:dk2>
      <a:lt2><a:srgbClr val="{}"/></a:lt2>
      <a:accent1><a:srgbClr val="{}"/></a:accent1>
      <a:accent2><a:srgbClr val="{}"/></a:accent2>
      <a:accent3><a:srgbClr val="{}"/></a:accent3>
      <a:accent4><a:srgbClr val="{}"/></a:accent4>
      <a:accent5><a:srgbClr val="{}"/></a:accent5>
      <a:accent6><a:srgbClr val="{}"/></a:accent6>
      <a:hlink><a:srgbClr val="{}"/></a:hlink>
      <a:folHlink><a:srgbClr val="{}"/></a:folHlink>
    </a:clrScheme>
    <a:fontScheme name="KernDeck">
      <a:majorFont>
        <a:latin typeface="{maj_lat}"/>
        <a:ea typeface="{maj_ea}"/>
        <a:cs typeface="{maj_lat}"/>
      </a:majorFont>
      <a:minorFont>
        <a:latin typeface="{min_lat}"/>
        <a:ea typeface="{min_ea}"/>
        <a:cs typeface="{min_lat}"/>
      </a:minorFont>
    </a:fontScheme>
    <a:fmtScheme name="KernDeck">
      <a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:fillStyleLst>
      <a:lnStyleLst><a:ln w="9525"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="19050"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="28575"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln></a:lnStyleLst>
      <a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst>
      <a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:bgFillStyleLst>
    </a:fmtScheme>
  </a:themeElements>
</a:theme>"#,
        escape_xml(&t.name),
        escape_xml(&t.name),
        t.dk1.to_hex_rgb(),
        t.lt1.to_hex_rgb(),
        t.dk2.to_hex_rgb(),
        t.lt2.to_hex_rgb(),
        t.accents[0].to_hex_rgb(),
        t.accents[1].to_hex_rgb(),
        t.accents[2].to_hex_rgb(),
        t.accents[3].to_hex_rgb(),
        t.accents[4].to_hex_rgb(),
        t.accents[5].to_hex_rgb(),
        t.hlink.to_hex_rgb(),
        fol.to_hex_rgb(),
    )
}

fn xml_color_tag(c: Color) -> String {
    let hex = c.to_hex_rgb();
    if c.a == 255 {
        format!(r#"<a:srgbClr val="{hex}"/>"#)
    } else {
        let alpha_val = ((c.a as f64 / 255.0) * 100_000.0).round() as i64;
        format!(r#"<a:srgbClr val="{hex}"><a:alpha val="{alpha_val}"/></a:srgbClr>"#)
    }
}

fn xml_fill(fill: Option<&Fill>) -> String {
    match fill {
        None => "<a:noFill/>".to_string(),
        Some(Fill::Solid(c)) => format!("<a:solidFill>{}</a:solidFill>", xml_color_tag(*c)),
        Some(Fill::Gradient(Gradient::Linear { x0, y0, x1, y1, stops })) => {
            let mut ang_deg = (y1 - y0).atan2(x1 - x0).to_degrees();
            if ang_deg < 0.0 {
                ang_deg += 360.0;
            }
            let ang = (ang_deg * 60_000.0).round() as i64;
            let mut s = String::from("<a:gradFill><a:gsLst>");
            for &(pos, col) in stops {
                let p = (pos.clamp(0.0, 1.0) * 100_000.0).round() as i64;
                let _ = write!(s, r#"<a:gs pos="{p}">{}</a:gs>"#, xml_color_tag(col));
            }
            let _ = write!(s, r#"</a:gsLst><a:lin ang="{ang}" scaled="1"/></a:gradFill>"#);
            s
        }
        Some(Fill::Gradient(Gradient::Radial { stops, .. })) => {
            let mut s = String::from("<a:gradFill><a:gsLst>");
            for &(pos, col) in stops {
                let p = (pos.clamp(0.0, 1.0) * 100_000.0).round() as i64;
                let _ = write!(s, r#"<a:gs pos="{p}">{}</a:gs>"#, xml_color_tag(col));
            }
            s.push_str(r#"</a:gsLst><a:path path="circle"><a:fillToRect l="50000" t="50000" r="50000" b="50000"/></a:path></a:gradFill>"#);
            s
        }
    }
}

fn xml_stroke(stroke: Option<&Stroke>) -> String {
    match stroke {
        None => "<a:ln><a:noFill/></a:ln>".to_string(),
        Some(st) => {
            let w = pt_to_emu(st.width).max(6350);
            let dash = if st.dash.is_some() {
                r#"<a:prstDash val="dash"/>"#
            } else {
                r#"<a:prstDash val="solid"/>"#
            };
            format!(
                r#"<a:ln w="{w}"><a:solidFill>{}</a:solidFill>{dash}</a:ln>"#,
                xml_color_tag(st.color)
            )
        }
    }
}

fn xml_shadow(shadow: Option<Shadow>) -> String {
    match shadow {
        None => String::new(),
        Some(sh) => {
            let blur = pt_to_emu(sh.blur.max(1.0));
            let dist = pt_to_emu(sh.dx.hypot(sh.dy));
            let mut deg = sh.dy.atan2(sh.dx).to_degrees();
            if deg < 0.0 {
                deg += 360.0;
            }
            let dir = (deg * 60_000.0).round() as i64;
            format!(
                r#"<a:effectLst><a:outerShdw blurRad="{blur}" dist="{dist}" dir="{dir}" algn="ctr" rotWithShape="0">{}</a:outerShdw></a:effectLst>"#,
                xml_color_tag(sh.color)
            )
        }
    }
}

fn latin_typeface(f: FontFamily) -> &'static str {
    match f {
        FontFamily::Sans => "Helvetica Neue",
        FontFamily::Serif => "Georgia",
        FontFamily::Mono => "Menlo",
    }
}

fn ea_typeface(f: FontFamily) -> &'static str {
    match f {
        FontFamily::Serif => "Songti SC",
        FontFamily::Sans | FontFamily::Mono => "PingFang SC",
    }
}

fn xml_run_props(style: &TextStyle) -> String {
    let sz = (style.size_pt * 100.0).round().clamp(500.0, 20_000.0) as i64;
    let b = i32::from(style.weight.is_bold());
    let i = i32::from(style.italic);
    let spc = if style.letter_spacing.abs() > 0.05 {
        format!(r#" spc="{}""#, (style.letter_spacing * 100.0).round() as i64)
    } else {
        String::new()
    };
    format!(
        r#"<a:rPr lang="en-US" altLang="zh-CN" sz="{sz}" b="{b}" i="{i}"{spc} dirty="0"><a:solidFill>{}</a:solidFill><a:latin typeface="{}"/><a:ea typeface="{}"/><a:cs typeface="{}"/></a:rPr>"#,
        xml_color_tag(style.color),
        latin_typeface(style.family),
        ea_typeface(style.family),
        latin_typeface(style.family),
    )
}

fn build_slide_xml(
    page: &PageScene,
    has_notes: bool,
    slide_num: usize,
    media: &mut MediaRegistry,
    charts: &mut ChartRegistry,
    opts: &PptxOptions,
) -> (String, String) {
    let mut s = format!(
        r#"{XML_DECL}
<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
  <p:cSld>
    <p:bg><p:bgPr>{}<a:effectLst/></p:bgPr></p:bg>
    <p:spTree>
      <p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>
      <p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>
"#,
        xml_fill(Some(&page.background))
    );

    let mut next_id = 2u32;
    let mut next_rid = if has_notes { 3u32 } else { 2u32 };
    let mut media_rels: Vec<(String, String)> = Vec::new();
    let mut chart_rels: Vec<(String, String)> = Vec::new();
    let mut link_rels: Vec<(String, String)> = Vec::new();
    let slide_cx = pt_to_emu(page.size.w);
    let slide_cy = pt_to_emu(page.size.h);
    let mut group_depth = 0usize;
    let mut skip_group_depth = 0usize;

    let native_chart_map: BTreeMap<&str, &NativeChart> = if opts.native_charts {
        page.charts
            .iter()
            .map(|c| (c.group_id.as_str(), c))
            .collect()
    } else {
        BTreeMap::new()
    };

    for cmd in &page.commands {
        if skip_group_depth > 0 {
            match cmd {
                DrawCmd::GroupStart { .. } => skip_group_depth += 1,
                DrawCmd::GroupEnd => skip_group_depth -= 1,
                _ => {}
            }
            continue;
        }
        match cmd {
            DrawCmd::GroupStart { id: grp_key, label } => {
                if let Some(chart) = native_chart_map.get(grp_key.as_str()) {
                    let frame_id = next_id;
                    next_id += 1;
                    let fname = charts.register(chart);
                    let rid = format!("rId{next_rid}");
                    next_rid += 1;
                    chart_rels.push((rid.clone(), fname));
                    emit_chart_frame(&mut s, frame_id, &rid, chart);
                    skip_group_depth = 1;
                    continue;
                }
                let id = next_id;
                next_id += 1;
                group_depth += 1;
                let _ = writeln!(
                    s,
                    r#"      <p:grpSp><p:nvGrpSpPr><p:cNvPr id="{id}" name="{}"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{slide_cx}" cy="{slide_cy}"/><a:chOff x="0" y="0"/><a:chExt cx="{slide_cx}" cy="{slide_cy}"/></a:xfrm></p:grpSpPr>"#,
                    escape_xml(label)
                );
            }
            DrawCmd::GroupEnd => {
                if group_depth > 0 {
                    group_depth -= 1;
                    s.push_str("      </p:grpSp>\n");
                }
            }
            DrawCmd::Rect { rect, radius, fill, stroke, shadow } => {
                if rect.w <= 0.1 || rect.h <= 0.1 {
                    continue;
                }
                let id = next_id;
                next_id += 1;
                let x = pt_to_emu(rect.x);
                let y = pt_to_emu(rect.y);
                let cx = pt_to_emu(rect.w).max(1);
                let cy = pt_to_emu(rect.h).max(1);
                let geom = if *radius > 0.25 {
                    let min_dim = rect.w.min(rect.h).max(1.0);
                    let adj = ((*radius / min_dim).clamp(0.0, 0.5) * 100_000.0).round() as i64;
                    format!(
                        r#"<a:prstGeom prst="roundRect"><a:avLst><a:gd name="adj" fmla="val {adj}"/></a:avLst></a:prstGeom>"#
                    )
                } else {
                    r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#.to_string()
                };
                let _ = writeln!(
                    s,
                    r#"      <p:sp><p:nvSpPr><p:cNvPr id="{id}" name="Rect {id}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm>{geom}{}{}{}</p:spPr></p:sp>"#,
                    xml_fill(fill.as_ref()),
                    xml_stroke(stroke.as_ref()),
                    xml_shadow(*shadow),
                );
            }
            DrawCmd::Shape { rect, kind, fill, stroke, shadow } => {
                if rect.w <= 0.1 || rect.h <= 0.1 {
                    continue;
                }
                let id = next_id;
                next_id += 1;
                let x = pt_to_emu(rect.x);
                let y = pt_to_emu(rect.y);
                let cx = pt_to_emu(rect.w).max(1);
                let cy = pt_to_emu(rect.h).max(1);
                let (prst, label) = match kind {
                    ShapeKind::Diamond => ("diamond", "Diamond"),
                    ShapeKind::Cylinder => ("can", "Database"),
                };
                let _ = writeln!(
                    s,
                    r#"      <p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{label} {id}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="{prst}"><a:avLst/></a:prstGeom>{}{}{}</p:spPr></p:sp>"#,
                    xml_fill(fill.as_ref()),
                    xml_stroke(stroke.as_ref()),
                    xml_shadow(*shadow),
                );
            }
            DrawCmd::Circle { cx, cy, r, fill, stroke, shadow } => {
                if *r <= 0.1 {
                    continue;
                }
                let id = next_id;
                next_id += 1;
                let x = pt_to_emu(cx - r);
                let y = pt_to_emu(cy - r);
                let d = pt_to_emu(r * 2.0).max(1);
                let _ = writeln!(
                    s,
                    r#"      <p:sp><p:nvSpPr><p:cNvPr id="{id}" name="Circle {id}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{d}" cy="{d}"/></a:xfrm><a:prstGeom prst="ellipse"><a:avLst/></a:prstGeom>{}{}{}</p:spPr></p:sp>"#,
                    xml_fill(fill.as_ref()),
                    xml_stroke(stroke.as_ref()),
                    xml_shadow(*shadow),
                );
            }
            DrawCmd::Line { x1, y1, x2, y2, stroke } => {
                let id = next_id;
                next_id += 1;
                let min_x = x1.min(*x2);
                let min_y = y1.min(*y2);
                let w = (x2 - x1).abs();
                let h = (y2 - y1).abs();
                let flip_h = if x2 < x1 { r#" flipH="1""# } else { "" };
                let flip_v = if y2 < y1 { r#" flipV="1""# } else { "" };
                let _ = writeln!(
                    s,
                    r#"      <p:cxnSp><p:nvCxnSpPr><p:cNvPr id="{id}" name="Line {id}"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr><a:xfrm{flip_h}{flip_v}><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm><a:prstGeom prst="line"><a:avLst/></a:prstGeom>{}</p:spPr></p:cxnSp>"#,
                    pt_to_emu(min_x),
                    pt_to_emu(min_y),
                    pt_to_emu(w),
                    pt_to_emu(h),
                    xml_stroke(Some(stroke)),
                );
            }
            DrawCmd::Polyline { points, stroke, fill, closed } => {
                if points.len() < 2 {
                    continue;
                }
                let id = next_id;
                next_id += 1;
                emit_custom_polygon(
                    &mut s,
                    id,
                    "Polyline",
                    points,
                    fill.as_ref(),
                    stroke.as_ref(),
                    *closed || fill.is_some(),
                );
            }
            DrawCmd::ArcWedge { cx, cy, r_outer, r_inner, start_rad, end_rad, fill, stroke } => {
                let id = next_id;
                next_id += 1;
                let pts = sample_arc_wedge(*cx, *cy, *r_outer, *r_inner, *start_rad, *end_rad);
                emit_custom_polygon(&mut s, id, "Wedge", &pts, Some(fill), stroke.as_ref(), true);
            }
            DrawCmd::Path { ops, fill, stroke } => {
                let pts = flatten_ops_simple(ops);
                if pts.len() >= 2 {
                    let id = next_id;
                    next_id += 1;
                    emit_custom_polygon(&mut s, id, "Path", &pts, fill.as_ref(), stroke.as_ref(), fill.is_some());
                }
            }
            DrawCmd::TextBox(tb) => {
                let id = next_id;
                next_id += 1;
                let link_rid = tb.link_uri.as_ref().map(|uri| {
                    let rid = format!("rId{next_rid}");
                    next_rid += 1;
                    link_rels.push((rid.clone(), uri.clone()));
                    rid
                });
                emit_text_box(&mut s, id, tb, link_rid.as_deref());
            }
            DrawCmd::Table(tbl) => {
                let id = next_id;
                next_id += 1;
                emit_native_table(&mut s, id, tbl);
            }
            DrawCmd::Image(img) => {
                let id = next_id;
                next_id += 1;
                let fname = media.register(img.format, &img.bytes);
                let rid = format!("rId{next_rid}");
                next_rid += 1;
                media_rels.push((rid.clone(), fname));
                emit_picture(&mut s, id, &rid, img);
            }
            DrawCmd::PushClip(_) | DrawCmd::PopClip => {}
        }
    }
    while group_depth > 0 {
        group_depth -= 1;
        s.push_str("      </p:grpSp>\n");
    }

    let transition_xml = match page.transition {
        SlideTransition::None => "",
        SlideTransition::Fade => "\n  <p:transition spd=\"med\"><p:fade/></p:transition>",
        SlideTransition::Push => "\n  <p:transition spd=\"med\"><p:push dir=\"l\"/></p:transition>",
        SlideTransition::Wipe => "\n  <p:transition spd=\"med\"><p:wipe dir=\"l\"/></p:transition>",
    };
    let _ = write!(
        s,
        r#"    </p:spTree>
  </p:cSld>
  <p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{transition_xml}
</p:sld>"#
    );
    let rels = build_slide_rels(has_notes, slide_num, &media_rels, &chart_rels, &link_rels);
    (s, rels)
}

fn emit_chart_frame(out: &mut String, id: u32, rid: &str, chart: &NativeChart) {
    let x = pt_to_emu(chart.rect.x);
    let y = pt_to_emu(chart.rect.y);
    let cx = pt_to_emu(chart.rect.w).max(1);
    let cy = pt_to_emu(chart.rect.h).max(1);
    let name = if chart.title.is_empty() {
        format!("Chart {id}")
    } else {
        chart.title.clone()
    };
    let _ = writeln!(
        out,
        r#"      <p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{id}" name="{}"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:id="{rid}"/></a:graphicData></a:graphic></p:graphicFrame>"#,
        escape_xml(&name),
    );
}

fn emit_picture(out: &mut String, id: u32, rid: &str, img: &ImageCmd) {
    let (dest, (u0, v0, u1, v1)) = compute_image_fit(img.rect, img.pixel_w, img.pixel_h, img.fit);
    if dest.w <= 0.1 || dest.h <= 0.1 {
        return;
    }
    let x = pt_to_emu(dest.x);
    let y = pt_to_emu(dest.y);
    let cx = pt_to_emu(dest.w).max(1);
    let cy = pt_to_emu(dest.h).max(1);

    let l = (u0 * 100_000.0).round() as i64;
    let t = (v0 * 100_000.0).round() as i64;
    let r = ((1.0 - u1) * 100_000.0).round() as i64;
    let b = ((1.0 - v1) * 100_000.0).round() as i64;
    let src_rect = if l > 0 || t > 0 || r > 0 || b > 0 {
        format!(r#"<a:srcRect l="{l}" t="{t}" r="{r}" b="{b}"/>"#)
    } else {
        "<a:srcRect/>".to_string()
    };

    let geom = if img.radius > 0.25 {
        let min_dim = dest.w.min(dest.h).max(1.0);
        let adj = ((img.radius / min_dim).clamp(0.0, 0.5) * 100_000.0).round() as i64;
        format!(
            r#"<a:prstGeom prst="roundRect"><a:avLst><a:gd name="adj" fmla="val {adj}"/></a:avLst></a:prstGeom>"#
        )
    } else {
        r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#.to_string()
    };

    let _ = writeln!(
        out,
        r#"      <p:pic><p:nvPicPr><p:cNvPr id="{id}" name="Picture {id}" descr="{}"/><p:cNvPicPr><a:picLocks noChangeAspect="1"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="{rid}"/>{src_rect}<a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm>{geom}{}{}</p:spPr></p:pic>"#,
        escape_xml(&img.alt),
        xml_stroke(img.border.as_ref()),
        xml_shadow(img.shadow),
    );
}

fn sample_arc_wedge(
    cx: f32,
    cy: f32,
    r_outer: f32,
    r_inner: f32,
    start_rad: f32,
    end_rad: f32,
) -> Vec<Point> {
    let steps = 32usize;
    let mut pts = Vec::with_capacity(steps * 2 + 2);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let a = start_rad + (end_rad - start_rad) * t;
        pts.push(Point::new(cx + r_outer * a.cos(), cy + r_outer * a.sin()));
    }
    if r_inner > 0.5 {
        for i in (0..=steps).rev() {
            let t = i as f32 / steps as f32;
            let a = start_rad + (end_rad - start_rad) * t;
            pts.push(Point::new(cx + r_inner * a.cos(), cy + r_inner * a.sin()));
        }
    } else {
        pts.push(Point::new(cx, cy));
    }
    pts
}

fn emit_custom_polygon(
    s: &mut String,
    id: u32,
    name: &str,
    points: &[Point],
    fill: Option<&Fill>,
    stroke: Option<&Stroke>,
    closed: bool,
) {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for p in points {
        min_x = min_x.min(p.x);
        min_y = min_y.min(p.y);
        max_x = max_x.max(p.x);
        max_y = max_y.max(p.y);
    }
    let w_pt = (max_x - min_x).max(1.0);
    let h_pt = (max_y - min_y).max(1.0);
    let w_emu = pt_to_emu(w_pt).max(1);
    let h_emu = pt_to_emu(h_pt).max(1);
    let scale = 1000.0_f32;
    let pw = (w_pt * scale).round().max(1.0) as i64;
    let ph = (h_pt * scale).round().max(1.0) as i64;

    let mut path = format!(r#"<a:path w="{pw}" h="{ph}">"#);
    for (i, p) in points.iter().enumerate() {
        let px = ((p.x - min_x) * scale).round() as i64;
        let py = ((p.y - min_y) * scale).round() as i64;
        if i == 0 {
            let _ = write!(path, r#"<a:moveTo><a:pt x="{px}" y="{py}"/></a:moveTo>"#);
        } else {
            let _ = write!(path, r#"<a:lnTo><a:pt x="{px}" y="{py}"/></a:lnTo>"#);
        }
    }
    if closed {
        path.push_str("<a:close/>");
    }
    path.push_str("</a:path>");

    let _ = writeln!(
        s,
        r#"      <p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name} {id}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{w_emu}" cy="{h_emu}"/></a:xfrm><a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst>{path}</a:pathLst></a:custGeom>{}{}</p:spPr></p:sp>"#,
        pt_to_emu(min_x),
        pt_to_emu(min_y),
        xml_fill(fill),
        xml_stroke(stroke),
    );
}

fn emit_text_box(s: &mut String, id: u32, tb: &TextBoxCmd, link_rid: Option<&str>) {
    if tb.lines.is_empty() {
        return;
    }
    // Slight +4pt horizontal cushion prevents minor cross-OS font metric jitter from wrapping single lines in PowerPoint/Keynote.
    let box_x = match tb.align {
        TextAlign::Center => (tb.rect.x - 2.0).max(0.0),
        TextAlign::Right => (tb.rect.x - 4.0).max(0.0),
        TextAlign::Left => tb.rect.x,
    };
    let box_w = tb.rect.w + 4.0;
    let total_h = tb
        .lines
        .last()
        .map_or(tb.rect.h, |l| (l.y_top + l.height - tb.rect.y).max(tb.rect.h));
    let align_attr = match tb.align {
        TextAlign::Left => "l",
        TextAlign::Center => "ctr",
        TextAlign::Right => "r",
    };
    let ln_spc_pct = (tb.style.line_height * 100_000.0).round().clamp(90_000.0, 250_000.0) as i64;

    let mut body = String::new();
    for line in &tb.lines {
        let _ = write!(
            body,
            r#"<a:p><a:pPr algn="{align_attr}" marL="0" indent="0"><a:lnSpc><a:spcPct val="{ln_spc_pct}"/></a:lnSpc><a:spcBef><a:spcPts val="0"/></a:spcBef><a:spcAft><a:spcPts val="0"/></a:spcAft></a:pPr>"#
        );
        if line.spans.is_empty() {
            let _ = write!(body, r#"<a:endParaRPr lang="en-US"/>"#);
        } else {
            for span in &line.spans {
                let preserve = span.text.starts_with(' ')
                    || span.text.ends_with(' ')
                    || span.text.contains("  ");
                let space_attr = if preserve {
                    r#" xml:space="preserve""#
                } else {
                    ""
                };
                let _ = write!(
                    body,
                    "<a:r>{}<a:t{space_attr}>{}</a:t></a:r>",
                    xml_run_props(&span.style),
                    escape_xml(&span.text)
                );
            }
        }
        body.push_str("</a:p>");
    }

    let cnv_pr = if let Some(rid) = link_rid {
        format!(r#"<p:cNvPr id="{id}" name="Text {id}"><a:hlinkClick r:id="{rid}"/></p:cNvPr>"#)
    } else {
        format!(r#"<p:cNvPr id="{id}" name="Text {id}"/>"#)
    };
    let _ = writeln!(
        s,
        r#"      <p:sp><p:nvSpPr>{cnv_pr}<p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/><a:ln><a:noFill/></a:ln></p:spPr><p:txBody><a:bodyPr wrap="square" lIns="0" tIns="0" rIns="0" bIns="0" anchor="t"/><a:lstStyle/>{body}</p:txBody></p:sp>"#,
        pt_to_emu(box_x),
        pt_to_emu(tb.rect.y),
        pt_to_emu(box_w).max(1),
        pt_to_emu(total_h + 2.0).max(1),
    );
}

fn emit_native_table(s: &mut String, id: u32, tbl: &TableCmd) {
    let x = pt_to_emu(tbl.rect.x);
    let y = pt_to_emu(tbl.rect.y);
    let cx = pt_to_emu(tbl.rect.w).max(1);
    let cy = pt_to_emu(tbl.rect.h).max(1);
    let bw = pt_to_emu(tbl.border_width).max(6350);
    let bcol = xml_color_tag(tbl.border_color);

    let mut grid = String::from("<a:tblGrid>");
    for &cw in &tbl.col_widths {
        let _ = write!(grid, r#"<a:gridCol w="{}"/>"#, pt_to_emu(cw).max(1));
    }
    grid.push_str("</a:tblGrid>");

    let mut rows_xml = String::new();
    for (row, &rh) in tbl.rows.iter().zip(&tbl.row_heights) {
        let _ = write!(rows_xml, r#"<a:tr h="{}">"#, pt_to_emu(rh).max(1));
        for cell in row {
            let align = match cell.align {
                TextAlign::Left => "l",
                TextAlign::Center => "ctr",
                TextAlign::Right => "r",
            };
            let fill_xml = cell
                .fill
                .map_or_else(|| "<a:noFill/>".to_string(), |c| format!("<a:solidFill>{}</a:solidFill>", xml_color_tag(c)));
            let rpr = xml_run_props(&cell.text_box.style);
            let _ = write!(
                rows_xml,
                r#"<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:pPr algn="{align}"/><a:r>{rpr}<a:t>{}</a:t></a:r></a:p></a:txBody><a:tcPr marL="91440" marR="91440" marT="45720" marB="45720" anchor="ctr"><a:lnL w="{bw}"><a:solidFill>{bcol}</a:solidFill></a:lnL><a:lnR w="{bw}"><a:solidFill>{bcol}</a:solidFill></a:lnR><a:lnT w="{bw}"><a:solidFill>{bcol}</a:solidFill></a:lnT><a:lnB w="{bw}"><a:solidFill>{bcol}</a:solidFill></a:lnB>{fill_xml}</a:tcPr></a:tc>"#,
                escape_xml(&cell.text)
            );
        }
        rows_xml.push_str("</a:tr>");
    }

    let _ = writeln!(
        s,
        r#"      <p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{id}" name="Table {id}"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp="1"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"><a:tbl><a:tblPr firstRow="1" bandRow="1"/>{grid}{rows_xml}</a:tbl></a:graphicData></a:graphic></p:graphicFrame>"#
    );
}

fn flatten_ops_simple(ops: &[PathOp]) -> Vec<Point> {
    let mut pts = Vec::new();
    for op in ops {
        match *op {
            PathOp::MoveTo(p) | PathOp::LineTo(p) | PathOp::QuadTo(_, p) | PathOp::CubicTo(_, _, p) => {
                pts.push(p);
            }
            PathOp::Close => {}
        }
    }
    pts
}
