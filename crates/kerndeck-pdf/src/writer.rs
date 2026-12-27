//! Low-level ISO 32000-1 PDF 1.7 writer, TrueType CIDFontType2 embedder, and vector stream emitter.

use kerndeck_core::compress::{crc32, zlib_compress};
use kerndeck_core::{
    Color, DrawCmd, Fill, FontFamily, FontWeight, Gradient, ImageCmd, ImageFormat, LinkAction,
    PageScene, PathOp, Point, Rect, Scene, Shadow, ShapeKind, SlideTransition, Stroke, TableCmd,
    TextAlign, TextBoxCmd, TextStyle, compute_image_fit, decode_png_rgba,
};
use kerndeck_font::{FontRegistry, FontSlot, GlyphId, SubsetResult, layout_text, subset_truetype};
use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::PI;
use std::fmt::Write as _;

struct PdfBuilder {
    /// 1-indexed PDF object bodies (`objects[id - 1]`).
    objects: Vec<Vec<u8>>,
}

impl PdfBuilder {
    fn new() -> Self {
        Self { objects: Vec::new() }
    }

    fn alloc(&mut self) -> u32 {
        self.objects.push(Vec::new());
        self.objects.len() as u32
    }

    fn set(&mut self, id: u32, body: Vec<u8>) {
        self.objects[(id - 1) as usize] = body;
    }

    fn push_obj(&mut self, body: Vec<u8>) -> u32 {
        let id = self.alloc();
        self.set(id, body);
        id
    }

    fn push_stream(&mut self, extra_dict: &str, raw: &[u8]) -> u32 {
        let compressed = zlib_compress(raw, 6);
        let mut body = Vec::with_capacity(compressed.len() + 128);
        let header = format!(
            "<< /Length {} /Filter /FlateDecode {} >>\nstream\n",
            compressed.len(),
            extra_dict
        );
        body.extend_from_slice(header.as_bytes());
        body.extend_from_slice(&compressed);
        body.extend_from_slice(b"\nendstream");
        self.push_obj(body)
    }

    fn finish(self, catalog_id: u32, info_id: u32) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n");

        let mut offsets = Vec::with_capacity(self.objects.len() + 1);
        offsets.push(0usize);

        for (i, body) in self.objects.iter().enumerate() {
            offsets.push(out.len());
            let head = format!("{} 0 obj\n", i + 1);
            out.extend_from_slice(head.as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }

        let xref_offset = out.len();
        let total = self.objects.len() + 1;
        out.extend_from_slice(format!("xref\n0 {total}\n0000000000 65535 f \n").as_bytes());
        for off in offsets.iter().skip(1) {
            out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
        }

        let trailer = format!(
            "trailer\n<< /Size {total} /Root {catalog_id} 0 R /Info {info_id} 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n"
        );
        out.extend_from_slice(trailer.as_bytes());
        out
    }
}

struct EmbeddedFont {
    pdf_name: String,
    obj_id: u32,
    subset: Option<SubsetResult>,
}

struct FontUsage {
    used_gids: BTreeMap<FontSlot, BTreeSet<u16>>,
    gid_to_char: BTreeMap<FontSlot, BTreeMap<u16, char>>,
}

impl FontUsage {
    fn new() -> Self {
        Self {
            used_gids: BTreeMap::new(),
            gid_to_char: BTreeMap::new(),
        }
    }

