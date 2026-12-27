pub mod brand;
pub mod color;
pub mod compress;
pub mod geom;
pub mod html_deck;
pub mod image;
pub mod json;
pub mod scene;
pub mod svg;
pub mod xml;

pub use brand::BrandTheme;
pub use color::Color;
pub use geom::{Edges, PageSize, Point, Rect, Size};
pub use html_deck::render_scene_html;
pub use image::{DecodedImage, ImageFit, ImageFormat, ImageInfo, compute_image_fit, decode_png_rgba, inspect_image_bytes};
pub use scene::{
    DocKind, DrawCmd, Fill, FontFamily, FontWeight, Gradient, ImageCmd, LinkAction, NativeChart,
    NativeChartKind, NativeChartSeries, PageAnnotation, PageScene, PathOp, PositionedLine,
    PositionedSpan, Scene, SceneTheme, SemanticBox, SemanticKind, Shadow, ShapeKind,
    SlideTransition, Stroke, TableCellRender, TableCmd, TextAlign, TextBoxCmd, TextStyle,
};
pub use svg::{render_page_svg, render_scene_svgs};
