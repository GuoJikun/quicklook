//! 主题解析（配色/字体/格式方案）与填充/描边模板。

use std::collections::HashMap;

use quicklook_error::Result;

use super::color::{self, ColorTemplate, parse_color_template};
use super::model::{
    PptxBlipEffects, PptxCrop, PptxFill, PptxGlow, PptxGradientStop, PptxInnerShadow, PptxLineEnd,
    PptxReflection, PptxShadow, PptxSoftEdge, PptxStretch, PptxTile,
};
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
    /// 主题 `effectStyleLst`，供形状/图片的 `p:style/a:effectRef` 引用
    pub effect_styles: Vec<EffectTemplate>,
    /// 主题 `a:objectDefaults` 的默认形状/线条外观
    pub object_defaults: Option<ObjectDefaults>,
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
        crop: Option<PptxCrop>,
        stretch: Option<PptxStretch>,
        tile: Option<PptxTile>,
        effects: Option<PptxBlipEffects>,
    },
}

/// `a:blipFill` 解析结果（图片、形状图片填充与表格样式共用）。
#[derive(Debug, Clone, Default)]
pub(crate) struct ParsedBlip {
    pub embed: Option<String>,
    pub link: Option<String>,
    pub crop: Option<PptxCrop>,
    pub stretch: Option<PptxStretch>,
    pub tile: Option<PptxTile>,
    pub effects: Option<PptxBlipEffects>,
}

impl ParsedBlip {
    pub fn rel_id(&self) -> Option<&str> {
        self.embed.as_deref().or(self.link.as_deref())
    }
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
    pub cap: Option<String>,
    pub join: Option<String>,
    pub miter_limit: Option<f64>,
    pub head: Option<PptxLineEnd>,
    pub tail: Option<PptxLineEnd>,
}

/// 解析 `a:headEnd` / `a:tailEnd`；外层 `Some` 表示节点存在，内层 `None` 表示显式 `none`。
pub(crate) fn parse_line_end(node: XmlNode<'_, '_>, local: &str) -> Option<Option<PptxLineEnd>> {
    let end = xml::child(node, local)?;
    let kind = xml::attr(end, "type")
        .map(str::trim)
        .unwrap_or("none")
        .to_string();
    if kind.is_empty() || kind.eq_ignore_ascii_case("none") {
        return Some(None);
    }
    Some(Some(PptxLineEnd {
        kind,
        width: xml::attr(end, "w")
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_string),
        length: xml::attr(end, "len")
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_string),
    }))
}

pub(crate) fn parse_line_cap(node: XmlNode<'_, '_>) -> Option<String> {
    match xml::attr(node, "cap").map(str::trim) {
        Some("rnd") => Some("round".to_string()),
        Some("sq") => Some("square".to_string()),
        Some("flat") => Some("flat".to_string()),
        _ => None,
    }
}

pub(crate) fn parse_line_join(node: XmlNode<'_, '_>) -> (Option<String>, Option<f64>) {
    for child in node.children().filter(|c| c.is_element()) {
        match child.tag_name().name() {
            "round" => return (Some("round".to_string()), None),
            "bevel" => return (Some("bevel".to_string()), None),
            "miter" => {
                let limit = xml::attr_f64(child, "lim")
                    .map(|v| v / 100_000.0)
                    .filter(|v| v.is_finite() && *v > 0.0)
                    .unwrap_or(8.0);
                return (Some("miter".to_string()), Some(limit));
            },
            _ => {},
        }
    }
    (None, None)
}

/// 主题效果模板中的阴影（`outerShdw` / `prstShdw`）。
#[derive(Debug, Clone)]
pub(crate) struct ShadowTemplate {
    pub color: Option<ColorTemplate>,
    pub blur_emu: f64,
    pub dist_emu: f64,
    pub dir_deg: f64,
}

/// 主题效果模板中的发光（`glow`）。
#[derive(Debug, Clone)]
pub(crate) struct GlowTemplate {
    pub color: Option<ColorTemplate>,
    pub radius_emu: f64,
}

