//! Unified Display List (`Scene`) shared across PNG, PDF, PPTX, and layout QA (`eval`).

use crate::color::Color;
use crate::geom::{Edges, Point, Rect, Size};
use crate::image::{ImageFit, ImageFormat};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocKind {
    Deck,
    Report,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontFamily {
    Sans,
    Serif,
    Mono,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FontWeight {
    Light = 300,
    Regular = 400,
    Medium = 500,
    SemiBold = 600,
    Bold = 700,
    Black = 800,
}

impl FontWeight {
    pub fn is_bold(self) -> bool {
        (self as u16) >= 600
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextStyle {
    pub family: FontFamily,
    pub weight: FontWeight,
    pub italic: bool,
    pub size_pt: f32,
    pub line_height: f32,
    pub letter_spacing: f32,
    pub color: Color,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            family: FontFamily::Sans,
            weight: FontWeight::Regular,
            italic: false,
            size_pt: 14.0,
            line_height: 1.4,
            letter_spacing: 0.0,
            color: Color::rgb(15, 23, 42),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Gradient {
    Linear {
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        stops: Vec<(f32, Color)>,
    },
    Radial {
        cx: f32,
        cy: f32,
        r: f32,
        stops: Vec<(f32, Color)>,
    },
}

impl Gradient {
    pub fn primary_color(&self) -> Color {
        let stops = match self {
            Gradient::Linear { stops, .. } | Gradient::Radial { stops, .. } => stops,
        };
        stops.first().map_or(Color::WHITE, |(_, c)| *c)
    }

    pub fn average_color(&self) -> Color {
        let stops = match self {
            Gradient::Linear { stops, .. } | Gradient::Radial { stops, .. } => stops,
        };
        if stops.is_empty() {
            return Color::WHITE;
        }
        if stops.len() == 1 {
            return stops[0].1;
        }
        stops[0].1.lerp(stops[stops.len() - 1].1, 0.5)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Fill {
    Solid(Color),
    Gradient(Gradient),
}

impl Fill {
    pub fn representative_color(&self) -> Color {
        match self {
            Fill::Solid(c) => *c,
            Fill::Gradient(g) => g.average_color(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stroke {
    pub color: Color,
    pub width: f32,
    pub dash: Option<Vec<f32>>,
}

impl Stroke {
    pub fn solid(color: Color, width: f32) -> Self {
        Self {
            color,
            width,
            dash: None,
        }
    }

    pub fn dashed(color: Color, width: f32, dash: Vec<f32>) -> Self {
        Self {
            color,
            width,
            dash: Some(dash),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shadow {
    pub dx: f32,
    pub dy: f32,
    pub blur: f32,
    pub color: Color,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PathOp {
    MoveTo(Point),
    LineTo(Point),
    QuadTo(Point, Point),
    CubicTo(Point, Point, Point),
    Close,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PositionedSpan {
    pub text: String,
    pub x: f32,
    pub y_baseline: f32,
    pub width: f32,
    pub style: TextStyle,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PositionedLine {
    pub spans: Vec<PositionedSpan>,
    pub x: f32,
    pub y_top: f32,
    pub y_baseline: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LinkAction {
    Uri(String),
    GoToPage(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub struct PageAnnotation {
    pub rect: Rect,
    pub action: LinkAction,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextBoxCmd {
    pub rect: Rect,
    pub align: TextAlign,
    pub lines: Vec<PositionedLine>,
    /// Original logical paragraphs (preserving explicit line breaks for native PPTX editability).
    pub paragraphs: Vec<String>,
    pub style: TextStyle,
    pub bg_color: Color,
    pub link_uri: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TableCellRender {
    pub text: String,
    pub text_box: TextBoxCmd,
    pub fill: Option<Color>,
    pub align: TextAlign,
    pub is_header: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TableCmd {
    pub rect: Rect,
    pub col_widths: Vec<f32>,
    pub row_heights: Vec<f32>,
    pub rows: Vec<Vec<TableCellRender>>,
    pub border_color: Color,
    pub border_width: f32,
    pub header_rows: usize,
    pub radius: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImageCmd {
    pub rect: Rect,
    pub radius: f32,
    pub fit: ImageFit,
    pub format: ImageFormat,
    pub pixel_w: u32,
    pub pixel_h: u32,
    pub bytes: Vec<u8>,
    pub border: Option<Stroke>,
    pub shadow: Option<Shadow>,
    pub alt: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SlideTransition {
    #[default]
    None,
    Fade,
    Push,
    Wipe,
}

impl SlideTransition {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "none" | "off" => Some(Self::None),
            "fade" => Some(Self::Fade),
            "push" => Some(Self::Push),
            "wipe" => Some(Self::Wipe),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Fade => "fade",
            Self::Push => "push",
            Self::Wipe => "wipe",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeKind {
    Diamond,
    Cylinder,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DrawCmd {
    Rect {
        rect: Rect,
        radius: f32,
        fill: Option<Fill>,
        stroke: Option<Stroke>,
        shadow: Option<Shadow>,
    },
    Shape {
        rect: Rect,
        kind: ShapeKind,
        fill: Option<Fill>,
        stroke: Option<Stroke>,
        shadow: Option<Shadow>,
    },
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        stroke: Stroke,
    },
    Polyline {
        points: Vec<Point>,
        stroke: Option<Stroke>,
        fill: Option<Fill>,
        closed: bool,
    },
    Circle {
        cx: f32,
        cy: f32,
        r: f32,
        fill: Option<Fill>,
        stroke: Option<Stroke>,
        shadow: Option<Shadow>,
    },
    ArcWedge {
        cx: f32,
        cy: f32,
        r_outer: f32,
        r_inner: f32,
        start_rad: f32,
        end_rad: f32,
        fill: Fill,
        stroke: Option<Stroke>,
    },
    Path {
        ops: Vec<PathOp>,
        fill: Option<Fill>,
        stroke: Option<Stroke>,
    },
    TextBox(TextBoxCmd),
    Table(TableCmd),
    Image(ImageCmd),
    PushClip(Rect),
    PopClip,
    GroupStart {
        id: String,
        label: String,
    },
    GroupEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SemanticKind {
    Title,
    Subtitle,
    Heading,
    Body,
    BulletList,
    Card,
    Kpi,
    Chart,
    Table,
    Timeline,
    CodeBlock,
    Callout,
    FlowDiagram,
    Image,
    Badge,
    Chrome,
    Container,
}

impl SemanticKind {
    pub fn as_str(self) -> &'static str {
        match self {
            SemanticKind::Title => "title",
            SemanticKind::Subtitle => "subtitle",
            SemanticKind::Heading => "heading",
            SemanticKind::Body => "body",
            SemanticKind::BulletList => "bullet_list",
            SemanticKind::Card => "card",
            SemanticKind::Kpi => "kpi",
            SemanticKind::Chart => "chart",
            SemanticKind::Table => "table",
            SemanticKind::Timeline => "timeline",
            SemanticKind::CodeBlock => "code_block",
            SemanticKind::Callout => "callout",
            SemanticKind::FlowDiagram => "flow_diagram",
            SemanticKind::Image => "image",
            SemanticKind::Badge => "badge",
            SemanticKind::Chrome => "chrome",
            SemanticKind::Container => "container",
        }
    }
}

/// Semantic bounding box emitted by layout for deterministic collision, overflow, margin, and WCAG audits.
#[derive(Debug, Clone, PartialEq)]
pub struct SemanticBox {
    pub id: String,
    pub kind: SemanticKind,
    /// Allocated layout frame.
    pub rect: Rect,
    /// Actual measured ink/content bounds (may exceed `rect` if overflow occurred!).
    pub content_rect: Rect,
    pub font_size_pt: Option<f32>,
    pub is_bold_text: bool,
    pub fg_color: Option<Color>,
    pub bg_color: Option<Color>,
    pub label: String,
    pub page_index: usize,
    /// Sibling-level boxes participate in mutual overlap detection; nested children do not collide with their parent container.
    pub overlap_group: u32,
    pub check_overlap: bool,
    pub check_margin: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeChartKind {
    Bar,
    HBar,
    StackedBar,
    Line,
    Area,
    Pie,
    Donut,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NativeChartSeries {
    pub name: String,
    pub color: Color,
    pub values: Vec<f64>,
}

/// Structured chart payload attached to `PageScene` so `--native-charts` can emit
/// genuine editable ISO/IEC 29500 DrawingML `<c:chartSpace>` charts in `.pptx`.
#[derive(Debug, Clone, PartialEq)]
pub struct NativeChart {
    pub group_id: String,
    pub rect: Rect,
    pub kind: NativeChartKind,
    pub title: String,
    pub unit: String,
    pub labels: Vec<String>,
    pub series: Vec<NativeChartSeries>,
    pub palette: Vec<Color>,
    pub show_legend: bool,
    pub show_values: bool,
    pub bg_color: Color,
    pub ink_color: Color,
    pub muted_color: Color,
    pub grid_color: Color,
}

#[derive(Debug, Clone)]
pub struct PageScene {
    pub index: usize,
    pub title: String,
    pub size: Size,
    pub margin: Edges,
    pub background: Fill,
    pub bg_base_color: Color,
    pub commands: Vec<DrawCmd>,
    pub boxes: Vec<SemanticBox>,
    pub annotations: Vec<PageAnnotation>,
    pub charts: Vec<NativeChart>,
    pub notes: Option<String>,
    pub transition: SlideTransition,
}

#[derive(Debug, Clone)]
pub struct SceneTheme {
    pub name: String,
    pub dk1: Color,
    pub lt1: Color,
    pub dk2: Color,
    pub lt2: Color,
    pub accents: [Color; 6],
    pub hlink: Color,
    pub heading_family: FontFamily,
    pub body_family: FontFamily,
}

#[derive(Debug, Clone)]
pub struct Scene {
    pub title: String,
    pub subtitle: String,
    pub author: String,
    pub subject: String,
    pub keywords: String,
    pub kind: DocKind,
    pub theme_name: String,
    pub theme: SceneTheme,
    pub pages: Vec<PageScene>,
}
