//! Abstract Syntax Tree for KernDeck's compact declarative `.kd` DSL.

use kerndeck_core::{BrandTheme, DocKind, ImageFit, PageSize, SlideTransition, TextAlign};

#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    pub kind: DocKind,
    pub theme: String,
    pub page_size: PageSize,
    pub title: String,
    pub subtitle: String,
    pub author: String,
    pub subject: String,
    pub keywords: String,
    pub footer: String,
    pub logo: Option<String>,
    pub accent_override: Option<String>,
    pub font_scale: f32,
    pub margin_override: Option<f32>,
    pub transition: SlideTransition,
    /// Optional base directory for resolving relative `image "..."` / `.kdtheme` paths (not serialized).
    pub base_dir: Option<String>,
    /// Optional runtime corporate brand override (e.g. CLI `--brand company.pptx`, not serialized).
    pub brand_override: Option<BrandTheme>,
    pub slides: Vec<SlideNode>,
    /// Optional flowing sections for multi-page research reports (auto-paginated).
    pub flow_blocks: Vec<Node>,
}

impl Default for Document {
    fn default() -> Self {
        Self {
            kind: DocKind::Deck,
            theme: "executive".to_string(),
            page_size: PageSize::Slide16x9,
            title: String::new(),
            subtitle: String::new(),
            author: String::new(),
            subject: String::new(),
            keywords: String::new(),
            footer: String::new(),
            logo: None,
            accent_override: None,
            font_scale: 1.0,
            margin_override: None,
            transition: SlideTransition::None,
            base_dir: None,
            brand_override: None,
            slides: Vec::new(),
            flow_blocks: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlideVariant {
    Standard,
    Cover,
    Section,
    Hero,
    Closing,
}

impl SlideVariant {
    pub fn as_str(self) -> &'static str {
        match self {
            SlideVariant::Standard => "standard",
            SlideVariant::Cover => "cover",
            SlideVariant::Section => "section",
            SlideVariant::Hero => "hero",
            SlideVariant::Closing => "closing",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "standard" | "content" | "page" => Some(SlideVariant::Standard),
            "cover" | "title" => Some(SlideVariant::Cover),
            "section" | "divider" => Some(SlideVariant::Section),
            "hero" => Some(SlideVariant::Hero),
            "closing" | "end" | "thanks" => Some(SlideVariant::Closing),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlideNode {
    pub variant: SlideVariant,
    pub title: String,
    pub subtitle: String,
    pub kicker: String,
    pub meta: String,
    pub bg_override: Option<String>,
    pub bg_image: Option<String>,
    pub font_scale: f32,
    pub gap: f32,
    pub notes: Option<String>,
    pub transition: Option<SlideTransition>,
    pub body: Vec<Node>,
}

impl Default for SlideNode {
    fn default() -> Self {
        Self {
            variant: SlideVariant::Standard,
            title: String::new(),
            subtitle: String::new(),
            kicker: String::new(),
            meta: String::new(),
            bg_override: None,
            bg_image: None,
            font_scale: 1.0,
            gap: 14.0,
            notes: None,
            transition: None,
            body: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Default,
    Accent,
    Positive,
    Warning,
    Danger,
    Neutral,
    Soft,
    Dark,
    Outline,
}

impl Tone {
    pub fn parse(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "accent" | "primary" | "info" | "blue" => Tone::Accent,
            "positive" | "success" | "green" => Tone::Positive,
            "warning" | "amber" | "orange" => Tone::Warning,
            "danger" | "negative" | "red" => Tone::Danger,
            "neutral" | "muted" => Tone::Neutral,
            "soft" | "subtle" => Tone::Soft,
            "dark" | "inverted" => Tone::Dark,
            "outline" | "ghost" => Tone::Outline,
            _ => Tone::Default,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Tone::Default => "default",
            Tone::Accent => "accent",
            Tone::Positive => "positive",
            Tone::Warning => "warning",
            Tone::Danger => "danger",
            Tone::Neutral => "neutral",
            Tone::Soft => "soft",
            Tone::Dark => "dark",
            Tone::Outline => "outline",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlexAlign {
    Stretch,
    Start,
    Center,
    End,
}

impl FlexAlign {
    pub fn parse(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "start" | "top" | "left" => FlexAlign::Start,
            "center" | "middle" => FlexAlign::Center,
            "end" | "bottom" | "right" => FlexAlign::End,
            _ => FlexAlign::Stretch,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            FlexAlign::Stretch => "stretch",
            FlexAlign::Start => "start",
            FlexAlign::Center => "center",
            FlexAlign::End => "end",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChartKind {
    Bar,
    HBar,
    StackedBar,
    Line,
    Area,
    Pie,
    Donut,
    Waterfall,
    Scatter,
    Funnel,
    Radar,
}

impl ChartKind {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "bar" | "column" => Some(ChartKind::Bar),
            "hbar" | "horizontal_bar" | "horizontal-bar" => Some(ChartKind::HBar),
            "stacked" | "stacked_bar" | "stacked-bar" => Some(ChartKind::StackedBar),
            "line" => Some(ChartKind::Line),
            "area" => Some(ChartKind::Area),
            "pie" => Some(ChartKind::Pie),
            "donut" | "doughnut" => Some(ChartKind::Donut),
            "waterfall" | "bridge" => Some(ChartKind::Waterfall),
            "scatter" | "bubble" => Some(ChartKind::Scatter),
            "funnel" | "pipeline" => Some(ChartKind::Funnel),
            "radar" | "spider" => Some(ChartKind::Radar),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ChartKind::Bar => "bar",
            ChartKind::HBar => "hbar",
            ChartKind::StackedBar => "stacked",
            ChartKind::Line => "line",
            ChartKind::Area => "area",
            ChartKind::Pie => "pie",
            ChartKind::Donut => "donut",
            ChartKind::Waterfall => "waterfall",
            ChartKind::Scatter => "scatter",
            ChartKind::Funnel => "funnel",
            ChartKind::Radar => "radar",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChartSeries {
    pub name: String,
    pub color: Option<String>,
    pub values: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChartNode {
    pub kind: ChartKind,
    pub title: String,
    pub subtitle: String,
    pub unit: String,
    pub legend: bool,
    pub height: Option<f32>,
    pub grow: f32,
    pub data_path: Option<String>,
    pub labels: Vec<String>,
    pub series: Vec<ChartSeries>,
}

impl Default for ChartNode {
    fn default() -> Self {
        Self {
            kind: ChartKind::Bar,
            title: String::new(),
            subtitle: String::new(),
            unit: String::new(),
            legend: true,
            height: None,
            grow: 1.0,
            data_path: None,
            labels: Vec::new(),
            series: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct KpiNode {
    pub value: String,
    pub label: String,
    pub delta: String,
    pub sub: String,
    pub tone: Tone,
    pub spark: Vec<f64>,
    pub grow: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TableNode {
    pub title: String,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub is_matrix: bool,
    pub highlight_col: Option<usize>,
    pub compact: bool,
    pub grow: f32,
    pub data_path: Option<String>,
}

impl Default for TableNode {
    fn default() -> Self {
        Self {
            title: String::new(),
            headers: Vec::new(),
            rows: Vec::new(),
            is_matrix: false,
            highlight_col: None,
            compact: false,
            grow: 1.0,
            data_path: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MilestoneStatus {
    Done,
    Active,
    Next,
}

impl MilestoneStatus {
    pub fn parse(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "done" | "complete" | "completed" => MilestoneStatus::Done,
            "active" | "current" | "now" => MilestoneStatus::Active,
            _ => MilestoneStatus::Next,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            MilestoneStatus::Done => "done",
            MilestoneStatus::Active => "active",
            MilestoneStatus::Next => "next",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineItem {
    pub period: String,
    pub title: String,
    pub desc: String,
    pub status: MilestoneStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineNode {
    pub title: String,
    pub vertical: bool,
    pub grow: f32,
    pub items: Vec<TimelineItem>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlowStep {
    pub badge: String,
    pub title: String,
    pub desc: String,
    pub tag: String,
    pub tone: Tone,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlowNode {
    pub title: String,
    pub vertical: bool,
    pub grow: f32,
    pub steps: Vec<FlowStep>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiagramNode {
    pub title: String,
    pub source: String,
    pub height: Option<f32>,
    pub grow: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CodeNode {
    pub lang: String,
    pub title: String,
    pub code: String,
    pub size: Option<f32>,
    pub line_numbers: bool,
    pub highlight: Vec<usize>,
    pub start_line: usize,
    pub tone: Tone,
    pub grow: f32,
}

impl Default for CodeNode {
    fn default() -> Self {
        Self {
            lang: "text".to_string(),
            title: String::new(),
            code: String::new(),
            size: None,
            line_numbers: true,
            highlight: Vec::new(),
            start_line: 1,
            tone: Tone::Default,
            grow: 1.0,
        }
    }
}

/// Parse a compact 1-indexed line specification such as `"3, 5-7, 10..12"` into sorted unique line numbers.
pub fn parse_line_spec(spec: &str) -> Vec<usize> {
    let mut lines = Vec::new();
    for raw_part in spec.split([',', ';', ' ']) {
        let part = raw_part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some((a, b)) = part.split_once("..").or_else(|| part.split_once('-')) {
            if let (Ok(s), Ok(e)) = (a.trim().parse::<usize>(), b.trim().parse::<usize>())
                && s >= 1
                && e >= s
            {
                let end = e.min(s.saturating_add(500));
                for ln in s..=end {
                    lines.push(ln);
                }
            }
        } else if let Ok(n) = part.parse::<usize>()
            && n >= 1
        {
            lines.push(n);
        }
    }
    lines.sort_unstable();
    lines.dedup();
    lines
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextNode {
    pub text: String,
    pub heading_level: u8, // 0 = body text, 1 = h1, 2 = h2, 3 = h3
    pub size: Option<f32>,
    pub color: Option<String>,
    pub bold: bool,
    pub italic: bool,
    pub muted: bool,
    pub align: TextAlign,
    pub link: Option<String>,
    pub grow: f32,
}

impl Default for TextNode {
    fn default() -> Self {
        Self {
            text: String::new(),
            heading_level: 0,
            size: None,
            color: None,
            bold: false,
            italic: false,
            muted: false,
            align: TextAlign::Left,
            link: None,
            grow: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BulletsNode {
    pub items: Vec<String>,
    pub ordered: bool,
    pub size: Option<f32>,
    pub gap: Option<f32>,
    pub color: Option<String>,
    pub grow: f32,
}

impl Default for BulletsNode {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            ordered: false,
            size: None,
            gap: None,
            color: None,
            grow: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CardNode {
    pub title: String,
    pub subtitle: String,
    pub tag: String,
    pub icon: Option<String>,
    pub tone: Tone,
    pub padding: Option<f32>,
    pub gap: f32,
    pub grow: f32,
    pub children: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuoteNode {
    pub text: String,
    pub author: String,
    pub role: String,
    pub tone: Tone,
    pub grow: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProgressItem {
    pub label: String,
    pub value: f64,
    pub max: f64,
    pub display: String,
    pub tone: Tone,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProgressNode {
    pub title: String,
    pub grow: f32,
    pub items: Vec<ProgressItem>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CalloutNode {
    pub title: String,
    pub text: String,
    pub tone: Tone,
    pub grow: f32,
}

impl Default for CalloutNode {
    fn default() -> Self {
        Self {
            title: String::new(),
            text: String::new(),
            tone: Tone::Accent,
            grow: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImageNode {
    pub path: String,
    pub caption: String,
    pub fit: ImageFit,
    pub radius: Option<f32>,
    pub height: Option<f32>,
    pub grow: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TocNode {
    pub title: String,
    pub grow: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FootnoteNode {
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GanttTask {
    pub name: String,
    pub start: f32,
    pub end: f32,
    pub label: String,
    pub tone: Tone,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GanttNode {
    pub title: String,
    pub columns: Vec<String>,
    pub tasks: Vec<GanttTask>,
    pub grow: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SvgNode {
    pub source: String,
    pub caption: String,
    pub height: Option<f32>,
    pub grow: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BadgeNode {
    pub text: String,
    pub tone: Tone,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Row {
        gap: f32,
        align: FlexAlign,
        grow: f32,
        children: Vec<Node>,
    },
    Col {
        gap: f32,
        align: FlexAlign,
        grow: f32,
        children: Vec<Node>,
    },
    Grid {
        cols: usize,
        weights: Vec<f32>,
        gap: f32,
        grow: f32,
        children: Vec<Node>,
    },
    Card(CardNode),
    Text(TextNode),
    Bullets(BulletsNode),
    Kpi(KpiNode),
    Chart(ChartNode),
    Table(TableNode),
    Timeline(TimelineNode),
    Flow(FlowNode),
    Diagram(DiagramNode),
    Code(CodeNode),
    Image(ImageNode),
    Quote(QuoteNode),
    Progress(ProgressNode),
    Gantt(GanttNode),
    Svg(SvgNode),
    Toc(TocNode),
    Footnote(FootnoteNode),
    Callout(CalloutNode),
    Badge(BadgeNode),
    Divider,
    Spacer(f32),
}

impl Node {
    pub fn grow_factor(&self) -> f32 {
        match self {
            Node::Row { grow, .. }
            | Node::Col { grow, .. }
            | Node::Grid { grow, .. } => *grow,
            Node::Card(c) => c.grow,
            Node::Text(t) => t.grow,
            Node::Bullets(b) => b.grow,
            Node::Kpi(k) => k.grow,
            Node::Chart(c) => c.grow,
            Node::Table(t) => t.grow,
            Node::Timeline(t) => t.grow,
            Node::Flow(f) => f.grow,
            Node::Diagram(d) => d.grow,
            Node::Code(c) => c.grow,
            Node::Image(img) => img.grow,
            Node::Quote(q) => q.grow,
            Node::Progress(p) => p.grow,
            Node::Gantt(g) => g.grow,
            Node::Svg(sv) => sv.grow,
            Node::Toc(t) => t.grow,
            Node::Footnote(_) => 0.0,
            Node::Callout(c) => c.grow,
            Node::Badge(_) | Node::Divider | Node::Spacer(_) => 0.0,
        }
    }
}