    fn scan_commands(&mut self, commands: &[DrawCmd], fonts: &FontRegistry) {
        let mut scan_tb = |tb: &TextBoxCmd| {
            for line in &tb.lines {
                for span in &line.spans {
                    for ch in span.text.chars() {
                        if let Some(g) = fonts.resolve_glyph(
                            ch,
                            span.style.family,
                            span.style.weight,
                            span.style.italic,
                            span.style.size_pt,
                        ) {
                            self.used_gids
                                .entry(g.slot)
                                .or_default()
                                .insert(g.glyph_id.0);
                            self.gid_to_char
                                .entry(g.slot)
                                .or_default()
                                .entry(g.glyph_id.0)
                                .or_insert(ch);
                        }
                    }
                }
            }
        };

        for cmd in commands {
            match cmd {
                DrawCmd::TextBox(tb) => scan_tb(tb),
                DrawCmd::Table(tbl) => {
                    for row in &tbl.rows {
                        for cell in row {
                            scan_tb(&cell.text_box);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn collect(scene: &Scene, fonts: &FontRegistry) -> Self {
        let mut usage = Self::new();
        for page in &scene.pages {
            usage.scan_commands(&page.commands, fonts);
        }
        usage
    }
}

fn embed_fonts(
    pdf: &mut PdfBuilder,
    usage: &FontUsage,
    fonts: &FontRegistry,
) -> (BTreeMap<FontSlot, EmbeddedFont>, u32) {
    let mut map = BTreeMap::new();

    // Always create a tiny Base-14 Helvetica fallback font for fontless CI environments.
    let fallback_id = pdf.push_obj(
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_vec(),
    );

    let mut font_counter = 1usize;
    for (slot, gids) in &usage.used_gids {
        let pdf_name = format!("F{font_counter}");
        font_counter += 1;

        let Some(loaded) = fonts.face(*slot) else {
            map.insert(
                *slot,
                EmbeddedFont {
                    pdf_name,
                    obj_id: fallback_id,
                    subset: None,
                },
            );
            continue;
        };

        let Ok(sub) = subset_truetype(&loaded, gids) else {
            map.insert(
                *slot,
                EmbeddedFont {
                    pdf_name,
                    obj_id: fallback_id,
                    subset: None,
                },
            );
            continue;
        };

        // 6-letter subset tag required by PDF spec (e.g. `KDAAAA+KernSans-Regular`)
        let tag = format!("KD{:04}", font_counter)
            .chars()
            .map(|c| match c {
                '0'..='9' => (b'A' + (c as u8 - b'0')) as char,
                other => other,
            })
            .collect::<String>();
        let subset_name = format!("{tag}+{}", slot.ps_name());

        // 1. FontFile2 stream
        let font_file_id = pdf.push_stream(
            &format!("/Length1 {}", sub.ttf_bytes.len()),
            &sub.ttf_bytes,
        );

        // 2. FontDescriptor
        let desc = format!(
            "<< /Type /FontDescriptor /FontName /{subset_name} /Flags 4 /FontBBox [{} {} {} {}] /ItalicAngle 0 /Ascent {} /Descent {} /CapHeight {} /StemV 80 /FontFile2 {font_file_id} 0 R >>",
            sub.bbox_1000[0],
            sub.bbox_1000[1],
            sub.bbox_1000[2],
            sub.bbox_1000[3],
            sub.ascender_1000,
            sub.descender_1000,
            (sub.ascender_1000 as f32 * 0.85).round() as i16,
        );
        let desc_id = pdf.push_obj(desc.into_bytes());

        // 3. Widths `/W [0 [w0 w1 ...]]`
        let mut w_str = String::from("[0 [");
        for (i, w) in sub.widths_1000.iter().enumerate() {
            if i > 0 {
                w_str.push(' ');
            }
            let _ = write!(w_str, "{w}");
        }
        w_str.push_str("]]");

        // 4. CIDFontType2
        let cid_font = format!(
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{subset_name} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {desc_id} 0 R /DW 1000 /W {w_str} /CIDToGIDMap /Identity >>"
        );
        let cid_id = pdf.push_obj(cid_font.into_bytes());

        // 5. ToUnicode CMap (chunked <= 100 entries per `beginbfchar`)
        let cmap_bytes = build_tounicode_cmap(&sub, usage.gid_to_char.get(slot));
        let tounicode_id = pdf.push_stream("", &cmap_bytes);

        // 6. Type0 composite font
        let type0 = format!(
            "<< /Type /Font /Subtype /Type0 /BaseFont /{subset_name} /Encoding /Identity-H /DescendantFonts [{cid_id} 0 R] /ToUnicode {tounicode_id} 0 R >>"
        );
        let type0_id = pdf.push_obj(type0.into_bytes());

        map.insert(
            *slot,
            EmbeddedFont {
                pdf_name,
                obj_id: type0_id,
                subset: Some(sub),
            },
        );
    }

    (map, fallback_id)
}

fn build_tounicode_cmap(
    sub: &SubsetResult,
    gid_chars: Option<&BTreeMap<u16, char>>,
) -> Vec<u8> {
    let mut entries: Vec<(u16, char)> = Vec::new();
    if let Some(map) = gid_chars {
        for (&old_gid, &ch) in map {
            if let Some(&new_gid) = sub.gid_map.get(&old_gid) {
                entries.push((new_gid, ch));
            }
        }
    }
    entries.sort_by_key(|&(gid, _)| gid);

    let mut out = String::from(
        "/CIDInit /ProcSet findresource begin\n\
12 dict begin\n\
begincmap\n\
/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
/CMapName /Adobe-Identity-UCS def\n\
/CMapType 2 def\n\
1 begincodespacerange\n\
<0000> <FFFF>\n\
endcodespacerange\n",
    );

    for chunk in entries.chunks(100) {
        let _ = writeln!(out, "{} beginbfchar", chunk.len());
        for &(gid, ch) in chunk {
            let mut utf16 = [0u16; 2];
            let encoded = ch.encode_utf16(&mut utf16);
            let mut hex = String::new();
            for &u in encoded.iter() {
                let _ = write!(hex, "{u:04X}");
            }
            let _ = writeln!(out, "<{gid:04X}> <{hex}>");
        }
        out.push_str("endbfchar\n");
    }

    out.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    out.into_bytes()
}

struct PageEmitter<'a> {
    page_h: f32,
    stream: String,
    fonts: &'a FontRegistry,
    embedded: &'a BTreeMap<FontSlot, EmbeddedFont>,
    pdf: &'a mut PdfBuilder,
    image_registry: &'a mut BTreeMap<(u64, u32), (String, u32)>,
    ext_gstates: BTreeMap<u8, (String, u32)>, // alpha byte -> (name, obj_id)
    shadings: Vec<(String, u32)>,
    xobjects: BTreeMap<String, u32>,
}

impl<'a> PageEmitter<'a> {
    fn new(
        page_h: f32,
        fonts: &'a FontRegistry,
        embedded: &'a BTreeMap<FontSlot, EmbeddedFont>,
        pdf: &'a mut PdfBuilder,
        image_registry: &'a mut BTreeMap<(u64, u32), (String, u32)>,
    ) -> Self {
        Self {
            page_h,
            stream: String::with_capacity(8192),
            fonts,
            embedded,
            pdf,
            image_registry,
            ext_gstates: BTreeMap::new(),
            shadings: Vec::new(),
            xobjects: BTreeMap::new(),
        }
    }

    #[inline]
    fn y(&self, top_y: f32) -> f32 {
        self.page_h - top_y
    }

    fn ensure_alpha(&mut self, alpha: u8) {
        if alpha == 255 {
            if !self.ext_gstates.contains_key(&255) {
                let id = self.pdf.push_obj(b"<< /Type /ExtGState /ca 1 /CA 1 >>".to_vec());
                self.ext_gstates.insert(255, ("GS255".to_string(), id));
            }
            let _ = writeln!(self.stream, "/GS255 gs");
            return;
        }
        let name = if let Some((n, _)) = self.ext_gstates.get(&alpha) {
            n.clone()
        } else {
            let a = alpha as f32 / 255.0;
            let body = format!("<< /Type /ExtGState /ca {a:.3} /CA {a:.3} >>");
            let id = self.pdf.push_obj(body.into_bytes());
            let n = format!("GS{alpha}");
            self.ext_gstates.insert(alpha, (n.clone(), id));
            n
        };
        let _ = writeln!(self.stream, "/{name} gs");
    }

    fn set_fill_color(&mut self, c: Color) {
        self.ensure_alpha(c.a);
        let _ = writeln!(
            self.stream,
            "{:.4} {:.4} {:.4} rg",
            c.r as f32 / 255.0,
            c.g as f32 / 255.0,
            c.b as f32 / 255.0
        );
    }

    fn set_stroke_color(&mut self, c: Color) {
        self.ensure_alpha(c.a);
        let _ = writeln!(
            self.stream,
            "{:.4} {:.4} {:.4} RG",
            c.r as f32 / 255.0,
            c.g as f32 / 255.0,
            c.b as f32 / 255.0
        );
    }

    fn register_gradient_shading(&mut self, grad: &Gradient) -> String {
        let name = format!("SH{}", self.shadings.len() + 1);
        let stops = match grad {
            Gradient::Linear { stops, .. } | Gradient::Radial { stops, .. } => stops,
        };
        let c0 = stops.first().map_or(Color::WHITE, |(_, c)| *c);
        let c1 = stops.last().map_or(c0, |(_, c)| *c);

        // Multi-stop stitched function if > 2 stops, else clean exponential interpolation function.
        let func_id = if stops.len() <= 2 {
            let fn_dict = format!(
                "<< /FunctionType 2 /Domain [0 1] /C0 [{:.4} {:.4} {:.4}] /C1 [{:.4} {:.4} {:.4}] /N 1 >>",
                c0.r as f32 / 255.0,
                c0.g as f32 / 255.0,
                c0.b as f32 / 255.0,
                c1.r as f32 / 255.0,
                c1.g as f32 / 255.0,
                c1.b as f32 / 255.0,
            );
            self.pdf.push_obj(fn_dict.into_bytes())
        } else {
            let mut sub_ids = Vec::new();
            let mut bounds = Vec::new();
            let mut encodes = Vec::new();
            for pair in stops.windows(2) {
                let a = pair[0].1;
                let b = pair[1].1;
                let f = format!(
                    "<< /FunctionType 2 /Domain [0 1] /C0 [{:.4} {:.4} {:.4}] /C1 [{:.4} {:.4} {:.4}] /N 1 >>",
                    a.r as f32 / 255.0,
                    a.g as f32 / 255.0,
                    a.b as f32 / 255.0,
                    b.r as f32 / 255.0,
                    b.g as f32 / 255.0,
                    b.b as f32 / 255.0,
                );
                sub_ids.push(self.pdf.push_obj(f.into_bytes()));
                encodes.push("0 1");
            }
            for s in stops.iter().skip(1).take(stops.len() - 2) {
                bounds.push(format!("{:.4}", s.0));
            }
            let refs: Vec<String> = sub_ids.iter().map(|id| format!("{id} 0 R")).collect();
            let stitched = format!(
                "<< /FunctionType 3 /Domain [0 1] /Functions [{}] /Bounds [{}] /Encode [{}] >>",
                refs.join(" "),
                bounds.join(" "),
                encodes.join(" ")
            );
            self.pdf.push_obj(stitched.into_bytes())
        };

        let sh_dict = match grad {
            Gradient::Linear { x0, y0, x1, y1, .. } => format!(
                "<< /ShadingType 2 /ColorSpace /DeviceRGB /Coords [{x0:.2} {:.2} {x1:.2} {:.2}] /Function {func_id} 0 R /Extend [true true] >>",
                self.y(*y0),
                self.y(*y1),
            ),
            Gradient::Radial { cx, cy, r, .. } => format!(
                "<< /ShadingType 3 /ColorSpace /DeviceRGB /Coords [{cx:.2} {:.2} 0 {cx:.2} {:.2} {r:.2}] /Function {func_id} 0 R /Extend [true true] >>",
                self.y(*cy),
                self.y(*cy),
            ),
        };
        let sh_id = self.pdf.push_obj(sh_dict.into_bytes());
        self.shadings.push((name.clone(), sh_id));
        name
    }

    fn emit_rounded_rect_path(&mut self, rect: Rect, radius: f32) {
        let r = radius.min(rect.w * 0.5).min(rect.h * 0.5).max(0.0);
        let x0 = rect.x;
        let x1 = rect.right();
        let y_top = self.y(rect.y);
        let y_bot = self.y(rect.bottom());

        if r <= 0.05 {
            let _ = writeln!(
                self.stream,
                "{x0:.2} {y_bot:.2} {:.2} {:.2} re",
                rect.w, rect.h
            );
            return;
        }
        let k = 0.552_284_8_f32 * r;
        let _ = writeln!(self.stream, "{:.2} {:.2} m", x0 + r, y_top);
        let _ = writeln!(self.stream, "{:.2} {:.2} l", x1 - r, y_top);
        let _ = writeln!(
            self.stream,
            "{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c",
            x1 - r + k,
            y_top,
            x1,
            y_top - r + k,
            x1,
            y_top - r
        );
        let _ = writeln!(self.stream, "{:.2} {:.2} l", x1, y_bot + r);
        let _ = writeln!(
            self.stream,
            "{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c",
            x1,
            y_bot + r - k,
            x1 - r + k,
            y_bot,
            x1 - r,
            y_bot
        );
        let _ = writeln!(self.stream, "{:.2} {:.2} l", x0 + r, y_bot);
        let _ = writeln!(
            self.stream,
            "{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c",
            x0 + r - k,
            y_bot,
            x0,
            y_bot + r - k,
            x0,
            y_bot + r
        );
        let _ = writeln!(self.stream, "{:.2} {:.2} l", x0, y_top - r);
        let _ = writeln!(
            self.stream,
            "{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c h",
            x0,
            y_top - r + k,
            x0 + r - k,
            y_top,
            x0 + r,
            y_top
        );
    }

    fn emit_shadow(&mut self, rect: Rect, radius: f32, sh: Shadow) {
        // Multi-layer soft vector shadow approximation using translucent expanded rounded rects.
        let layers = 3usize;
        let base_a = sh.color.a as f32;
        for i in (0..layers).rev() {
            let expand = (i as f32 + 1.0) * (sh.blur * 0.28);
            let alpha = ((base_a * 0.42) / (i as f32 + 1.2)).round().clamp(2.0, 120.0) as u8;
            let sr = Rect::new(
                rect.x + sh.dx - expand * 0.6,
                rect.y + sh.dy - expand * 0.4,
                rect.w + expand * 1.2,
                rect.h + expand * 1.0,
            );
            self.stream.push_str("q\n");
            self.set_fill_color(Color::rgba(sh.color.r, sh.color.g, sh.color.b, alpha));
            self.emit_rounded_rect_path(sr, radius + expand * 0.4);
            self.stream.push_str("f\nQ\n");
        }
    }

    fn apply_stroke_style(&mut self, st: &Stroke) {
        self.set_stroke_color(st.color);
        let _ = writeln!(self.stream, "{:.2} w 1 J 1 j", st.width);
        if let Some(dash) = &st.dash
            && !dash.is_empty()
        {
            let parts: Vec<String> = dash.iter().map(|d| format!("{d:.2}")).collect();
            let _ = writeln!(self.stream, "[{}] 0 d", parts.join(" "));
        } else {
            self.stream.push_str("[] 0 d\n");
        }
    }

    fn emit_rect(
        &mut self,
        rect: Rect,
        radius: f32,
        fill: Option<&Fill>,
        stroke: Option<&Stroke>,
        shadow: Option<Shadow>,
    ) {
        if let Some(sh) = shadow {
            self.emit_shadow(rect, radius, sh);
        }
        if let Some(f) = fill {
            self.stream.push_str("q\n");
            match f {
                Fill::Solid(c) => {
                    self.set_fill_color(*c);
                    self.emit_rounded_rect_path(rect, radius);
                    self.stream.push_str("f\n");
                }
                Fill::Gradient(g) => {
                    let sh_name = self.register_gradient_shading(g);
                    self.emit_rounded_rect_path(rect, radius);
                    let _ = writeln!(self.stream, "W n /{sh_name} sh");
                }
            }
            self.stream.push_str("Q\n");
        }
        if let Some(st) = stroke {
            self.stream.push_str("q\n");
            self.apply_stroke_style(st);
            self.emit_rounded_rect_path(rect, radius);
            self.stream.push_str("S\nQ\n");
        }
    }

    fn emit_shape(
        &mut self,
        rect: Rect,
        kind: ShapeKind,
        fill: Option<&Fill>,
        stroke: Option<&Stroke>,
        shadow: Option<Shadow>,
    ) {
        if let Some(sh) = shadow {
            self.emit_shadow(rect, 6.0, sh);
        }
        match kind {
            ShapeKind::Diamond => {
                let cx = rect.x + rect.w * 0.5;
                let cy = rect.y + rect.h * 0.5;
                let pts = [
                    Point::new(cx, rect.y),
                    Point::new(rect.right(), cy),
                    Point::new(cx, rect.bottom()),
                    Point::new(rect.x, cy),
                ];
                self.stream.push_str("q\n");
                let _ = writeln!(self.stream, "{:.2} {:.2} m", pts[0].x, self.y(pts[0].y));
                for p in &pts[1..] {
                    let _ = writeln!(self.stream, "{:.2} {:.2} l", p.x, self.y(p.y));
                }
                self.stream.push_str("h\n");
                match (fill, stroke) {
                    (Some(f), Some(st)) => {
                        self.set_fill_color(f.representative_color());
                        self.apply_stroke_style(st);
                        self.stream.push_str("B\nQ\n");
                    }
                    (Some(f), None) => {
                        self.set_fill_color(f.representative_color());
                        self.stream.push_str("f\nQ\n");
                    }
                    (None, Some(st)) => {
                        self.apply_stroke_style(st);
                        self.stream.push_str("S\nQ\n");
                    }
                    (None, None) => self.stream.push_str("n\nQ\n"),
                }
            }
            ShapeKind::Cylinder => {
                let rx = rect.w * 0.5;
                let ry = (rect.h * 0.15).clamp(4.0, 11.0);
                let k = 0.552_284_8_f32;
                let x0 = rect.x;
                let x1 = rect.right();
                let cx = rect.x + rx;
                let ty_top = self.y(rect.y + ry);
                let ty_bot = self.y(rect.bottom() - ry);

                self.stream.push_str("q\n");
                let _ = writeln!(self.stream, "{x0:.2} {ty_top:.2} m");
                // Top back arc (curved up in PDF Y-up)
                let _ = writeln!(
                    self.stream,
                    "{:.2} {:.2} {:.2} {:.2} {cx:.2} {:.2} c",
                    x0,
                    ty_top + ry * k,
                    cx - rx * k,
                    ty_top + ry,
                    ty_top + ry
                );
                let _ = writeln!(
                    self.stream,
                    "{:.2} {:.2} {x1:.2} {:.2} {x1:.2} {ty_top:.2} c",
                    cx + rx * k,
                    ty_top + ry,
                    ty_top + ry * k
                );
                // Right wall down
                let _ = writeln!(self.stream, "{x1:.2} {ty_bot:.2} l");
                // Bottom arc (curved down in PDF Y-up)
                let _ = writeln!(
                    self.stream,
                    "{x1:.2} {:.2} {:.2} {:.2} {cx:.2} {:.2} c",
                    ty_bot - ry * k,
                    cx + rx * k,
                    ty_bot - ry,
                    ty_bot - ry
                );
                let _ = writeln!(
                    self.stream,
                    "{:.2} {:.2} {x0:.2} {:.2} {x0:.2} {ty_bot:.2} c h",
                    cx - rx * k,
                    ty_bot - ry,
                    ty_bot - ry * k
                );
                match (fill, stroke) {
                    (Some(f), Some(st)) => {
                        self.set_fill_color(f.representative_color());
                        self.apply_stroke_style(st);
                        self.stream.push_str("B\nQ\n");
                    }
                    (Some(f), None) => {
                        self.set_fill_color(f.representative_color());
                        self.stream.push_str("f\nQ\n");
                    }
                    (None, Some(st)) => {
                        self.apply_stroke_style(st);
                        self.stream.push_str("S\nQ\n");
                    }
                    (None, None) => self.stream.push_str("n\nQ\n"),
                }
                // Front rim of top ellipse lid
                if let Some(st) = stroke {
                    self.stream.push_str("q\n");
                    self.apply_stroke_style(st);
                    let _ = writeln!(self.stream, "{x0:.2} {ty_top:.2} m");
                    let _ = writeln!(
                        self.stream,
                        "{x0:.2} {:.2} {:.2} {:.2} {cx:.2} {:.2} c",
                        ty_top - ry * k,
                        cx - rx * k,
                        ty_top - ry,
                        ty_top - ry
                    );
                    let _ = writeln!(
                        self.stream,
                        "{:.2} {:.2} {x1:.2} {:.2} {x1:.2} {ty_top:.2} c S\nQ",
                        cx + rx * k,
                        ty_top - ry,
                        ty_top - ry * k
                    );
                }
            }
        }
    }

    fn emit_circle(
        &mut self,
        cx: f32,
        cy_top: f32,
        r: f32,
        fill: Option<&Fill>,
        stroke: Option<&Stroke>,
        shadow: Option<Shadow>,
    ) {
        let rect = Rect::new(cx - r, cy_top - r, r * 2.0, r * 2.0);
        self.emit_rect(rect, r, fill, stroke, shadow);
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_arc_wedge(
        &mut self,
        cx: f32,
        cy_top: f32,
        r_outer: f32,
        r_inner: f32,
        start_rad: f32,
        end_rad: f32,
        fill: &Fill,
        stroke: Option<&Stroke>,
    ) {
        let cy = self.y(cy_top);
        // Note: screen Y-down angles flip sign in PDF Y-up (`pdf_angle = -screen_angle`).
        let a0 = -start_rad;
        let a1 = -end_rad;
        let sweep = a1 - a0; // negative (clockwise in PDF Y-up)
        let segs = ((sweep.abs() / (PI * 0.45)).ceil() as usize).max(1);
        let step = sweep / segs as f32;

        let emit_arc = |stream: &mut String, rad: f32, start_a: f32, d_step: f32, count: usize, move_first: bool| {
            let k = (4.0 / 3.0) * (d_step * 0.25).tan();
            for i in 0..count {
                let t0 = start_a + i as f32 * d_step;
                let t1 = t0 + d_step;
                let (s0, c0) = t0.sin_cos();
                let (s1, c1) = t1.sin_cos();
                let p0x = cx + rad * c0;
                let p0y = cy + rad * s0;
                if i == 0 {
                    if move_first {
                        let _ = writeln!(stream, "{p0x:.2} {p0y:.2} m");
                    } else {
                        let _ = writeln!(stream, "{p0x:.2} {p0y:.2} l");
                    }
                }
                let cp1x = p0x - k * rad * s0;
                let cp1y = p0y + k * rad * c0;
                let p3x = cx + rad * c1;
                let p3y = cy + rad * s1;
                let cp2x = p3x + k * rad * s1;
                let cp2y = p3y - k * rad * c1;
                let _ = writeln!(
                    stream,
                    "{cp1x:.2} {cp1y:.2} {cp2x:.2} {cp2y:.2} {p3x:.2} {p3y:.2} c"
                );
            }
        };

        self.stream.push_str("q\n");
        let col = fill.representative_color();
        self.set_fill_color(col);
        emit_arc(&mut self.stream, r_outer, a0, step, segs, true);
        if r_inner > 0.5 {
            emit_arc(&mut self.stream, r_inner, a1, -step, segs, false);
        } else {
            let _ = writeln!(self.stream, "{cx:.2} {cy:.2} l");
        }
        self.stream.push_str("h\n");
        if let Some(st) = stroke {
            self.apply_stroke_style(st);
            self.stream.push_str("B\nQ\n");
        } else {
            self.stream.push_str("f\nQ\n");
        }
    }

    fn emit_text_box(&mut self, tb: &TextBoxCmd) {
        self.stream.push_str("q\n");
        for line in &tb.lines {
            for span in &line.spans {
                self.set_fill_color(span.style.color);
                let mut cursor_x = span.x;
                let mut prev_char: Option<char> = None;
                let mut prev_glyph: Option<(FontSlot, GlyphId)> = None;

                // Batch contiguous glyphs sharing the exact same `FontSlot` and no micro-gap!
                let mut active_slot: Option<FontSlot> = None;
                let mut run_start_x = cursor_x;
                let mut run_gids: Vec<u16> = Vec::new();
                let mut run_ascii = String::new();

                let flush_run = |stream: &mut String,
                                 embedded: &BTreeMap<FontSlot, EmbeddedFont>,
                                 slot: Option<FontSlot>,
                                 sx: f32,
                                 by: f32,
                                 size_pt: f32,
                                 gids: &mut Vec<u16>,
                                 ascii: &mut String| {
                    if gids.is_empty() && ascii.is_empty() {
                        return;
                    }
                    if let Some(sl) = slot
                        && let Some(ef) = embedded.get(&sl)
                    {
                        if let Some(sub) = &ef.subset {
                            let _ = write!(
                                stream,
                                "BT /{} {size_pt:.2} Tf 1 0 0 1 {sx:.2} {by:.2} Tm <",
                                ef.pdf_name
                            );
                            for &old_gid in gids.iter() {
                                let new_gid = *sub.gid_map.get(&old_gid).unwrap_or(&0);
                                let _ = write!(stream, "{new_gid:04X}");
                            }
                            stream.push_str("> Tj ET\n");
                        } else if !ascii.is_empty() {
                            let esc = escape_pdf_literal(ascii);
                            let _ = writeln!(
                                stream,
                                "BT /{} {size_pt:.2} Tf 1 0 0 1 {sx:.2} {by:.2} Tm ({esc}) Tj ET",
                                ef.pdf_name
                            );
                        }
                    }
                    gids.clear();
                    ascii.clear();
                };

                let pdf_by = self.y(span.y_baseline);
                for ch in span.text.chars() {
                    let gap = prev_char.map_or(0.0, |pc| {
                        kerndeck_font::wrap::cjk_latin_gap(pc, ch, span.style.size_pt)
                    });
                    if let Some(g) = self.fonts.resolve_glyph(
                        ch,
                        span.style.family,
                        span.style.weight,
                        span.style.italic,
                        span.style.size_pt,
                    ) {
                        let kern = if let Some((pslot, pgid)) = prev_glyph
                            && pslot == g.slot
                        {
                            self.fonts
                                .kerning_pt(pslot, pgid, g.glyph_id, span.style.size_pt)
                        } else {
                            0.0
                        };
                        let need_break = active_slot != Some(g.slot)
                            || gap.abs() > 0.01
                            || kern.abs() > 0.05
                            || span.style.letter_spacing.abs() > 0.01;
                        if need_break {
                            flush_run(
                                &mut self.stream,
                                self.embedded,
                                active_slot,
                                run_start_x,
                                pdf_by,
                                span.style.size_pt,
                                &mut run_gids,
                                &mut run_ascii,
                            );
                            cursor_x += gap + kern;
                            active_slot = Some(g.slot);
                            run_start_x = cursor_x;
                        }
                        run_gids.push(g.glyph_id.0);
                        run_ascii.push(ch);
                        cursor_x += g.advance_pt + span.style.letter_spacing;
                        prev_glyph = Some((g.slot, g.glyph_id));
                    } else {
                        flush_run(
                            &mut self.stream,
                            self.embedded,
                            active_slot,
                            run_start_x,
                            pdf_by,
                            span.style.size_pt,
                            &mut run_gids,
                            &mut run_ascii,
                        );
                        cursor_x += gap
                            + self.fonts.char_advance(
                                ch,
                                span.style.family,
                                span.style.weight,
                                span.style.italic,
                                span.style.size_pt,
                            )
                            + span.style.letter_spacing;
                        active_slot = None;
                        prev_glyph = None;
                    }
                    prev_char = Some(ch);
                }

                flush_run(
                    &mut self.stream,
                    self.embedded,
                    active_slot,
                    run_start_x,
                    pdf_by,
                    span.style.size_pt,
                    &mut run_gids,
                    &mut run_ascii,
                );
            }
        }
        self.stream.push_str("Q\n");
    }

    fn emit_table(&mut self, tbl: &TableCmd) {
        self.stream.push_str("q\n");
        self.emit_rounded_rect_path(tbl.rect, tbl.radius);
        self.stream.push_str("W n\n");

        let mut cy = tbl.rect.y;
        for (r_idx, (row, &rh)) in tbl.rows.iter().zip(&tbl.row_heights).enumerate() {
            let mut cx = tbl.rect.x;
            for (cell, &cw) in row.iter().zip(&tbl.col_widths) {
                if let Some(bg) = cell.fill {
                    self.emit_rect(Rect::new(cx, cy, cw + 0.2, rh + 0.2), 0.0, Some(&Fill::Solid(bg)), None, None);
                }
                self.emit_text_box(&cell.text_box);
                cx += cw;
            }
            if r_idx + 1 < tbl.rows.len() {
                self.stream.push_str("q\n");
                self.apply_stroke_style(&Stroke::solid(tbl.border_color, tbl.border_width));
                let ly = self.y(cy + rh);
                let _ = writeln!(self.stream, "{:.2} {ly:.2} m {:.2} {ly:.2} l S", tbl.rect.x, tbl.rect.right());
                self.stream.push_str("Q\n");
            }
            cy += rh;
        }

        let mut vx = tbl.rect.x;
        for &cw in tbl.col_widths.iter().take(tbl.col_widths.len().saturating_sub(1)) {
            vx += cw;
            self.stream.push_str("q\n");
            self.apply_stroke_style(&Stroke::solid(
                tbl.border_color.with_alpha(0.55),
                tbl.border_width * 0.8,
            ));
            let _ = writeln!(
                self.stream,
                "{vx:.2} {:.2} m {vx:.2} {:.2} l S",
                self.y(tbl.rect.y),
                self.y(tbl.rect.bottom())
            );
            self.stream.push_str("Q\n");
        }
        self.stream.push_str("Q\n");

        // Outer rounded frame
        self.emit_rect(
            tbl.rect,
            tbl.radius,
            None,
            Some(&Stroke::solid(tbl.border_color, tbl.border_width * 1.15)),
            None,
        );
    }

    fn emit_page(&mut self, page: &PageScene) {
        let full = Rect::new(0.0, 0.0, page.size.w, page.size.h);
        self.emit_rect(full, 0.0, Some(&page.background), None, None);
        self.emit_commands(&page.commands);
    }

    fn emit_commands(&mut self, commands: &[DrawCmd]) {
        for cmd in commands {
            match cmd {
                DrawCmd::Rect { rect, radius, fill, stroke, shadow } => {
                    self.emit_rect(*rect, *radius, fill.as_ref(), stroke.as_ref(), *shadow);
                }
                DrawCmd::Shape { rect, kind, fill, stroke, shadow } => {
                    self.emit_shape(*rect, *kind, fill.as_ref(), stroke.as_ref(), *shadow);
                }
                DrawCmd::Line { x1, y1, x2, y2, stroke } => {
                    self.stream.push_str("q\n");
                    self.apply_stroke_style(stroke);
                    let _ = writeln!(
                        self.stream,
                        "{x1:.2} {:.2} m {x2:.2} {:.2} l S",
                        self.y(*y1),
                        self.y(*y2)
                    );
                    self.stream.push_str("Q\n");
                }
                DrawCmd::Polyline { points, stroke, fill, closed } => {
                    if points.len() < 2 {
                        continue;
                    }
                    if let Some(f) = fill
                        && points.len() >= 3
                    {
                        self.stream.push_str("q\n");
                        self.set_fill_color(f.representative_color());
                        let _ = writeln!(self.stream, "{:.2} {:.2} m", points[0].x, self.y(points[0].y));
                        for p in &points[1..] {
                            let _ = writeln!(self.stream, "{:.2} {:.2} l", p.x, self.y(p.y));
                        }
                        self.stream.push_str("h f\nQ\n");
                    }
                    if let Some(st) = stroke {
                        self.stream.push_str("q\n");
                        self.apply_stroke_style(st);
                        let _ = writeln!(self.stream, "{:.2} {:.2} m", points[0].x, self.y(points[0].y));
                        for p in &points[1..] {
                            let _ = writeln!(self.stream, "{:.2} {:.2} l", p.x, self.y(p.y));
                        }
                        if *closed {
                            self.stream.push_str("h S\nQ\n");
                        } else {
                            self.stream.push_str("S\nQ\n");
                        }
                    }
                }
                DrawCmd::Circle { cx, cy, r, fill, stroke, shadow } => {
                    self.emit_circle(*cx, *cy, *r, fill.as_ref(), stroke.as_ref(), *shadow);
                }
                DrawCmd::ArcWedge { cx, cy, r_outer, r_inner, start_rad, end_rad, fill, stroke } => {
                    self.emit_arc_wedge(
                        *cx,
                        *cy,
                        *r_outer,
                        *r_inner,
                        *start_rad,
                        *end_rad,
                        fill,
                        stroke.as_ref(),
                    );
                }
                DrawCmd::Path { ops, fill, stroke } => {
                    self.stream.push_str("q\n");
                    let mut cur = Point::default();
                    for op in ops {
                        match *op {
                            PathOp::MoveTo(p) => {
                                cur = p;
                                let _ = writeln!(self.stream, "{:.2} {:.2} m", p.x, self.y(p.y));
                            }
                            PathOp::LineTo(p) => {
                                cur = p;
                                let _ = writeln!(self.stream, "{:.2} {:.2} l", p.x, self.y(p.y));
                            }
                            PathOp::QuadTo(p1, p2) => {
                                // Elevate quadratic Bezier to exact cubic Bezier for PDF `c` operator.
                                let c1x = cur.x + (2.0 / 3.0) * (p1.x - cur.x);
                                let c1y = cur.y + (2.0 / 3.0) * (p1.y - cur.y);
                                let c2x = p2.x + (2.0 / 3.0) * (p1.x - p2.x);
                                let c2y = p2.y + (2.0 / 3.0) * (p1.y - p2.y);
                                let _ = writeln!(
                                    self.stream,
                                    "{c1x:.2} {:.2} {c2x:.2} {:.2} {:.2} {:.2} c",
                                    self.y(c1y),
                                    self.y(c2y),
                                    p2.x,
                                    self.y(p2.y)
                                );
                                cur = p2;
                            }
                            PathOp::CubicTo(p1, p2, p3) => {
                                let _ = writeln!(
                                    self.stream,
                                    "{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c",
                                    p1.x,
                                    self.y(p1.y),
                                    p2.x,
                                    self.y(p2.y),
                                    p3.x,
                                    self.y(p3.y)
                                );
                                cur = p3;
                            }
                            PathOp::Close => self.stream.push_str("h\n"),
                        }
                    }
                    match (fill, stroke) {
                        (Some(f), Some(st)) => {
                            self.set_fill_color(f.representative_color());
                            self.apply_stroke_style(st);
                            self.stream.push_str("B\nQ\n");
                        }
                        (Some(f), None) => {
                            self.set_fill_color(f.representative_color());
                            self.stream.push_str("f\nQ\n");
                        }
                        (None, Some(st)) => {
                            self.apply_stroke_style(st);
                            self.stream.push_str("S\nQ\n");
                        }
                        (None, None) => self.stream.push_str("n\nQ\n"),
                    }
                }
                DrawCmd::TextBox(tb) => self.emit_text_box(tb),
                DrawCmd::Table(tbl) => self.emit_table(tbl),
                DrawCmd::Image(img) => self.emit_image(img),
                DrawCmd::PushClip(r) => {
                    self.stream.push_str("q\n");
                    self.emit_rounded_rect_path(*r, 0.0);
                    self.stream.push_str("W n\n");
                }
                DrawCmd::PopClip => {
                    self.stream.push_str("Q\n");
                }
                DrawCmd::GroupStart { .. } | DrawCmd::GroupEnd => {}
            }
        }
    }

    fn emit_image(&mut self, img: &ImageCmd) {
        let (dest, (u0, v0, u1, v1)) =
            compute_image_fit(img.rect, img.pixel_w, img.pixel_h, img.fit);
        if dest.w <= 0.5 || dest.h <= 0.5 {
            return;
        }
        if let Some(sh) = img.shadow {
            self.emit_rect(dest, img.radius, None, None, Some(sh));
        }

        let key = (img.bytes.len() as u64, crc32(&img.bytes));
        let entry = if let Some(existing) = self.image_registry.get(&key) {
            Some(existing.clone())
        } else {
            let obj_id_opt = match img.format {
                ImageFormat::Jpeg => {
                    let mut body = Vec::with_capacity(img.bytes.len() + 160);
                    let head = format!(
                        "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
                        img.pixel_w,
                        img.pixel_h,
                        img.bytes.len()
                    );
                    body.extend_from_slice(head.as_bytes());
                    body.extend_from_slice(&img.bytes);
                    body.extend_from_slice(b"\nendstream");
                    Some(self.pdf.push_obj(body))
                }
                ImageFormat::Png => {
                    if let Ok(dec) = decode_png_rgba(&img.bytes) {
                        let px_count = (dec.width as usize) * (dec.height as usize);
                        let mut rgb = Vec::with_capacity(px_count * 3);
                        let mut alpha = Vec::with_capacity(px_count);
                        let mut has_alpha = false;
                        for px in dec.rgba.as_chunks::<4>().0 {
                            rgb.push(px[0]);
                            rgb.push(px[1]);
                            rgb.push(px[2]);
                            alpha.push(px[3]);
                            if px[3] < 255 {
                                has_alpha = true;
                            }
                        }
                        let smask_clause = if has_alpha {
                            let sm_id = self.pdf.push_stream(
                                &format!(
                                    "/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceGray /BitsPerComponent 8",
                                    dec.width, dec.height
                                ),
                                &alpha,
                            );
                            format!(" /SMask {sm_id} 0 R")
                        } else {
                            String::new()
                        };
                        let img_id = self.pdf.push_stream(
                            &format!(
                                "/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8{smask_clause}",
                                dec.width, dec.height
                            ),
                            &rgb,
                        );
                        Some(img_id)
                    } else {
                        None
                    }
                }
            };
            obj_id_opt.map(|oid| {
                let name = format!("Im{}", self.image_registry.len() + 1);
                let pair = (name, oid);
                self.image_registry.insert(key, pair.clone());
                pair
            })
        };

        if let Some((name, obj_id)) = entry {
            self.xobjects.insert(name.clone(), obj_id);
            let du = (u1 - u0).max(1e-4);
            let dv = (v1 - v0).max(1e-4);
            let full_w = dest.w / du;
            let full_h = dest.h / dv;
            let tx = dest.x - u0 * full_w;
            let ty = self.y(dest.bottom()) - (1.0 - v1) * full_h;

            self.stream.push_str("q\n");
            self.emit_rounded_rect_path(dest, img.radius);
            self.stream.push_str("W n\n");
            self.ensure_alpha(255);
            let _ = writeln!(
                self.stream,
                "{full_w:.2} 0 0 {full_h:.2} {tx:.2} {ty:.2} cm\n/{name} Do\nQ"
            );
        }

        if let Some(st) = &img.border {
            self.emit_rect(dest, img.radius, None, Some(st), None);
        }
    }
}

fn escape_pdf_literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            '\\' => out.push_str("\\\\"),
            c if c.is_ascii() && !c.is_ascii_control() => out.push(c),
            _ => out.push(' '),
        }
    }
    out
}

fn encode_pdf_utf16_hex(s: &str) -> String {
    let mut out = String::from("<FEFF");
    for u in s.encode_utf16() {
        let _ = write!(out, "{u:04X}");
    }
    out.push('>');
    out
}

fn format_font_res(embedded_fonts: &BTreeMap<FontSlot, EmbeddedFont>) -> String {
    let mut font_res = String::from("<< ");
    for ef in embedded_fonts.values() {
        let _ = write!(font_res, "/{} {} 0 R ", ef.pdf_name, ef.obj_id);
    }
    font_res.push_str(">>");
    font_res
}

fn format_resource_extras(
    ext_gstates: &BTreeMap<u8, (String, u32)>,
    shadings: &[(String, u32)],
    xobjects: &BTreeMap<String, u32>,
) -> String {
    let mut out = String::new();
    if !ext_gstates.is_empty() {
        out.push_str(" /ExtGState << ");
        for (name, id) in ext_gstates.values() {
            let _ = write!(out, "/{name} {id} 0 R ");
        }
        out.push_str(">>");
    }
    if !shadings.is_empty() {
        out.push_str(" /Shading << ");
        for (name, id) in shadings {
            let _ = write!(out, "/{name} {id} 0 R ");
        }
        out.push_str(">>");
    }
    if !xobjects.is_empty() {
        out.push_str(" /XObject << ");
        for (name, id) in xobjects {
            let _ = write!(out, "/{name} {id} 0 R ");
        }
        out.push_str(">>");
    }
    out
}

fn finalize_pdf_document(
    mut pdf: PdfBuilder,
    catalog_id: u32,
    pages_id: u32,
    page_ids: &[u32],
    scene: &Scene,
    subject_fallback: Option<&str>,
) -> Vec<u8> {
    let kids: Vec<String> = page_ids.iter().map(|id| format!("{id} 0 R")).collect();
    let pages_dict = format!(
        "<< /Type /Pages /Count {} /Kids [{}] >>",
        page_ids.len(),
        kids.join(" ")
    );
    pdf.set(pages_id, pages_dict.into_bytes());

    let mut outlines_entry = String::new();
    if !page_ids.is_empty() {
        let outline_root = pdf.alloc();
        let mut item_ids = Vec::with_capacity(page_ids.len());
        for _ in page_ids {
            item_ids.push(pdf.alloc());
        }
        for (i, (&item_id, &pid)) in item_ids.iter().zip(page_ids).enumerate() {
            let page_title = if scene.pages[i].title.is_empty() {
                format!("Page {}", i + 1)
            } else {
                scene.pages[i].title.clone()
            };
            let title_hex = encode_pdf_utf16_hex(&page_title);
            let mut item = format!(
                "<< /Title {title_hex} /Parent {outline_root} 0 R /Dest [{pid} 0 R /Fit]"
            );
            if i > 0 {
                let _ = write!(item, " /Prev {} 0 R", item_ids[i - 1]);
            }
            if i + 1 < item_ids.len() {
                let _ = write!(item, " /Next {} 0 R", item_ids[i + 1]);
            }
            item.push_str(" >>");
            pdf.set(item_id, item.into_bytes());
        }
        let root_dict = format!(
            "<< /Type /Outlines /First {} 0 R /Last {} 0 R /Count {} >>",
            item_ids[0],
            item_ids[item_ids.len() - 1],
            item_ids.len()
        );
        pdf.set(outline_root, root_dict.into_bytes());
        outlines_entry = format!(" /Outlines {outline_root} 0 R");
    }

    let catalog = format!("<< /Type /Catalog /Pages {pages_id} 0 R{outlines_entry} >>");
    pdf.set(catalog_id, catalog.into_bytes());

    let mut info = format!(
        "<< /Title {} /Author {} /Creator (KernDeck Pure-Rust Typesetting Engine) /Producer (KernDeck PDF 1.7)",
        encode_pdf_utf16_hex(&scene.title),
        encode_pdf_utf16_hex(&scene.author),
    );
    let subj = if !scene.subject.is_empty() {
        Some(scene.subject.as_str())
    } else {
        subject_fallback
    };
    if let Some(s) = subj {
        let _ = write!(info, " /Subject {}", encode_pdf_utf16_hex(s));
    }
    if !scene.keywords.is_empty() {
        let _ = write!(info, " /Keywords {}", encode_pdf_utf16_hex(&scene.keywords));
    }
    info.push_str(" >>");
    let info_id = pdf.push_obj(info.into_bytes());

    pdf.finish(catalog_id, info_id)
}

pub fn render_scene_pdf(scene: &Scene, fonts: &FontRegistry) -> Result<Vec<u8>, String> {
    let mut pdf = PdfBuilder::new();
    let catalog_id = pdf.alloc();
    let pages_id = pdf.alloc();

    let usage = FontUsage::collect(scene, fonts);
    let (embedded_fonts, _fallback) = embed_fonts(&mut pdf, &usage, fonts);
    let font_res = format_font_res(&embedded_fonts);

    let page_ids: Vec<u32> = (0..scene.pages.len()).map(|_| pdf.alloc()).collect();
    let mut image_registry: BTreeMap<(u64, u32), (String, u32)> = BTreeMap::new();
    for (page_idx, page) in scene.pages.iter().enumerate() {
        let (content_bytes, ext_gstates, shadings, xobjects) = {
            let mut em = PageEmitter::new(
                page.size.h,
                fonts,
                &embedded_fonts,
                &mut pdf,
                &mut image_registry,
            );
            em.emit_page(page);
            (
                em.stream.into_bytes(),
                em.ext_gstates,
                em.shadings,
                em.xobjects,
            )
        };

        let content_id = pdf.push_stream("", &content_bytes);
        let res_extras = format_resource_extras(&ext_gstates, &shadings, &xobjects);

        // Native PDF Link Annotations (both external URIs and clickable internal TOC jumps!)
        let mut annot_ids = Vec::new();
        for ann in &page.annotations {
            let x0 = ann.rect.x;
            let x1 = ann.rect.right();
            let y0 = page.size.h - ann.rect.bottom();
            let y1 = page.size.h - ann.rect.y;
            let dict = match &ann.action {
                LinkAction::Uri(uri) => format!(
                    "<< /Type /Annot /Subtype /Link /Rect [{x0:.2} {y0:.2} {x1:.2} {y1:.2}] /Border [0 0 0] /A << /S /URI /URI ({}) >> >>",
                    escape_pdf_literal(uri)
                ),
                LinkAction::GoToPage(target_idx) => {
                    if let Some(&target_pid) = page_ids.get(*target_idx) {
                        format!(
                            "<< /Type /Annot /Subtype /Link /Rect [{x0:.2} {y0:.2} {x1:.2} {y1:.2}] /Border [0 0 0] /Dest [{target_pid} 0 R /Fit] >>"
                        )
                    } else {
                        continue;
                    }
                }
            };
            annot_ids.push(pdf.push_obj(dict.into_bytes()));
        }
        let annots_entry = if annot_ids.is_empty() {
            String::new()
        } else {
            let refs: Vec<String> = annot_ids.iter().map(|id| format!("{id} 0 R")).collect();
            format!(" /Annots [{}]", refs.join(" "))
        };

        let page_dict = format!(
            "<< /Type /Page /Parent {pages_id} 0 R /MediaBox [0 0 {:.2} {:.2}] /Resources << /Font {font_res}{res_extras} >> /Contents {content_id} 0 R{annots_entry} >>",
            page.size.w, page.size.h
        );
        pdf.set(page_ids[page_idx], page_dict.into_bytes());
    }

    Ok(finalize_pdf_document(pdf, catalog_id, pages_id, &page_ids, scene, None))
}

struct HandoutLayout {
    pre_cmds: Vec<DrawCmd>,
    post_cmds: Vec<DrawCmd>,
    frame: Rect,
    scale: f32,
}

fn handout_style(weight: FontWeight, size_pt: f32, line_height: f32, color: Color) -> TextStyle {
    TextStyle {
        family: FontFamily::Sans,
        weight,
        size_pt,
        line_height,
        color,
        ..TextStyle::default()
    }
}

fn handout_textbox(
    fonts: &FontRegistry,
    text: &str,
    style: TextStyle,
    rect: Rect,
    align: TextAlign,
    bg_color: Color,
) -> (DrawCmd, f32) {
    let m = layout_text(
        fonts,
        text,
        style,
        rect.w,
        align,
        Point::new(rect.x, rect.y),
        false,
    );
    let h = m.height;
    let cmd = DrawCmd::TextBox(TextBoxCmd {
        rect: Rect::new(rect.x, rect.y, rect.w, h.max(rect.h)),
        align,
        lines: m.lines,
        paragraphs: text.lines().map(str::to_string).collect(),
        style,
        bg_color,
        link_uri: None,
    });
    (cmd, h)
}

fn build_handout_layout(
    scene: &Scene,
    page: &PageScene,
    page_idx: usize,
    total_pages: usize,
    fonts: &FontRegistry,
    page_w: f32,
    page_h: f32,
) -> HandoutLayout {
    let margin = 36.0_f32;
    let usable_w = page_w - margin * 2.0;

    let white = Color::WHITE;
    let ink = Color::rgb(15, 23, 42);
    let body_ink = Color::rgb(30, 41, 59);
    let muted = Color::rgb(100, 116, 139);
    let border = Color::rgb(203, 213, 225);
    let rule = Color::rgb(226, 232, 240);
    let card_bg = Color::rgb(248, 250, 252);
    let accent = Color::ensure_wcag_contrast(scene.theme.accents[0], white, 4.5);

    let mut pre_cmds = Vec::new();
    let mut post_cmds = Vec::new();

    // 1. Header bar (Document title + Slide N / Total)
    let hdr_title = if scene.title.is_empty() {
        "KernDeck Presenter Handout"
    } else {
        scene.title.as_str()
    };
    let (hdr_left, _) = handout_textbox(
        fonts,
        hdr_title,
        handout_style(FontWeight::SemiBold, 9.5, 1.2, muted),
        Rect::new(margin, 26.0, usable_w * 0.72, 14.0),
        TextAlign::Left,
        white,
    );
    pre_cmds.push(hdr_left);

    let slide_counter = format!("Slide {:02} / {:02}", page_idx + 1, total_pages);
    let (hdr_right, _) = handout_textbox(
        fonts,
        &slide_counter,
        handout_style(FontWeight::Bold, 9.5, 1.2, accent),
        Rect::new(margin + usable_w * 0.72, 26.0, usable_w * 0.28, 14.0),
        TextAlign::Right,
        white,
    );
    pre_cmds.push(hdr_right);

    pre_cmds.push(DrawCmd::Line {
        x1: margin,
        y1: 48.0,
        x2: page_w - margin,
        y2: 48.0,
        stroke: Stroke::solid(rule, 0.75),
    });

    // 2. Framed upper-half vector slide viewport (exact aspect ratio)
    let max_frame_h = 296.0_f32;
    let scale = (usable_w / page.size.w.max(1.0)).min(max_frame_h / page.size.h.max(1.0));
    let fw = page.size.w * scale;
    let fh = page.size.h * scale;
    let fx = margin + (usable_w - fw) * 0.5;
    let fy = 62.0_f32;
    let frame = Rect::new(fx, fy, fw, fh);

    // Subtle elevation shadow beneath slide viewport
    pre_cmds.push(DrawCmd::Rect {
        rect: frame,
        radius: 2.0,
        fill: Some(Fill::Solid(white)),
        stroke: None,
        shadow: Some(Shadow {
            dx: 0.0,
            dy: 4.0,
            blur: 10.0,
            color: Color::rgba(15, 23, 42, 28),
        }),
    });

    // Crisp hairline border on top of Form XObject
    post_cmds.push(DrawCmd::Rect {
        rect: frame,
        radius: 0.0,
        fill: None,
        stroke: Some(Stroke::solid(border, 0.9)),
        shadow: None,
    });

    // 3. Lower-half Slide Title & optional Transition pill
    let title_y = frame.bottom() + 24.0;
    let slide_title = if page.title.is_empty() {
        format!("Slide {}", page_idx + 1)
    } else {
        page.title.clone()
    };
    let has_tr = page.transition != SlideTransition::None;
    let title_w = if has_tr { usable_w - 116.0 } else { usable_w - 14.0 };

    let (title_cmd, title_h) = handout_textbox(
        fonts,
        &slide_title,
        handout_style(FontWeight::Bold, 13.5, 1.28, ink),
        Rect::new(margin + 12.0, title_y, title_w, 18.0),
        TextAlign::Left,
        white,
    );
    post_cmds.push(DrawCmd::Rect {
        rect: Rect::new(margin, title_y + 1.0, 3.5, title_h.clamp(16.0, 38.0)),
        radius: 1.5,
        fill: Some(Fill::Solid(accent)),
        stroke: None,
        shadow: None,
    });
    post_cmds.push(title_cmd);

    if has_tr {
        let badge_w = 96.0_f32;
        let badge_rect = Rect::new(page_w - margin - badge_w, title_y + 1.0, badge_w, 18.0);
        let tint = accent.lerp(white, 0.88);
        post_cmds.push(DrawCmd::Rect {
            rect: badge_rect,
            radius: 9.0,
            fill: Some(Fill::Solid(tint)),
            stroke: Some(Stroke::solid(accent.with_alpha(0.30), 0.6)),
            shadow: None,
        });
        let (tr_cmd, _) = handout_textbox(
            fonts,
            &format!("Transition: {}", page.transition.as_str()),
            handout_style(FontWeight::SemiBold, 8.0, 1.2, accent),
            Rect::new(badge_rect.x + 4.0, badge_rect.y + 4.0, badge_rect.w - 8.0, 12.0),
            TextAlign::Center,
            tint,
        );
        post_cmds.push(tr_cmd);
    }

    // 4. Structured Speaker Notes section
    let sec_y = title_y + title_h + 14.0;
    let mut sec_st = handout_style(FontWeight::Bold, 8.5, 1.2, accent);
    sec_st.letter_spacing = 0.8;
    let (sec_cmd, _) = handout_textbox(
        fonts,
        "SPEAKER NOTES",
        sec_st,
        Rect::new(margin, sec_y, 200.0, 12.0),
        TextAlign::Left,
        white,
    );
    post_cmds.push(sec_cmd);

    let card_top = sec_y + 18.0;
    let footer_y = page_h - 34.0;
    let card_bottom = footer_y - 16.0;
    let card_rect = Rect::new(margin, card_top, usable_w, (card_bottom - card_top).max(80.0));

    post_cmds.push(DrawCmd::Rect {
        rect: card_rect,
        radius: 6.0,
        fill: Some(Fill::Solid(card_bg)),
        stroke: Some(Stroke::solid(rule, 0.85)),
        shadow: None,
    });

    let pad = 16.0_f32;
    let inner_x = card_rect.x + pad;
    let inner_w = card_rect.w - pad * 2.0;
    let inner_top = card_rect.y + pad;
    let inner_max_h = (card_rect.h - pad * 2.0).max(40.0);

    let notes_str = page.notes.as_deref().map(str::trim).unwrap_or("");
    let rule_start_y = if !notes_str.is_empty() {
        let mut chosen_cmd = None;
        let mut chosen_h = 0.0_f32;
        for &(sz, lh) in &[(10.5_f32, 1.55_f32), (9.5, 1.45), (8.5, 1.38)] {
            let (cmd, h) = handout_textbox(
                fonts,
                notes_str,
                handout_style(FontWeight::Regular, sz, lh, body_ink),
                Rect::new(inner_x, inner_top, inner_w, inner_max_h),
                TextAlign::Left,
                card_bg,
            );
            chosen_cmd = Some(cmd);
            chosen_h = h;
            if h <= inner_max_h {
                break;
            }
        }
        if let Some(cmd) = chosen_cmd {
            post_cmds.push(cmd);
        }
        inner_top + chosen_h + 22.0
    } else {
        let mut ph_st = handout_style(FontWeight::Regular, 9.5, 1.4, muted);
        ph_st.italic = true;
        let (ph_cmd, ph_h) = handout_textbox(
            fonts,
            "No speaker notes attached to this slide. Use the ruled area below for presenter annotations.",
            ph_st,
            Rect::new(inner_x, inner_top, inner_w, 24.0),
            TextAlign::Left,
            card_bg,
        );
        post_cmds.push(ph_cmd);
        inner_top + ph_h + 18.0
    };

    // Subtle ruled lines below speaker notes for live annotations
    let mut ly = rule_start_y;
    let rule_limit = card_rect.bottom() - pad + 2.0;
    while ly <= rule_limit {
        post_cmds.push(DrawCmd::Line {
            x1: inner_x,
            y1: ly,
            x2: inner_x + inner_w,
            y2: ly,
            stroke: Stroke::solid(rule, 0.55),
        });
        ly += 24.0;
    }

    // 5. Bottom footer bar
    post_cmds.push(DrawCmd::Line {
        x1: margin,
        y1: footer_y - 4.0,
        x2: page_w - margin,
        y2: footer_y - 4.0,
        stroke: Stroke::solid(rule, 0.65),
    });
    let left_foot = if scene.author.is_empty() {
        "KernDeck Presenter Handout"
    } else {
        scene.author.as_str()
    };
    let (fl_cmd, _) = handout_textbox(
        fonts,
        left_foot,
        handout_style(FontWeight::Regular, 8.5, 1.2, muted),
        Rect::new(margin, footer_y + 2.0, usable_w * 0.70, 12.0),
        TextAlign::Left,
        white,
    );
    post_cmds.push(fl_cmd);

    let (fr_cmd, _) = handout_textbox(
        fonts,
        &format!("Page {} of {}", page_idx + 1, total_pages),
        handout_style(FontWeight::SemiBold, 8.5, 1.2, muted),
        Rect::new(margin + usable_w * 0.70, footer_y + 2.0, usable_w * 0.30, 12.0),
        TextAlign::Right,
        white,
    );
    post_cmds.push(fr_cmd);

    HandoutLayout {
        pre_cmds,
        post_cmds,
        frame,
        scale,
    }
}

/// Compile a portrait A4 vector PDF 1.7 Presenter Handout with each slide framed on the upper
/// half (lossless PDF Form XObject) and structured Speaker Notes + ruled annotation lines below.
pub fn render_handout_pdf(scene: &Scene, fonts: &FontRegistry) -> Result<Vec<u8>, String> {
    let page_w = 595.28_f32;
    let page_h = 841.89_f32;
    let total = scene.pages.len().max(1);

    let layouts: Vec<HandoutLayout> = scene
        .pages
        .iter()
        .enumerate()
        .map(|(i, p)| build_handout_layout(scene, p, i, total, fonts, page_w, page_h))
        .collect();

    // Collect glyph usage across BOTH slide content AND handout chrome/speaker notes!
    let mut usage = FontUsage::collect(scene, fonts);
    for l in &layouts {
        usage.scan_commands(&l.pre_cmds, fonts);
        usage.scan_commands(&l.post_cmds, fonts);
    }

    let mut pdf = PdfBuilder::new();
    let catalog_id = pdf.alloc();
    let pages_id = pdf.alloc();
    let (embedded_fonts, _fallback) = embed_fonts(&mut pdf, &usage, fonts);
    let font_res = format_font_res(&embedded_fonts);

    let page_ids: Vec<u32> = (0..scene.pages.len()).map(|_| pdf.alloc()).collect();
    let mut image_registry: BTreeMap<(u64, u32), (String, u32)> = BTreeMap::new();

    for (page_idx, (page, layout)) in scene.pages.iter().zip(&layouts).enumerate() {
        // 1. Emit the full lossless vector slide as a PDF Form XObject.
        let (slide_stream, s_gs, s_sh, s_xo) = {
            let mut em = PageEmitter::new(
                page.size.h,
                fonts,
                &embedded_fonts,
                &mut pdf,
                &mut image_registry,
            );
            em.emit_page(page);
            (
                em.stream.into_bytes(),
                em.ext_gstates,
                em.shadings,
                em.xobjects,
            )
        };
        let s_res_extras = format_resource_extras(&s_gs, &s_sh, &s_xo);
        let form_dict = format!(
            "/Type /XObject /Subtype /Form /FormType 1 /BBox [0 0 {:.2} {:.2}] /Resources << /Font {font_res}{s_res_extras} >>",
            page.size.w, page.size.h
        );
        let slide_form_id = pdf.push_stream(&form_dict, &slide_stream);

        // 2. Emit the A4 handout page combining header/shadow + scaled vector Form XObject + Speaker Notes panel.
        let (content_bytes, ext_gstates, shadings, xobjects) = {
            let mut em = PageEmitter::new(
                page_h,
                fonts,
                &embedded_fonts,
                &mut pdf,
                &mut image_registry,
            );
            em.emit_rect(
                Rect::new(0.0, 0.0, page_w, page_h),
                0.0,
                Some(&Fill::Solid(Color::WHITE)),
                None,
                None,
            );
            em.emit_commands(&layout.pre_cmds);

            let f = layout.frame;
            let pdf_bot = page_h - f.bottom();
            em.xobjects.insert("SLIDE".to_string(), slide_form_id);
            let _ = writeln!(
                em.stream,
                "q\n{:.2} {pdf_bot:.2} {:.2} {:.2} re W n\n{:.6} 0 0 {:.6} {:.2} {pdf_bot:.2} cm\n/SLIDE Do\nQ",
                f.x, f.w, f.h, layout.scale, layout.scale, f.x
            );

            em.emit_commands(&layout.post_cmds);
            (
                em.stream.into_bytes(),
                em.ext_gstates,
                em.shadings,
                em.xobjects,
            )
        };

        let content_id = pdf.push_stream("", &content_bytes);
        let res_extras = format_resource_extras(&ext_gstates, &shadings, &xobjects);
        let page_dict = format!(
            "<< /Type /Page /Parent {pages_id} 0 R /MediaBox [0 0 {page_w:.2} {page_h:.2}] /Resources << /Font {font_res}{res_extras} >> /Contents {content_id} 0 R >>"
        );
        pdf.set(page_ids[page_idx], page_dict.into_bytes());
    }

    Ok(finalize_pdf_document(
        pdf,
        catalog_id,
        pages_id,
        &page_ids,
        scene,
        Some("Presenter Handout"),
    ))
}