#[derive(Debug, Clone)]
pub(crate) struct SoftEdgeTemplate {
    pub radius_emu: f64,
}

#[derive(Debug, Clone)]
pub(crate) struct ReflectionTemplate {
    pub blur_emu: f64,
    pub dist_emu: f64,
    pub dir_deg: f64,
    pub start_opacity: f64,
    pub end_opacity: f64,
    pub start_pos: f64,
    pub end_pos: f64,
    pub fade_dir_deg: f64,
    pub scale_x: f64,
    pub scale_y: f64,
    pub alignment: String,
}

/// 效果列表模板（`effectLst` / `effectStyleLst/effectStyle`）。
#[derive(Debug, Clone, Default)]
pub(crate) struct EffectTemplate {
    pub shadow: Option<ShadowTemplate>,
    pub glow: Option<GlowTemplate>,
    pub inner_shadow: Option<ShadowTemplate>,
    pub soft_edge: Option<SoftEdgeTemplate>,
    pub reflection: Option<ReflectionTemplate>,
}

/// 已解析为 CSS 颜色与 EMU 尺寸的效果。
#[derive(Debug, Clone, Default)]
pub(crate) struct ResolvedEffect {
    pub shadow: Option<PptxShadow>,
    pub glow: Option<PptxGlow>,
    pub inner_shadow: Option<PptxInnerShadow>,
    pub soft_edge: Option<PptxSoftEdge>,
    pub reflection: Option<PptxReflection>,
}

impl EffectTemplate {
    /// `ph` 用于解析 `effectRef` 携带的 `phClr` 颜色。
    pub fn resolve(&self, theme: &Theme, map: &ColorMap, ph: Option<[u8; 3]>) -> ResolvedEffect {
        let shadow = self.shadow.as_ref().and_then(|tpl| {
            let color = tpl
                .color
                .as_ref()
                .and_then(|ct| theme.resolve_color_template_for(ct, map, ph))?;
            let rad = tpl.dir_deg.to_radians();
            Some(PptxShadow {
                color,
                blur_emu: tpl.blur_emu,
                offset_x_emu: tpl.dist_emu * rad.cos(),
                offset_y_emu: tpl.dist_emu * rad.sin(),
            })
        });
        let glow = self.glow.as_ref().and_then(|tpl| {
            let color = tpl
                .color
                .as_ref()
                .and_then(|ct| theme.resolve_color_template_for(ct, map, ph))?;
            Some(PptxGlow { color, radius_emu: tpl.radius_emu })
        });
        let inner_shadow = self.inner_shadow.as_ref().and_then(|tpl| {
            let color = tpl
                .color
                .as_ref()
                .and_then(|ct| theme.resolve_color_template_for(ct, map, ph))?;
            let rad = tpl.dir_deg.to_radians();
            Some(PptxInnerShadow {
                color,
                blur_emu: tpl.blur_emu,
                offset_x_emu: tpl.dist_emu * rad.cos(),
                offset_y_emu: tpl.dist_emu * rad.sin(),
            })
        });
        let soft_edge = self.soft_edge.as_ref().and_then(|tpl| {
            (tpl.radius_emu > 0.0).then_some(PptxSoftEdge { radius_emu: tpl.radius_emu })
        });
        let reflection = self.reflection.as_ref().map(|tpl| {
            let rad = tpl.dir_deg.to_radians();
            PptxReflection {
                blur_emu: tpl.blur_emu,
                offset_x_emu: tpl.dist_emu * rad.cos(),
                offset_y_emu: tpl.dist_emu * rad.sin(),
                start_opacity: tpl.start_opacity,
                end_opacity: tpl.end_opacity,
                start_pos: tpl.start_pos,
                end_pos: tpl.end_pos,
                fade_dir_deg: tpl.fade_dir_deg,
                scale_x: tpl.scale_x,
                scale_y: tpl.scale_y,
                alignment: tpl.alignment.clone(),
            }
        });
        ResolvedEffect {
            shadow,
            glow,
            inner_shadow,
            soft_edge,
            reflection,
        }
    }
}

