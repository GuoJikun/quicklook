//! 主题解析（配色/字体/格式方案）与填充/描边模板。

use std::collections::HashMap;

use quicklook_error::Result;

use super::color::{self, ColorTemplate, parse_color_template};
use super::model::{PptxFill, PptxGradientStop};
use super::xml::{self, XmlNode};

#[derive(Debug, Clone, Default)]
pub(crate) struct ColorMap {
    map: HashMap<String, String>,
}

impl ColorMap {
    /// 解析 `a:clrMap` / `a:overrideClrMapping` 的 `bg1/tx1/accent1...` 映射。
    pub fn from_node(node: XmlNode<'_, '_>) -> Self {
        let mut out = Self::default();
        out.apply_node(node);
        out
    }

    pub fn apply_node(&mut self, node: XmlNode<'_, '_>) {
        for attr in node.attributes() {
            if attr.namespace().is_none() {
                self.map
                    .insert(attr.name().to_string(), attr.value().to_string());
            }
        }
    }

    pub fn resolve<'a>(&'a self, name: &'a str) -> &'a str {
        self.map.get(name).map(String::as_str).unwrap_or(name)
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Theme {
    pub colors: HashMap<String, [u8; 3]>,
    pub major_latin: Option<String>,
    pub major_ea: Option<String>,
    pub minor_latin: Option<String>,
    pub minor_ea: Option<String>,
    pub fill_styles: Vec<FillTemplate>,
    pub bg_fill_styles: Vec<FillTemplate>,
    pub line_styles: Vec<LineTemplate>,
}

impl Theme {
    pub fn scheme_rgb(&self, name: &str) -> Option<[u8; 3]> {
        if let Some(rgb) = self.colors.get(name) {
            return Some(*rgb);
        }
        scheme_fallback(name)
    }

    pub fn scheme_rgb_for(&self, name: &str, map: &ColorMap) -> Option<[u8; 3]> {
        self.scheme_rgb(map.resolve(name))
    }

    pub fn resolve_color_template_for(
        &self,
        ct: &ColorTemplate,
        map: &ColorMap,
        ph: Option<[u8; 3]>,
    ) -> Option<String> {
        color::resolve_color_css(ct, &|name| self.scheme_rgb_for(name, map), ph)
    }

    pub fn resolve_color_rgb_for(
        &self,
        ct: &ColorTemplate,
        map: &ColorMap,
        ph: Option<[u8; 3]>,
    ) -> Option<[u8; 3]> {
        color::resolve_color_rgba(ct, &|name| self.scheme_rgb_for(name, map), ph)
            .map(|c| c.rgb_u8())
    }

    /// 解析字体引用：`+mj-lt` / `+mn-lt` / `+mj-ea` / `+mn-ea` 或具体字体名。
    pub fn resolve_typeface(&self, typeface: &str) -> Option<String> {
        let tf = typeface.trim();
        if tf.is_empty() {
            return None;
        }
        let resolved = match tf {
            "+mj-lt" | "+mj-cs" => self.major_latin.clone(),
            "+mn-lt" | "+mn-cs" => self.minor_latin.clone(),
            "+mj-ea" => self.major_ea.clone().or_else(|| self.major_latin.clone()),
            "+mn-ea" => self.minor_ea.clone().or_else(|| self.minor_latin.clone()),
            other if other.starts_with('+') => None,
            other => Some(other.to_string()),
        };
        resolved.filter(|s| !s.trim().is_empty())
    }

    pub fn default_text_color_for(&self, map: &ColorMap) -> String {
        self.scheme_rgb_for("tx1", map)
            .or_else(|| self.scheme_rgb("dk1"))
            .map(color::rgb_to_hex)
            .unwrap_or_else(|| "#000000".to_string())
    }
}

fn scheme_fallback(name: &str) -> Option<[u8; 3]> {
    Some(match name {
        "dk1" | "tx1" => [0x00, 0x00, 0x00],
        "lt1" | "bg1" => [0xFF, 0xFF, 0xFF],
        "dk2" | "tx2" => [0x44, 0x54, 0x6A],
        "lt2" | "bg2" => [0xE7, 0xE6, 0xE6],
        "accent1" => [0x44, 0x72, 0xC4],
        "accent2" => [0xED, 0x7D, 0x31],
        "accent3" => [0xA5, 0xA5, 0xA5],
        "accent4" => [0xFF, 0xC0, 0x00],
        "accent5" => [0x5B, 0x9B, 0xD5],
        "accent6" => [0x70, 0xAD, 0x47],
        "hlink" => [0x05, 0x63, 0xC1],
        "folHlink" => [0x95, 0x4F, 0x72],
        _ => return None,
    })
}

#[derive(Debug, Clone)]
pub(crate) enum FillTemplate {
    None,
    Solid(ColorTemplate),
    LinearGradient {
        angle_deg: f64,
        stops: Vec<(f64, ColorTemplate)>,
    },
    RadialGradient {
        cx: f64,
        cy: f64,
        r: f64,
        stops: Vec<(f64, ColorTemplate)>,
    },
    Pattern {
        preset: String,
        fg: ColorTemplate,
        bg: ColorTemplate,
    },
    Blip {
        r_embed: Option<String>,
    },
}

impl FillTemplate {
    /// 解析为最终填充；`None` 表示透明/无法解析，`Blip` 由调用方结合包关系处理。
    pub fn resolve_with(
        &self,
        theme: &Theme,
        map: &ColorMap,
        ph: Option<[u8; 3]>,
    ) -> Option<PptxFill> {
        match self {
            FillTemplate::None | FillTemplate::Blip { .. } => None,
            FillTemplate::Solid(ct) => {
                let color = theme.resolve_color_template_for(ct, map, ph)?;
                Some(PptxFill::Solid { color })
            },
            FillTemplate::LinearGradient { angle_deg, stops } => {
                let stops: Vec<PptxGradientStop> = stops
                    .iter()
                    .filter_map(|(pos, ct)| {
                        theme
                            .resolve_color_template_for(ct, map, ph)
                            .map(|color| PptxGradientStop { pos: *pos, color })
                    })
                    .collect();
                match stops.len() {
                    0 => None,
                    1 => Some(PptxFill::Solid { color: stops[0].color.clone() }),
                    _ => Some(PptxFill::LinearGradient { angle_deg: *angle_deg, stops }),
                }
            },
            FillTemplate::RadialGradient { cx, cy, r, stops } => {
                let stops: Vec<PptxGradientStop> = stops
                    .iter()
                    .filter_map(|(pos, ct)| {
                        theme
                            .resolve_color_template_for(ct, map, ph)
                            .map(|color| PptxGradientStop { pos: *pos, color })
                    })
                    .collect();
                match stops.len() {
                    0 => None,
                    1 => Some(PptxFill::Solid { color: stops[0].color.clone() }),
                    _ => Some(PptxFill::RadialGradient { cx: *cx, cy: *cy, r: *r, stops }),
                }
            },
            FillTemplate::Pattern { preset, fg, bg } => {
                let fg_color = theme.resolve_color_template_for(fg, map, ph)?;
                let bg_color = theme.resolve_color_template_for(bg, map, ph)?;
                Some(PptxFill::Pattern {
                    preset: preset.clone(),
                    fg_color,
                    bg_color,
                })
            },
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct LineTemplate {
    pub width_emu: f64,
    pub fill: FillTemplate,
    pub dash: Option<String>,
}

pub(crate) fn parse_fill_template(node: XmlNode<'_, '_>) -> Option<FillTemplate> {
    match node.tag_name().name() {
        "noFill" => Some(FillTemplate::None),
        "solidFill" => {
            let color_node = xml::first_element_child(node)?;
            let ct = parse_color_template(color_node)?;
            Some(FillTemplate::Solid(ct))
        },
        "gradFill" => {
            let gs_lst = xml::child(node, "gsLst")?;
            let mut stops = Vec::new();
            for gs in xml::children(gs_lst, "gs") {
                let pos = xml::attr_pct(gs, "pos").unwrap_or(0.0).clamp(0.0, 1.0);
                if let Some(ct) = xml::first_element_child(gs).and_then(parse_color_template) {
                    stops.push((pos, ct));
                }
            }
            stops.sort_by(|a, b| a.0.total_cmp(&b.0));
            if let Some(lin) = xml::child(node, "lin") {
                let angle_deg = xml::attr_f64(lin, "ang")
                    .map(|ang| ang / 60_000.0)
                    .unwrap_or(0.0);
                return Some(FillTemplate::LinearGradient { angle_deg, stops });
            }
            if let Some(path) = xml::child(node, "path") {
                let (mut cx, mut cy) = (0.5, 0.5);
                if let Some(rect) = xml::child(path, "fillToRect") {
                    let l = xml::attr_pct(rect, "l").unwrap_or(0.0).clamp(0.0, 1.0);
                    let t = xml::attr_pct(rect, "t").unwrap_or(0.0).clamp(0.0, 1.0);
                    let r = xml::attr_pct(rect, "r").unwrap_or(0.0).clamp(0.0, 1.0);
                    let b = xml::attr_pct(rect, "b").unwrap_or(0.0).clamp(0.0, 1.0);
                    cx = ((l + (1.0 - r)) / 2.0).clamp(0.0, 1.0);
                    cy = ((t + (1.0 - b)) / 2.0).clamp(0.0, 1.0);
                }
                let dx = cx.max(1.0 - cx);
                let dy = cy.max(1.0 - cy);
                let r = (dx * dx + dy * dy).sqrt().max(0.01);
                return Some(FillTemplate::RadialGradient { cx, cy, r, stops });
            }
            Some(FillTemplate::LinearGradient { angle_deg: 0.0, stops })
        },
        "pattFill" => {
            let preset = xml::attr(node, "prst")?.to_string();
            let fg = xml::child(node, "fgClr")
                .and_then(xml::first_element_child)
                .and_then(parse_color_template)?;
            let bg = xml::child(node, "bgClr")
                .and_then(xml::first_element_child)
                .and_then(parse_color_template)?;
            Some(FillTemplate::Pattern { preset, fg, bg })
        },
        "blipFill" => {
            let r_embed = xml::child(node, "blip")
                .and_then(|blip| xml::rel_attr(blip, "embed"))
                .map(str::to_string);
            Some(FillTemplate::Blip { r_embed })
        },
        _ => None,
    }
}

pub(crate) fn parse_line_template(node: XmlNode<'_, '_>) -> Option<LineTemplate> {
    if !xml::is_node(node, "ln") {
        return None;
    }
    let width_emu = xml::attr_f64(node, "w").unwrap_or(9525.0);
    let dash = xml::child(node, "prstDash")
        .and_then(|d| xml::attr(d, "val"))
        .map(str::to_string);
    let fill_child = node.children().find(|c| {
        c.is_element()
            && matches!(
                c.tag_name().name(),
                "noFill" | "solidFill" | "gradFill" | "pattFill" | "blipFill"
            )
    });
    let fill = match fill_child {
        Some(c) => parse_fill_template(c)?,
        None => FillTemplate::None,
    };
    Some(LineTemplate { width_emu, fill, dash })
}

fn font_typeface(font_node: XmlNode<'_, '_>, local: &str) -> Option<String> {
    xml::child(font_node, local)
        .and_then(|n| xml::attr(n, "typeface"))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn script_font(font_node: XmlNode<'_, '_>, script: &str) -> Option<String> {
    xml::children(font_node, "font")
        .into_iter()
        .find(|n| xml::attr(*n, "script") == Some(script))
        .and_then(|n| xml::attr(n, "typeface"))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

pub(crate) fn parse_theme(text: &str, part: &str) -> Result<Theme> {
    let doc = xml::parse_doc(text, part)?;
    let root = doc.root_element();
    let mut theme = Theme::default();
    let Some(elements) = xml::child(root, "themeElements") else {
        return Ok(theme);
    };

    if let Some(clr_scheme) = xml::child(elements, "clrScheme") {
        for node in clr_scheme.children().filter(|c| c.is_element()) {
            let name = node.tag_name().name().to_string();
            if let Some(ct) = xml::first_element_child(node).and_then(parse_color_template)
                && let Some(rgba) = color::resolve_color_rgba(&ct, &|_| None, None)
            {
                theme.colors.insert(name, rgba.rgb_u8());
            }
        }
    }

    if let Some(font_scheme) = xml::child(elements, "fontScheme") {
        if let Some(major) = xml::child(font_scheme, "majorFont") {
            theme.major_latin = font_typeface(major, "latin");
            theme.major_ea = font_typeface(major, "ea")
                .or_else(|| script_font(major, "Hans"))
                .or_else(|| script_font(major, "Hant"));
        }
        if let Some(minor) = xml::child(font_scheme, "minorFont") {
            theme.minor_latin = font_typeface(minor, "latin");
            theme.minor_ea = font_typeface(minor, "ea")
                .or_else(|| script_font(minor, "Hans"))
                .or_else(|| script_font(minor, "Hant"));
        }
    }

    if let Some(fmt_scheme) = xml::child(elements, "fmtScheme") {
        if let Some(list) = xml::child(fmt_scheme, "fillStyleLst") {
            theme.fill_styles = list
                .children()
                .filter(|c| c.is_element())
                .filter_map(|c| parse_fill_template(c))
                .collect();
        }
        if let Some(list) = xml::child(fmt_scheme, "bgFillStyleLst") {
            theme.bg_fill_styles = list
                .children()
                .filter(|c| c.is_element())
                .filter_map(|c| parse_fill_template(c))
                .collect();
        }
        if let Some(list) = xml::child(fmt_scheme, "lnStyleLst") {
            theme.line_styles = list
                .children()
                .filter(|c| c.is_element())
                .filter_map(|c| parse_line_template(c))
                .collect();
        }
    }

    Ok(theme)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pptx::model::PptxFill;

    const THEME_XML: &str = r#"<a:theme xmlns:a="urn:a" name="t">
      <a:themeElements>
        <a:clrScheme name="c">
          <a:dk1><a:sysClr val="windowText" lastClr="000000"/></a:dk1>
          <a:lt1><a:sysClr val="window" lastClr="FFFFFF"/></a:lt1>
          <a:dk2><a:srgbClr val="44546A"/></a:dk2>
          <a:lt2><a:srgbClr val="E7E6E6"/></a:lt2>
          <a:accent1><a:srgbClr val="4472C4"/></a:accent1>
          <a:accent2><a:srgbClr val="ED7D31"/></a:accent2>
          <a:accent3><a:srgbClr val="A5A5A5"/></a:accent3>
          <a:accent4><a:srgbClr val="FFC000"/></a:accent4>
          <a:accent5><a:srgbClr val="5B9BD5"/></a:accent5>
          <a:accent6><a:srgbClr val="70AD47"/></a:accent6>
          <a:hlink><a:srgbClr val="0563C1"/></a:hlink>
          <a:folHlink><a:srgbClr val="954F72"/></a:folHlink>
        </a:clrScheme>
        <a:fontScheme name="f">
          <a:majorFont><a:latin typeface="Calibri Light"/><a:ea typeface=""/><a:font script="Hans" typeface="等线 Light"/></a:majorFont>
          <a:minorFont><a:latin typeface="Calibri"/><a:ea typeface=""/><a:font script="Hans" typeface="等线"/></a:minorFont>
        </a:fontScheme>
        <a:fmtScheme name="fmt">
          <a:fillStyleLst>
            <a:solidFill><a:schemeClr val="phClr"/></a:solidFill>
            <a:solidFill><a:schemeClr val="phClr"><a:tint val="50000"/></a:schemeClr></a:solidFill>
          </a:fillStyleLst>
          <a:lnStyleLst>
            <a:ln w="12700"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:prstDash val="solid"/></a:ln>
          </a:lnStyleLst>
          <a:bgFillStyleLst>
            <a:solidFill><a:schemeClr val="phClr"/></a:solidFill>
          </a:bgFillStyleLst>
        </a:fmtScheme>
      </a:themeElements>
    </a:theme>"#;

    #[test]
    fn parses_radial_gradient_path_fill() {
        let xml = r#"<a:gradFill xmlns:a="urn:a">
          <a:gsLst>
            <a:gs pos="0"><a:srgbClr val="FFFFFF"/></a:gs>
            <a:gs pos="100000"><a:srgbClr val="000000"/></a:gs>
          </a:gsLst>
          <a:path path="circle">
            <a:fillToRect l="50000" t="50000" r="50000" b="50000"/>
          </a:path>
        </a:gradFill>"#;
        let doc = roxmltree::Document::parse(xml).unwrap();
        let tpl = parse_fill_template(doc.root_element()).expect("gradFill");
        match tpl {
            FillTemplate::RadialGradient { cx, cy, r, stops } => {
                assert!((cx - 0.5).abs() < 1e-9);
                assert!((cy - 0.5).abs() < 1e-9);
                assert!((r - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-9);
                assert_eq!(stops.len(), 2);
            },
            other => panic!("expected radial gradient, got {other:?}"),
        }
    }

    #[test]
    fn parses_theme_colors_fonts_and_styles() {
        let theme = parse_theme(THEME_XML, "theme1.xml").unwrap();
        assert_eq!(theme.scheme_rgb("accent1"), Some([0x44, 0x72, 0xC4]));
        assert_eq!(theme.major_latin.as_deref(), Some("Calibri Light"));
        assert_eq!(theme.major_ea.as_deref(), Some("等线 Light"));
        assert_eq!(theme.minor_latin.as_deref(), Some("Calibri"));
        assert_eq!(theme.minor_ea.as_deref(), Some("等线"));
        assert_eq!(theme.fill_styles.len(), 2);
        assert_eq!(theme.line_styles.len(), 1);
        assert_eq!(theme.bg_fill_styles.len(), 1);

        let fill = theme.fill_styles[1]
            .resolve_with(&theme, &ColorMap::default(), Some([0x00, 0x00, 0x00]))
            .unwrap();
        assert!(matches!(fill, PptxFill::Solid { ref color } if color == "#808080"));
        assert_eq!(
            theme.resolve_typeface("+mj-lt").as_deref(),
            Some("Calibri Light")
        );
        assert_eq!(theme.resolve_typeface("+mn-ea").as_deref(), Some("等线"));
        assert_eq!(
            theme.resolve_typeface("微软雅黑").as_deref(),
            Some("微软雅黑")
        );
    }
}
