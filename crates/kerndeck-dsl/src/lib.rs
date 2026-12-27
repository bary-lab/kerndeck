pub mod ast;
pub mod csv;
pub mod markdown;
pub mod math;
pub mod parser;
pub mod serializer;
pub mod spec;

pub use ast::*;
pub use csv::{parse_csv_rows, populate_chart_from_csv, populate_table_from_csv};
pub use markdown::{parse_auto, parse_markdown};
pub use math::{render_inline_math, render_latex_expr};
pub use parser::{ParseError, parse_document};
pub use serializer::serialize_document;
pub use spec::DSL_SPEC;

use std::path::Path;

/// Resolve external `data="file.csv"` references (relative to `doc.base_dir`) and render
/// inline `$...$` LaTeX math across all prose nodes in a `Document`.
pub fn resolve_document_assets(doc: &mut Document) {
    let base = doc.base_dir.clone();
    for slide in &mut doc.slides {
        slide.title = render_inline_math(&slide.title);
        slide.subtitle = render_inline_math(&slide.subtitle);
        resolve_nodes(&mut slide.body, base.as_deref());
    }
    resolve_nodes(&mut doc.flow_blocks, base.as_deref());
}

fn resolve_nodes(nodes: &mut [Node], base_dir: Option<&str>) {
    for node in nodes {
        match node {
            Node::Row { children, .. }
            | Node::Col { children, .. }
            | Node::Grid { children, .. } => resolve_nodes(children, base_dir),
            Node::Card(c) => resolve_nodes(&mut c.children, base_dir),
            Node::Text(t) => t.text = render_inline_math(&t.text),
            Node::Bullets(b) => {
                for it in &mut b.items {
                    *it = render_inline_math(it);
                }
            }
            Node::Callout(c) => c.text = render_inline_math(&c.text),
            Node::Quote(q) => q.text = render_inline_math(&q.text),
            Node::Footnote(f) => f.text = render_inline_math(&f.text),
            Node::Chart(ch) => {
                if ch.series.is_empty()
                    && let Some(dp) = &ch.data_path
                    && let Some(raw) = read_relative(dp, base_dir)
                {
                    populate_chart_from_csv(ch, &raw);
                }
            }
            Node::Table(tbl) => {
                if tbl.headers.is_empty()
                    && tbl.rows.is_empty()
                    && let Some(dp) = &tbl.data_path
                    && let Some(raw) = read_relative(dp, base_dir)
                {
                    populate_table_from_csv(tbl, &raw);
                }
            }
            _ => {}
        }
    }
}

fn read_relative(rel: &str, base_dir: Option<&str>) -> Option<String> {
    let p = Path::new(rel);
    let full = if p.is_absolute() {
        p.to_path_buf()
    } else if let Some(b) = base_dir {
        Path::new(b).join(p)
    } else {
        p.to_path_buf()
    };
    std::fs::read_to_string(full).ok()
}