/// 主题 `objectDefaults`：未显式设置填充/描边/效果且无 `p:style` 时的回退。
#[derive(Debug, Clone, Default)]
pub(crate) struct ObjectDefaults {
    pub shape_fill: Option<FillTemplate>,
    pub shape_line: Option<LineTemplate>,
    pub shape_effect: Option<EffectTemplate>,
    pub line_line: Option<LineTemplate>,
    pub line_effect: Option<EffectTemplate>,
}

impl ObjectDefaults {
    pub fn fill_for(&self, is_connector: bool) -> Option<&FillTemplate> {
        if is_connector {
            None
        } else {
            self.shape_fill.as_ref()
        }
    }

    pub fn line_for(&self, is_connector: bool) -> Option<&LineTemplate> {
        if is_connector {
            self.line_line.as_ref()
        } else {
            self.shape_line.as_ref()
        }
    }

    pub fn effect_for(&self, is_connector: bool) -> Option<&EffectTemplate> {
        if is_connector {
            self.line_effect.as_ref()
        } else {
            self.shape_effect.as_ref()
        }
    }
}

fn first_fill_child<'a, 'i>(parent: XmlNode<'a, 'i>) -> Option<XmlNode<'a, 'i>> {
    parent.children().find(|c| {
        c.is_element()
            && matches!(
                c.tag_name().name(),
                "noFill" | "solidFill" | "gradFill" | "pattFill" | "blipFill"
            )
    })
}

fn parse_shadow_template(node: XmlNode<'_, '_>) -> ShadowTemplate {
    ShadowTemplate {
        color: xml::first_element_child(node).and_then(parse_color_template),
        blur_emu: xml::attr_f64(node, "blurRad").unwrap_or(0.0).max(0.0),
        dist_emu: xml::attr_f64(node, "dist").unwrap_or(0.0).max(0.0),
        dir_deg: xml::attr_f64(node, "dir").unwrap_or(0.0) / 60_000.0,
    }
}

fn parse_reflection_template(node: XmlNode<'_, '_>) -> ReflectionTemplate {
    let alignment = xml::attr(node, "algn")
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or("bl")
        .to_string();
    ReflectionTemplate {
        blur_emu: xml::attr_f64(node, "blurRad").unwrap_or(0.0).max(0.0),
        dist_emu: xml::attr_f64(node, "dist").unwrap_or(0.0).max(0.0),
        dir_deg: xml::attr_f64(node, "dir").unwrap_or(0.0) / 60_000.0,
        start_opacity: xml::attr_pct(node, "stA").unwrap_or(0.5).clamp(0.0, 1.0),
        end_opacity: xml::attr_pct(node, "endA").unwrap_or(0.0).clamp(0.0, 1.0),
        start_pos: xml::attr_pct(node, "stPos").unwrap_or(0.0).clamp(0.0, 1.0),
        end_pos: xml::attr_pct(node, "endPos").unwrap_or(1.0).clamp(0.0, 1.0),
        fade_dir_deg: xml::attr_f64(node, "fadeDir").unwrap_or(5_400_000.0) / 60_000.0,
        scale_x: xml::attr_pct(node, "sx").unwrap_or(1.0),
        scale_y: xml::attr_pct(node, "sy").unwrap_or(-1.0),
        alignment,
    }
}

