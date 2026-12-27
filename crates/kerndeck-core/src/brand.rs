//! Portable corporate brand theme schema (`.kdtheme` / JSON), extractable from any existing
//! `.pptx` corporate template via `kerndeck theme import <corp.pptx>`.

use crate::color::Color;
use crate::json::Json;
use crate::scene::FontFamily;

#[derive(Debug, Clone, PartialEq)]
pub struct BrandTheme {
    pub name: String,
    pub base: String,
    pub is_dark: bool,
    pub bg: String,
    pub surface: String,
    pub ink: String,
    pub accent: String,
    pub accent_secondary: String,
    pub chart_palette: Vec<String>,
    pub heading_family: FontFamily,
    pub body_family: FontFamily,
    pub footer: Option<String>,
    pub logo_path: Option<String>,
}

impl BrandTheme {
    pub fn to_json(&self) -> Json {
        let mut fields = vec![
            ("name", Json::str(&self.name)),
            ("base", Json::str(&self.base)),
            ("is_dark", Json::Bool(self.is_dark)),
            ("bg", Json::str(&self.bg)),
            ("surface", Json::str(&self.surface)),
            ("ink", Json::str(&self.ink)),
            ("accent", Json::str(&self.accent)),
            ("accent_secondary", Json::str(&self.accent_secondary)),
            (
                "chart_palette",
                Json::Array(self.chart_palette.iter().map(Json::str).collect()),
            ),
            ("heading_family", Json::str(family_to_str(self.heading_family))),
            ("body_family", Json::str(family_to_str(self.body_family))),
        ];
        if let Some(f) = &self.footer
            && !f.trim().is_empty()
        {
            fields.push(("footer", Json::str(f)));
        }
        if let Some(l) = &self.logo_path
            && !l.trim().is_empty()
        {
            fields.push(("logo_path", Json::str(l)));
        }
        Json::obj(fields)
    }

    pub fn from_json_str(src: &str) -> Result<Self, String> {
        let j = Json::parse(src).map_err(|e| e.to_string())?;
        let get_str = |k: &str, default: &str| -> String {
            j.get(k)
                .and_then(Json::as_str)
                .unwrap_or(default)
                .to_string()
        };
        let is_dark = j.get("is_dark").and_then(Json::as_bool).unwrap_or(false);
        let bg = get_str("bg", if is_dark { "#090D18" } else { "#F8FAFC" });
        let surface = get_str("surface", if is_dark { "#111827" } else { "#FFFFFF" });
        let ink = get_str("ink", if is_dark { "#F8FAFC" } else { "#0F172A" });
        let accent = get_str("accent", "#1D4ED8");
        let accent_secondary = get_str("accent_secondary", "#0284C7");
        let palette: Vec<String> = j
            .get("chart_palette")
            .and_then(Json::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Json::as_str)
                    .filter(|s| Color::parse(s).is_some())
                    .map(ToString::to_string)
                    .collect()
            })
            .unwrap_or_default();

        Ok(Self {
            name: get_str("name", "Imported Corporate Theme"),
            base: get_str("base", if is_dark { "keynote-dark" } else { "executive" }),
            is_dark,
            bg,
            surface,
            ink,
            accent,
            accent_secondary,
            chart_palette: palette,
            heading_family: str_to_family(&get_str("heading_family", "sans")),
            body_family: str_to_family(&get_str("body_family", "sans")),
            footer: j.get("footer").and_then(Json::as_str).map(ToString::to_string),
            logo_path: j
                .get("logo_path")
                .and_then(Json::as_str)
                .map(ToString::to_string),
        })
    }
}

fn family_to_str(f: FontFamily) -> &'static str {
    match f {
        FontFamily::Sans => "sans",
        FontFamily::Serif => "serif",
        FontFamily::Mono => "mono",
    }
}

fn str_to_family(s: &str) -> FontFamily {
    match s.trim().to_ascii_lowercase().as_str() {
        "serif" => FontFamily::Serif,
        "mono" | "monospace" => FontFamily::Mono,
        _ => FontFamily::Sans,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brand_theme_json_roundtrip() {
        let bt = BrandTheme {
            name: "Acme Corp".to_string(),
            base: "executive".to_string(),
            is_dark: false,
            bg: "#F8FAFC".to_string(),
            surface: "#FFFFFF".to_string(),
            ink: "#0F172A".to_string(),
            accent: "#B91C1C".to_string(),
            accent_secondary: "#1E3A8A".to_string(),
            chart_palette: vec!["#B91C1C".into(), "#1E3A8A".into(), "#0F766E".into()],
            heading_family: FontFamily::Serif,
            body_family: FontFamily::Sans,
            footer: Some("ACME CORP · CONFIDENTIAL".into()),
            logo_path: Some("acme_logo.png".into()),
        };
        let s = bt.to_json().to_pretty_string();
        let parsed = BrandTheme::from_json_str(&s).expect("roundtrip");
        assert_eq!(parsed, bt);
    }
}