/// 解析 `a:effectLst`（形状本地效果或主题 `effectStyleLst` 条目内效果）。
pub(crate) fn parse_effect_template(effect_lst: XmlNode<'_, '_>) -> EffectTemplate {
    let mut tpl = EffectTemplate::default();
    for child in effect_lst.children().filter(|c| c.is_element()) {
        match child.tag_name().name() {
            "outerShdw" | "prstShdw" if tpl.shadow.is_none() => {
                tpl.shadow = Some(parse_shadow_template(child));
            },
            "innerShdw" if tpl.inner_shadow.is_none() => {
                tpl.inner_shadow = Some(parse_shadow_template(child));
            },
            "glow" if tpl.glow.is_none() => {
                tpl.glow = Some(GlowTemplate {
                    color: xml::first_element_child(child).and_then(parse_color_template),
                    radius_emu: xml::attr_f64(child, "rad").unwrap_or(0.0).max(0.0),
                });
            },
            "softEdge" if tpl.soft_edge.is_none() => {
                tpl.soft_edge = Some(SoftEdgeTemplate {
                    radius_emu: xml::attr_f64(child, "rad").unwrap_or(0.0).max(0.0),
                });
            },
            "reflection" if tpl.reflection.is_none() => {
                tpl.reflection = Some(parse_reflection_template(child));
            },
            _ => {},
        }
    }
    tpl
}

fn parse_object_defaults(node: XmlNode<'_, '_>) -> Option<ObjectDefaults> {
    let sp_pr = xml::child(node, "spDef").and_then(|d| xml::child(d, "spPr"));
    let ln_pr = xml::child(node, "lnDef").and_then(|d| xml::child(d, "spPr"));
    let defaults = ObjectDefaults {
        shape_fill: sp_pr
            .and_then(first_fill_child)
            .and_then(parse_fill_template),
        shape_line: sp_pr
            .and_then(|p| xml::child(p, "ln"))
            .and_then(parse_line_template),
        shape_effect: sp_pr
            .and_then(|p| xml::child(p, "effectLst"))
            .map(parse_effect_template),
        line_line: ln_pr
            .and_then(|p| xml::child(p, "ln"))
            .and_then(parse_line_template),
        line_effect: ln_pr
            .and_then(|p| xml::child(p, "effectLst"))
            .map(parse_effect_template),
    };
    (defaults.shape_fill.is_some()
        || defaults.shape_line.is_some()
        || defaults.shape_effect.is_some()
        || defaults.line_line.is_some()
        || defaults.line_effect.is_some())
    .then_some(defaults)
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
            let parsed = parse_blip_fill(node);
            Some(FillTemplate::Blip {
                r_embed: parsed.embed.or(parsed.link),
                crop: parsed.crop,
                stretch: parsed.stretch,
                tile: parsed.tile,
                effects: parsed.effects,
            })
        },
        _ => None,
    }
}

/// 解析 `a:srcRect` 裁剪比例（四边 0..1）。
pub(crate) fn parse_src_rect(node: XmlNode<'_, '_>) -> PptxCrop {
    PptxCrop {
        l: xml::attr_pct(node, "l").unwrap_or(0.0).clamp(0.0, 1.0),
        t: xml::attr_pct(node, "t").unwrap_or(0.0).clamp(0.0, 1.0),
        r: xml::attr_pct(node, "r").unwrap_or(0.0).clamp(0.0, 1.0),
        b: xml::attr_pct(node, "b").unwrap_or(0.0).clamp(0.0, 1.0),
    }
}

pub(crate) fn parse_blip_fill(node: XmlNode<'_, '_>) -> ParsedBlip {
    let blip = xml::child(node, "blip");
    let embed = blip
        .and_then(|b| xml::rel_attr(b, "embed"))
        .map(str::to_string);
    let link = blip
        .and_then(|b| xml::rel_attr(b, "link"))
        .map(str::to_string);
    let crop = xml::child(node, "srcRect")
        .map(parse_src_rect)
        .filter(|c| !c.is_zero());
    let stretch = xml::child(node, "stretch").map(|st| {
        let rect = xml::child(st, "fillRect");
        PptxStretch {
            l: rect
                .and_then(|r| xml::attr_pct(r, "l"))
                .unwrap_or(0.0)
                .clamp(0.0, 1.0),
            t: rect
                .and_then(|r| xml::attr_pct(r, "t"))
                .unwrap_or(0.0)
                .clamp(0.0, 1.0),
            r: rect
                .and_then(|r| xml::attr_pct(r, "r"))
                .unwrap_or(0.0)
                .clamp(0.0, 1.0),
            b: rect
                .and_then(|r| xml::attr_pct(r, "b"))
                .unwrap_or(0.0)
                .clamp(0.0, 1.0),
        }
    });
    let tile = xml::child(node, "tile").map(|t| PptxTile {
        tx: xml::attr_coord(t, "tx").unwrap_or(0.0),
        ty: xml::attr_coord(t, "ty").unwrap_or(0.0),
        sx: xml::attr_pct(t, "sx").unwrap_or(1.0).max(0.0),
        sy: xml::attr_pct(t, "sy").unwrap_or(1.0).max(0.0),
        flip: xml::attr(t, "flip")
            .map(str::trim)
            .filter(|v| !v.is_empty() && !v.eq_ignore_ascii_case("none"))
            .map(str::to_string),
        algn: xml::attr(t, "algn")
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_string),
    });
    let effects = blip.and_then(parse_blip_effects);
    ParsedBlip {
        embed,
        link,
        crop,
        stretch,
        tile,
        effects,
    }
}

fn parse_blip_effects(blip: XmlNode<'_, '_>) -> Option<PptxBlipEffects> {
    let mut effects = PptxBlipEffects::default();
    for child in blip.children().filter(|c| c.is_element()) {
        match child.tag_name().name() {
            "alphaModFix" => {
                effects.alpha = Some(xml::attr_pct(child, "amt").unwrap_or(1.0).clamp(0.0, 1.0));
            },
            "grayscl" => effects.grayscale = Some(true),
            "biLevel" => {
                effects.bi_level = Some(
                    xml::attr_pct(child, "thresh")
                        .unwrap_or(0.5)
                        .clamp(0.0, 1.0),
                );
            },
            "lum" => {
                if let Some(v) = xml::attr_pct(child, "bright") {
                    effects.lum_bright = Some(v.clamp(-1.0, 1.0));
                }
                if let Some(v) = xml::attr_pct(child, "contrast") {
                    effects.lum_contrast = Some(v.clamp(-1.0, 1.0));
                }
            },
            _ => {},
        }
    }
    (!effects.is_empty()).then_some(effects)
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
    let (join, miter_limit) = parse_line_join(node);
    Some(LineTemplate {
        width_emu,
        fill,
        dash,
        cap: parse_line_cap(node),
        join,
        miter_limit,
        head: parse_line_end(node, "headEnd").flatten(),
        tail: parse_line_end(node, "tailEnd").flatten(),
    })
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
        if let Some(list) = xml::child(fmt_scheme, "effectStyleLst") {
            // 保留条目位置：effectRef 的 idx 是 1-based 索引，空效果也占位。
            theme.effect_styles = list
                .children()
                .filter(|c| c.is_element() && xml::is_node(*c, "effectStyle"))
                .map(|style| {
                    xml::child(style, "effectLst")
                        .map(parse_effect_template)
                        .unwrap_or_default()
                })
                .collect();
        }
    }

    if let Some(defaults) = xml::child(root, "objectDefaults") {
        theme.object_defaults = parse_object_defaults(defaults);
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
    fn parses_effect_style_list_and_object_defaults() {
        const XML: &str = r#"<a:theme xmlns:a="urn:a" name="t">
          <a:themeElements>
            <a:clrScheme name="c">
              <a:dk1><a:srgbClr val="000000"/></a:dk1>
              <a:lt1><a:srgbClr val="FFFFFF"/></a:lt1>
              <a:accent1><a:srgbClr val="112233"/></a:accent1>
              <a:accent2><a:srgbClr val="445566"/></a:accent2>
            </a:clrScheme>
            <a:fontScheme name="f">
              <a:majorFont><a:latin typeface="A"/></a:majorFont>
              <a:minorFont><a:latin typeface="B"/></a:minorFont>
            </a:fontScheme>
            <a:fmtScheme name="fmt">
              <a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:fillStyleLst>
              <a:lnStyleLst><a:ln w="12700"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln></a:lnStyleLst>
              <a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:bgFillStyleLst>
              <a:effectStyleLst>
                <a:effectStyle><a:effectLst/></a:effectStyle>
                <a:effectStyle>
                  <a:effectLst>
                    <a:outerShdw blurRad="40000" dist="20000" dir="5400000">
                      <a:schemeClr val="phClr"><a:alpha val="60000"/></a:schemeClr>
                    </a:outerShdw>
                  </a:effectLst>
                </a:effectStyle>
                <a:effectStyle>
                  <a:effectLst>
                    <a:glow rad="127000"><a:schemeClr val="phClr"/></a:glow>
                  </a:effectLst>
                </a:effectStyle>
              </a:effectStyleLst>
            </a:fmtScheme>
          </a:themeElements>
          <a:objectDefaults>
            <a:spDef>
              <a:spPr>
                <a:solidFill><a:schemeClr val="accent1"/></a:solidFill>
                <a:ln w="25400">
                  <a:solidFill><a:schemeClr val="accent2"/></a:solidFill>
                  <a:prstDash val="dash"/>
                </a:ln>
                <a:effectLst>
                  <a:outerShdw blurRad="10000" dist="5000" dir="0"><a:srgbClr val="000000"/></a:outerShdw>
                </a:effectLst>
              </a:spPr>
            </a:spDef>
            <a:lnDef>
              <a:spPr>
                <a:ln w="19050"><a:solidFill><a:schemeClr val="accent1"/></a:solidFill></a:ln>
              </a:spPr>
            </a:lnDef>
          </a:objectDefaults>
        </a:theme>"#;
        let theme = parse_theme(XML, "theme.xml").unwrap();
        assert_eq!(theme.effect_styles.len(), 3);
        assert!(theme.effect_styles[0].shadow.is_none());
        assert_eq!(
            theme.effect_styles[1].shadow.as_ref().unwrap().blur_emu,
            40_000.0
        );

        let resolved =
            theme.effect_styles[1].resolve(&theme, &ColorMap::default(), Some([255, 255, 255]));
        let shadow = resolved.shadow.expect("theme shadow");
        assert_eq!(shadow.color, "rgba(255, 255, 255, 0.6)");
        assert_eq!(shadow.blur_emu, 40_000.0);
        assert!(shadow.offset_x_emu.abs() < 1e-6);
        assert!((shadow.offset_y_emu - 20_000.0).abs() < 1e-6);

        let glow = theme.effect_styles[2]
            .resolve(&theme, &ColorMap::default(), Some([17, 34, 51]))
            .glow
            .expect("theme glow");
        assert_eq!(glow.color, "#112233");
        assert_eq!(glow.radius_emu, 127_000.0);

        let defaults = theme.object_defaults.as_ref().expect("objectDefaults");
        let fill = defaults
            .fill_for(false)
            .unwrap()
            .resolve_with(&theme, &ColorMap::default(), None)
            .unwrap();
        assert!(matches!(fill, PptxFill::Solid { ref color } if color == "#112233"));
        assert!(defaults.fill_for(true).is_none());
        let shape_line = defaults.line_for(false).expect("spDef line");
        assert_eq!(shape_line.width_emu, 25_400.0);
        assert_eq!(shape_line.dash.as_deref(), Some("dash"));
        assert_eq!(defaults.line_for(true).unwrap().width_emu, 19_050.0);
        let default_shadow = defaults
            .effect_for(false)
            .unwrap()
            .resolve(&theme, &ColorMap::default(), None)
            .shadow
            .expect("spDef shadow");
        assert_eq!(default_shadow.color, "#000000");
        assert_eq!(default_shadow.blur_emu, 10_000.0);
        assert!(defaults.effect_for(true).is_none());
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
