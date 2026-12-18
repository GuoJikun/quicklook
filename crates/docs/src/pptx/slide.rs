//! 幻灯片解析：母版/版式继承、形状/图片/组合/表格、背景与备注。

use std::collections::HashMap;
use std::rc::Rc;

use quicklook_error::{QuickLookError, Result};

use super::Parser;
use super::color::{ColorTemplate, parse_color_template};
use super::geometry;
use super::model::*;
use super::package::Relationships;
use super::table::{
    BorderSide, RawBorder, RawFillSpec, TableStyleDef, TableStyles, TableTextOverlay,
    parse_table_flags,
};
use super::text::{self, BodyProps, ListStyle};
use super::theme::{
    ColorMap, FillTemplate, LineTemplate, ObjectDefaults, ResolvedEffect, Theme, parse_blip_fill,
    parse_effect_template, parse_fill_template, parse_line_cap, parse_line_end, parse_line_join,
    parse_theme,
};
use super::xml::{self, XmlNode};

#[derive(Debug, Clone, Copy)]
pub(crate) struct Xfrm {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub rot: f64,
    pub flip_h: bool,
    pub flip_v: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct PlaceholderGeom {
    pub preset: String,
    pub adj: HashMap<String, f64>,
}

#[derive(Debug, Clone)]
pub(crate) enum FillSpec {
    Template(FillTemplate),
    ThemeFill {
        idx: usize,
        ph: Option<ColorTemplate>,
    },
    ThemeBgFill {
        idx: usize,
        ph: Option<ColorTemplate>,
    },
}

#[derive(Debug, Clone, Default)]
pub(crate) struct LineSpec {
    pub width: Option<f64>,
    pub dash: Option<String>,
    pub fill: Option<FillSpec>,
    pub theme_idx: Option<usize>,
    pub theme_ph: Option<ColorTemplate>,
    pub cap: Option<String>,
    pub join: Option<String>,
    pub miter_limit: Option<f64>,
    pub head: Option<Option<PptxLineEnd>>,
    pub tail: Option<Option<PptxLineEnd>>,
}

#[derive(Debug, Clone)]
pub(crate) struct PlaceholderTemplate {
    pub kind: String,
    pub idx: Option<String>,
    pub xfrm: Option<Xfrm>,
    pub geom: Option<PlaceholderGeom>,
    pub fill: Option<Option<PptxFill>>,
    pub stroke: Option<Option<PptxStroke>>,
    pub body_props: BodyProps,
    pub list_style: Option<ListStyle>,
    pub font_style: Option<ListStyle>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct MasterTextStyles {
    pub title: ListStyle,
    pub body: ListStyle,
    pub other: ListStyle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextCategory {
    Title,
    Body,
    Other,
}

impl MasterTextStyles {
    pub fn list_for(&self, category: TextCategory) -> &ListStyle {
        match category {
            TextCategory::Title => &self.title,
            TextCategory::Body => &self.body,
            TextCategory::Other => &self.other,
        }
    }
}

pub(crate) struct SlideEnv {
    pub theme: Theme,
    pub base_map: ColorMap,
    pub master_styles: MasterTextStyles,
    pub layout_placeholders: Vec<PlaceholderTemplate>,
    pub master_placeholders: Vec<PlaceholderTemplate>,
    pub layout_background: Option<Option<PptxFill>>,
    pub master_background: Option<Option<PptxFill>>,
    pub master_nodes: Vec<PptxNode>,
    pub layout_nodes: Vec<PptxNode>,
    pub layout_show_master: bool,
}

struct ShapeCtx<'a> {
    part: &'a str,
    rels: &'a Relationships,
    theme: &'a Theme,
    map: &'a ColorMap,
    master_styles: &'a MasterTextStyles,
    default_style: &'a ListStyle,
    layout_phs: &'a [PlaceholderTemplate],
    master_phs: &'a [PlaceholderTemplate],
    table_styles: &'a TableStyles,
    id_prefix: &'a str,
}

fn normalize_deg(deg: f64) -> f64 {
    if !deg.is_finite() || deg == 0.0 {
        return 0.0;
    }
    let v = deg % 360.0;
    if v < 0.0 { v + 360.0 } else { v }
}

fn append_nodes(
    parser: &mut Parser,
    out: &mut Vec<PptxNode>,
    mut nodes: Vec<PptxNode>,
) -> Result<()> {
    parser.reserve_nodes(nodes.len())?;
    out.append(&mut nodes);
    Ok(())
}

fn read_part_text(parser: &mut Parser, part: &str) -> Option<String> {
    match parser.pkg.read_text(part) {
        Ok(Some(text)) => Some(text),
        Ok(None) => {
            parser.warn(format!("缺少部件: {part}"));
            None
        },
        Err(e) => {
            parser.warn(format!("读取部件失败 ({part}): {e}"));
            None
        },
    }
}

fn apply_clr_map_override(root: XmlNode<'_, '_>, map: &mut ColorMap) {
    if let Some(node) =
        xml::child(root, "clrMapOvr").and_then(|n| xml::child(n, "overrideClrMapping"))
    {
        map.apply_node(node);
    }
}

fn parse_master_text_styles(root: XmlNode<'_, '_>) -> MasterTextStyles {
    let Some(ts) = xml::child(root, "txStyles") else {
        return MasterTextStyles::default();
    };
    MasterTextStyles {
        title: xml::child(ts, "titleStyle")
            .map(ListStyle::parse)
            .unwrap_or_default(),
        body: xml::child(ts, "bodyStyle")
            .map(ListStyle::parse)
            .unwrap_or_default(),
        other: xml::child(ts, "otherStyle")
            .map(ListStyle::parse)
            .unwrap_or_default(),
    }
}

pub(crate) fn read_deck(parser: &mut Parser) -> Result<PptxDeck> {
    let root_rels = parser.pkg.rels("");
    let pres_part = root_rels
        .find_by_type_suffix("/officeDocument")
        .and_then(|r| parser.pkg.resolve_rel("", r))
        .unwrap_or_else(|| "ppt/presentation.xml".to_string());
    let Some(pres_text) = parser.pkg.read_text(&pres_part)? else {
        return Err(QuickLookError::PptxParse(format!(
            "缺少演示文稿主部件: {pres_part}"
        )));
    };
    let doc = xml::parse_doc(&pres_text, &pres_part)?;
    let root = doc.root_element();

    let mut deck = PptxDeck::default();
    let sld_sz = xml::child(root, "sldSz");
    deck.width_emu = sld_sz
        .and_then(|n| xml::attr_f64(n, "cx"))
        .filter(|v| *v > 0.0)
        .unwrap_or(9_144_000.0);
    deck.height_emu = sld_sz
        .and_then(|n| xml::attr_f64(n, "cy"))
        .filter(|v| *v > 0.0)
        .unwrap_or(6_858_000.0);

    if let Some(default_ts) = xml::child(root, "defaultTextStyle") {
        parser.default_text_style = ListStyle::parse(default_ts);
    }

    let pres_rels = parser.pkg.rels(&pres_part);
    parser.pres_theme_part = pres_rels
        .find_by_type_suffix("/theme")
        .and_then(|r| parser.pkg.resolve_rel(&pres_part, r));
    if let Some(table_styles_part) = pres_rels
        .find_by_type_suffix("/tableStyles")
        .and_then(|r| parser.pkg.resolve_rel(&pres_part, r))
        && let Some(text) = read_part_text(parser, &table_styles_part)
    {
        match TableStyles::parse(&text, &table_styles_part) {
            Ok(styles) => parser.table_styles = Rc::new(styles),
            Err(e) => parser.warn(format!("解析表格样式失败 ({table_styles_part}): {e}")),
        }
    }

    let mut slide_parts: Vec<String> = Vec::new();
    if let Some(sld_id_lst) = xml::child(root, "sldIdLst") {
        for sld_id in xml::children(sld_id_lst, "sldId") {
            let Some(rid) = xml::rel_attr(sld_id, "id") else {
                parser.warn("幻灯片缺少关系 ID".to_string());
                continue;
            };
            let Some(rel) = pres_rels.get(rid) else {
                parser.warn(format!("幻灯片关系不存在: {rid}"));
                continue;
            };
            if rel.external {
                parser.warn(format!("幻灯片关系指向外部目标: {rid}"));
                continue;
            }
            let Some(target) = parser.pkg.resolve_rel(&pres_part, rel) else {
                parser.warn(format!("幻灯片关系目标无效: {rid}"));
                continue;
            };
            slide_parts.push(target);
        }
    }
    if slide_parts.len() > parser.limits.max_slides {
        return Err(QuickLookError::PptxTooLarge);
    }
    if slide_parts.is_empty() {
        parser.warn("演示文稿不包含可读取的幻灯片".to_string());
    }

    for (idx, part) in slide_parts.iter().enumerate() {
        match parse_slide(parser, part, idx as u32) {
            Ok(slide) => deck.slides.push(slide),
            Err(e) => {
                parser.warn(format!("解析第 {} 页失败 ({part}): {e}", idx + 1));
                let background = fallback_slide_background(parser, part);
                deck.slides.push(PptxSlide {
                    index: idx as u32,
                    background,
                    nodes: Vec::new(),
                    hidden: false,
                    notes: None,
                });
            },
        }
    }
    deck.warnings = parser.warnings.clone();
    Ok(deck)
}

/// 单页解析失败时尽量保留该页所属版式/母版的背景，避免整份演示文稿无法预览。
fn fallback_slide_background(parser: &mut Parser, part: &str) -> Option<PptxFill> {
    let slide_rels = parser.pkg.rels(part);
    let layout_part = slide_rels
        .find_by_type_suffix("/slideLayout")
        .and_then(|r| parser.pkg.resolve_rel(part, r));
    let env = get_env(parser, layout_part.as_deref()).ok()?;
    env.layout_background
        .clone()
        .or_else(|| env.master_background.clone())
        .flatten()
}

/// `showMasterSp` 为 OOXML 布尔值，缺省为 true；同时兼容 `"0"` 与 `"false"`。
fn show_master_shapes(root: XmlNode<'_, '_>) -> bool {
    xml::attr_bool(root, "showMasterSp").unwrap_or(true)
}

fn get_env(parser: &mut Parser, layout_part: Option<&str>) -> Result<Rc<SlideEnv>> {
    let key = layout_part.unwrap_or("").to_string();
    if let Some(env) = parser.env_cache.get(&key) {
        return Ok(env.clone());
    }
    let env = Rc::new(build_env(parser, layout_part)?);
    parser.env_cache.insert(key, env.clone());
    Ok(env)
}

fn build_env(parser: &mut Parser, layout_part: Option<&str>) -> Result<SlideEnv> {
    let mut theme = Theme::default();
    let mut master_map = ColorMap::default();
    let mut base_map = ColorMap::default();
    let mut master_styles = MasterTextStyles::default();
    let mut master_placeholders: Vec<PlaceholderTemplate> = Vec::new();
    let mut layout_placeholders: Vec<PlaceholderTemplate> = Vec::new();
    let mut master_nodes: Vec<PptxNode> = Vec::new();
    let mut layout_nodes: Vec<PptxNode> = Vec::new();
    let mut master_background: Option<Option<PptxFill>> = None;
    let mut layout_background: Option<Option<PptxFill>> = None;
    let mut layout_show_master = true;

    let master_part = layout_part.and_then(|lp| {
        let rels = parser.pkg.rels(lp);
        rels.find_by_type_suffix("/slideMaster")
            .and_then(|r| parser.pkg.resolve_rel(lp, r))
    });

    let theme_part = master_part
        .as_deref()
        .and_then(|mp| {
            let rels = parser.pkg.rels(mp);
            rels.find_by_type_suffix("/theme")
                .and_then(|r| parser.pkg.resolve_rel(mp, r))
        })
        .or_else(|| parser.pres_theme_part.clone());
    if let Some(tp) = theme_part
        && let Some(text) = read_part_text(parser, &tp)
    {
        match parse_theme(&text, &tp) {
            Ok(t) => theme = t,
            Err(e) => parser.warn(format!("解析主题失败 ({tp}): {e}")),
        }
    }

    let default_style = parser.default_text_style.clone();

    if let Some(mp) = master_part.as_deref()
        && let Some(text) = read_part_text(parser, mp)
    {
        match xml::parse_doc(&text, mp) {
            Ok(doc) => {
                let root = doc.root_element();
                if let Some(cm) = xml::child(root, "clrMap") {
                    master_map = ColorMap::from_node(cm);
                }
                base_map = master_map.clone();
                master_styles = parse_master_text_styles(root);
                let master_rels = parser.pkg.rels(mp);
                let (phs, nodes) = parse_template_shapes(
                    parser,
                    root,
                    mp,
                    &theme,
                    &master_map,
                    &master_styles,
                    &default_style,
                    &[],
                    "m-",
                )?;
                master_placeholders = phs;
                master_nodes = nodes;
                if let Some(spec) = parse_bg_spec(root) {
                    master_background = Some(resolve_fill_spec(
                        parser,
                        mp,
                        &master_rels,
                        &spec,
                        &theme,
                        &master_map,
                        None,
                    ));
                }
            },
            Err(e) => parser.warn(format!("解析母版失败 ({mp}): {e}")),
        }
    }

    if let Some(lp) = layout_part {
        base_map = master_map.clone();
        if let Some(text) = read_part_text(parser, lp) {
            match xml::parse_doc(&text, lp) {
                Ok(doc) => {
                    let root = doc.root_element();
                    apply_clr_map_override(root, &mut base_map);
                    layout_show_master = show_master_shapes(root);
                    let layout_rels = parser.pkg.rels(lp);
                    let (phs, nodes) = parse_template_shapes(
                        parser,
                        root,
                        lp,
                        &theme,
                        &base_map,
                        &master_styles,
                        &default_style,
                        &master_placeholders,
                        "l-",
                    )?;
                    layout_placeholders = phs;
                    layout_nodes = nodes;
                    if let Some(spec) = parse_bg_spec(root) {
                        layout_background = Some(resolve_fill_spec(
                            parser,
                            lp,
                            &layout_rels,
                            &spec,
                            &theme,
                            &base_map,
                            None,
                        ));
                    }
                },
                Err(e) => parser.warn(format!("解析版式失败 ({lp}): {e}")),
            }
        }
    }

    Ok(SlideEnv {
        theme,
        base_map,
        master_styles,
        layout_placeholders,
        master_placeholders,
        layout_background,
        master_background,
        master_nodes,
        layout_nodes,
        layout_show_master,
    })
}

#[allow(clippy::too_many_arguments)]
fn parse_template_shapes(
    parser: &mut Parser,
    root: XmlNode<'_, '_>,
    part: &str,
    theme: &Theme,
    map: &ColorMap,
    master_styles: &MasterTextStyles,
    default_style: &ListStyle,
    master_phs: &[PlaceholderTemplate],
    id_prefix: &str,
) -> Result<(Vec<PlaceholderTemplate>, Vec<PptxNode>)> {
    let Some(sp_tree) = xml::child(root, "cSld").and_then(|c| xml::child(c, "spTree")) else {
        return Ok((Vec::new(), Vec::new()));
    };
    let rels = parser.pkg.rels(part);
    let table_styles = parser.table_styles.clone();
    let ctx = ShapeCtx {
        part,
        rels: &rels,
        theme,
        map,
        master_styles,
        default_style,
        layout_phs: &[],
        master_phs,
        table_styles: &table_styles,
        id_prefix,
    };
    let mut placeholders = Vec::new();
    let mut nodes = Vec::new();
    for child in xml::expanded_children(sp_tree) {
        if xml::is_node(child, "sp")
            && let Some((kind, idx)) = shape_ph_info(child)
        {
            let inherited = find_placeholder(master_phs, &kind, idx.as_deref());
            if let Some(tpl) = build_placeholder_template(parser, &ctx, child, inherited)? {
                placeholders.push(tpl);
            }
            continue;
        }
        let mut child_nodes = parse_shape_element(parser, &ctx, child, None)?;
        append_nodes(parser, &mut nodes, std::mem::take(&mut child_nodes))?;
    }
    Ok((placeholders, nodes))
}

fn shape_ph_info(shape: XmlNode<'_, '_>) -> Option<(String, Option<String>)> {
    let nv = xml::child(shape, "nvSpPr").or_else(|| xml::child(shape, "nvCxnSpPr"))?;
    let ph = xml::child(nv, "nvPr").and_then(|n| xml::child(n, "ph"))?;
    Some((
        xml::attr(ph, "type").unwrap_or("obj").to_string(),
        xml::attr(ph, "idx").map(str::to_string),
    ))
}

fn pic_ph_info(pic: XmlNode<'_, '_>) -> Option<(String, Option<String>)> {
    let nv = xml::child(pic, "nvPicPr")?;
    let ph = xml::child(nv, "nvPr").and_then(|n| xml::child(n, "ph"))?;
    Some((
        xml::attr(ph, "type").unwrap_or("obj").to_string(),
        xml::attr(ph, "idx").map(str::to_string),
    ))
}

fn find_placeholder<'a>(
    list: &'a [PlaceholderTemplate],
    kind: &str,
    idx: Option<&str>,
) -> Option<&'a PlaceholderTemplate> {
    if let Some(idx) = idx
        && let Some(p) = list.iter().find(|p| p.idx.as_deref() == Some(idx))
    {
        return Some(p);
    }
    if let Some(p) = list.iter().find(|p| p.kind == kind) {
        return Some(p);
    }
    let alias = match kind {
        "ctrTitle" => Some("title"),
        "title" => Some("ctrTitle"),
        "subTitle" | "obj" => Some("body"),
        "body" => Some("obj"),
        _ => None,
    };
    if let Some(alias) = alias
        && let Some(p) = list.iter().find(|p| p.kind == alias)
    {
        return Some(p);
    }
    if matches!(kind, "title" | "ctrTitle")
        && let Some(p) = list
            .iter()
            .find(|p| p.kind == "title" || p.kind == "ctrTitle")
    {
        return Some(p);
    }
    None
}

fn category_for(kind: &str) -> TextCategory {
    match kind {
        "title" | "ctrTitle" => TextCategory::Title,
        "body" | "subTitle" | "obj" | "chart" | "tbl" | "clipArt" | "dgm" | "media" | "pic" => {
            TextCategory::Body
        },
        _ => TextCategory::Other,
    }
}

fn resolve_placeholders<'a>(
    ctx: &'a ShapeCtx<'a>,
    kind: &str,
    idx: Option<&str>,
) -> (
    Option<&'a PlaceholderTemplate>,
    Option<&'a PlaceholderTemplate>,
) {
    let layout_ph = find_placeholder(ctx.layout_phs, kind, idx);
    let master_ph = match layout_ph {
        Some(lp) => find_placeholder(ctx.master_phs, &lp.kind, lp.idx.as_deref())
            .or_else(|| find_placeholder(ctx.master_phs, kind, idx)),
        None => find_placeholder(ctx.master_phs, kind, idx),
    };
    (layout_ph, master_ph)
}

fn parse_xfrm_node(node: XmlNode<'_, '_>) -> Option<Xfrm> {
    let off = xml::child(node, "off");
    let ext = xml::child(node, "ext");
    if off.is_none() && ext.is_none() {
        return None;
    }
    let x = off.and_then(|o| xml::attr_f64(o, "x")).unwrap_or(0.0);
    let y = off.and_then(|o| xml::attr_f64(o, "y")).unwrap_or(0.0);
    let w = ext.and_then(|e| xml::attr_f64(e, "cx")).unwrap_or(0.0);
    let h = ext.and_then(|e| xml::attr_f64(e, "cy")).unwrap_or(0.0);
    let rot = xml::attr_f64(node, "rot").unwrap_or(0.0) / 60_000.0;
    Some(Xfrm {
        x,
        y,
        w,
        h,
        rot: normalize_deg(rot),
        flip_h: xml::attr_bool(node, "flipH").unwrap_or(false),
        flip_v: xml::attr_bool(node, "flipV").unwrap_or(false),
    })
}

fn parse_adjustments(geom: XmlNode<'_, '_>) -> HashMap<String, f64> {
    let mut adj = HashMap::new();
    let Some(av_lst) = xml::child(geom, "avLst") else {
        return adj;
    };
    for gd in xml::children(av_lst, "gd") {
        let Some(name) = xml::attr(gd, "name") else {
            continue;
        };
        let Some(fmla) = xml::attr(gd, "fmla") else {
            continue;
        };
        if let Some(raw) = fmla.trim().strip_prefix("val ")
            && let Ok(v) = raw.trim().parse::<f64>()
        {
            adj.insert(name.to_string(), v);
        }
    }
    adj
}

fn parse_placeholder_geom(sp_pr: XmlNode<'_, '_>) -> Option<PlaceholderGeom> {
    let prst_geom = xml::child(sp_pr, "prstGeom")?;
    let preset = xml::attr(prst_geom, "prst")?.to_string();
    Some(PlaceholderGeom {
        preset,
        adj: parse_adjustments(prst_geom),
    })
}

fn node_id(parser: &mut Parser, ctx: &ShapeCtx<'_>, cnv: Option<XmlNode<'_, '_>>) -> String {
    if let Some(id) = cnv.and_then(|n| xml::attr(n, "id")) {
        format!("{}{id}", ctx.id_prefix)
    } else {
        format!("{}{}", ctx.id_prefix, parser.next_id())
    }
}

fn build_placeholder_template(
    parser: &mut Parser,
    ctx: &ShapeCtx<'_>,
    sp: XmlNode<'_, '_>,
    inherited: Option<&PlaceholderTemplate>,
) -> Result<Option<PlaceholderTemplate>> {
    let Some((kind, idx)) = shape_ph_info(sp) else {
        return Ok(None);
    };
    let sp_pr = xml::child(sp, "spPr");
    let style = xml::child(sp, "style");
    let own_xfrm = sp_pr
        .and_then(|p| xml::child(p, "xfrm"))
        .and_then(parse_xfrm_node);
    let xfrm = own_xfrm.or_else(|| inherited.and_then(|m| m.xfrm));
    let geom = sp_pr
        .and_then(parse_placeholder_geom)
        .or_else(|| inherited.and_then(|m| m.geom.clone()));
    let fill = match sp_pr.and_then(|p| parse_shape_fill_spec(p, style)) {
        Some(spec) => Some(resolve_fill_spec(
            parser, ctx.part, ctx.rels, &spec, ctx.theme, ctx.map, None,
        )),
        None => inherited.and_then(|m| m.fill.clone()),
    };
    let stroke = match parse_shape_line_spec(sp_pr, style) {
        Some(spec) => Some(resolve_line_spec(ctx.theme, ctx.map, &spec)),
        None => inherited.and_then(|m| m.stroke.clone()),
    };
    let tx_body = xml::child(sp, "txBody");
    let body_props = tx_body
        .and_then(|tb| xml::child(tb, "bodyPr"))
        .map(BodyProps::parse)
        .unwrap_or_default();
    let list_style = tx_body
        .and_then(|tb| xml::child(tb, "lstStyle"))
        .map(ListStyle::parse);
    let font_style = style
        .and_then(|s| xml::child(s, "fontRef"))
        .map(text::font_ref_list_style);
    Ok(Some(PlaceholderTemplate {
        kind,
        idx,
        xfrm,
        geom,
        fill,
        stroke,
        body_props,
        list_style,
        font_style,
    }))
}

fn parse_shape_fill_spec(
    sp_pr: XmlNode<'_, '_>,
    style: Option<XmlNode<'_, '_>>,
) -> Option<FillSpec> {
    if let Some(fill_node) = find_fill_child(sp_pr) {
        let tpl = parse_fill_template(fill_node)?;
        return Some(FillSpec::Template(tpl));
    }
    let fill_ref = style.and_then(|s| xml::child(s, "fillRef"))?;
    let idx = xml::attr_u32(fill_ref, "idx").unwrap_or(0) as usize;
    let ph = xml::first_element_child(fill_ref).and_then(parse_color_template);
    Some(FillSpec::ThemeFill { idx, ph })
}

fn find_fill_child<'a, 'i>(parent: XmlNode<'a, 'i>) -> Option<XmlNode<'a, 'i>> {
    parent.children().find(|c| {
        c.is_element()
            && matches!(
                c.tag_name().name(),
                "noFill" | "solidFill" | "gradFill" | "pattFill" | "blipFill"
            )
    })
}

/// 本地 `effectLst` 优先于 `p:style/a:effectRef`；返回 `None` 表示两者都未声明，可回退主题默认效果。
fn own_or_style_effect(
    sp_pr: Option<XmlNode<'_, '_>>,
    style: Option<XmlNode<'_, '_>>,
    theme: &Theme,
    map: &ColorMap,
) -> Option<ResolvedEffect> {
    if let Some(effect_lst) = sp_pr.and_then(|p| xml::child(p, "effectLst")) {
        // 空的 effectLst 表示显式取消效果，不再继承 effectRef。
        return Some(parse_effect_template(effect_lst).resolve(theme, map, None));
    }
    if let Some(effect_ref) = style.and_then(|s| xml::child(s, "effectRef")) {
        let idx = xml::attr_u32(effect_ref, "idx").unwrap_or(0) as usize;
        if idx == 0 {
            return Some(ResolvedEffect::default());
        }
        let ph = xml::first_element_child(effect_ref)
            .and_then(parse_color_template)
            .and_then(|ct| theme.resolve_color_rgb_for(&ct, map, None));
        return Some(
            theme
                .effect_styles
                .get(idx - 1)
                .map(|tpl| tpl.resolve(theme, map, ph))
                .unwrap_or_default(),
        );
    }
    None
}

fn parse_shape_effect(
    sp_pr: Option<XmlNode<'_, '_>>,
    style: Option<XmlNode<'_, '_>>,
    theme: &Theme,
    map: &ColorMap,
    defaults: Option<&ObjectDefaults>,
    is_connector: bool,
) -> ResolvedEffect {
    own_or_style_effect(sp_pr, style, theme, map)
        .or_else(|| {
            defaults
                .and_then(|d| d.effect_for(is_connector))
                .map(|tpl| tpl.resolve(theme, map, None))
        })
        .unwrap_or_default()
}

fn parse_line_node(node: XmlNode<'_, '_>) -> LineSpec {
    let (join, miter_limit) = parse_line_join(node);
    let mut spec = LineSpec {
        width: xml::attr_f64(node, "w"),
        cap: parse_line_cap(node),
        join,
        miter_limit,
        head: parse_line_end(node, "headEnd"),
        tail: parse_line_end(node, "tailEnd"),
        ..LineSpec::default()
    };
    if let Some(dash) = xml::child(node, "prstDash").and_then(|d| xml::attr(d, "val")) {
        spec.dash = Some(dash.to_string());
    }
    if let Some(fill_node) = find_fill_child(node)
        && let Some(tpl) = parse_fill_template(fill_node)
    {
        spec.fill = Some(FillSpec::Template(tpl));
    }
    spec
}

fn parse_shape_line_spec(
    sp_pr: Option<XmlNode<'_, '_>>,
    style: Option<XmlNode<'_, '_>>,
) -> Option<LineSpec> {
    let own_ln = sp_pr.and_then(|p| xml::child(p, "ln"));
    let ln_ref = style.and_then(|s| xml::child(s, "lnRef"));
    if own_ln.is_none() && ln_ref.is_none() {
        return None;
    }
    let mut spec = LineSpec::default();
    if let Some(node) = ln_ref
        && let Some(idx) = xml::attr_u32(node, "idx")
        && idx > 0
    {
        spec.theme_idx = Some(idx as usize);
        spec.theme_ph = xml::first_element_child(node).and_then(parse_color_template);
    }
    if let Some(ln) = own_ln {
        let own = parse_line_node(ln);
        spec.width = own.width.or(spec.width);
        spec.dash = own.dash.or(spec.dash);
        spec.cap = own.cap.or(spec.cap);
        spec.join = own.join.or(spec.join);
        spec.miter_limit = own.miter_limit.or(spec.miter_limit);
        spec.head = own.head;
        spec.tail = own.tail;
        if own.fill.is_some() {
            spec.fill = own.fill;
        }
    }
    Some(spec)
}

fn resolve_ph_rgb(
    theme: &Theme,
    map: &ColorMap,
    ph: Option<&ColorTemplate>,
    ph_override: Option<[u8; 3]>,
) -> Option<[u8; 3]> {
    ph_override.or_else(|| ph.and_then(|ct| theme.resolve_color_rgb_for(ct, map, None)))
}

fn resolve_fill_template_with_pkg(
    parser: &mut Parser,
    base_part: &str,
    rels: &Relationships,
    tpl: &FillTemplate,
    theme: &Theme,
    map: &ColorMap,
    ph: Option<[u8; 3]>,
) -> Option<PptxFill> {
    if let FillTemplate::Blip { r_embed, crop, stretch, tile, effects } = tpl {
        let id = r_embed.as_deref()?;
        let rel = rels.get(id)?;
        let target = parser.pkg.resolve_rel(base_part, rel)?;
        return match parser.pkg.extract_media(&target) {
            Ok(src) => {
                let image_size = if tile.is_some() {
                    parser.pkg.extracted_media_size(&target)
                } else {
                    None
                };
                Some(PptxFill::Blip {
                    src,
                    source_part: target,
                    crop: *crop,
                    stretch: *stretch,
                    tile: tile.clone().map(Box::new),
                    effects: (*effects).map(Box::new),
                    image_size,
                })
            },
            Err(e) => {
                parser.warn(format!("提取媒体失败 ({target}): {e}"));
                None
            },
        };
    }
    tpl.resolve_with(theme, map, ph)
}

fn resolve_fill_spec(
    parser: &mut Parser,
    base_part: &str,
    rels: &Relationships,
    spec: &FillSpec,
    theme: &Theme,
    map: &ColorMap,
    ph_override: Option<[u8; 3]>,
) -> Option<PptxFill> {
    match spec {
        FillSpec::Template(tpl) => {
            resolve_fill_template_with_pkg(parser, base_part, rels, tpl, theme, map, ph_override)
        },
        FillSpec::ThemeFill { idx, ph } => {
            let tpl = theme.fill_styles.get(idx.checked_sub(1)?)?;
            let ph_rgb = resolve_ph_rgb(theme, map, ph.as_ref(), ph_override);
            resolve_fill_template_with_pkg(parser, base_part, rels, tpl, theme, map, ph_rgb)
        },
        FillSpec::ThemeBgFill { idx, ph } => {
            let tpl = theme.bg_fill_styles.get(idx.checked_sub(1)?)?;
            let ph_rgb = resolve_ph_rgb(theme, map, ph.as_ref(), ph_override);
            resolve_fill_template_with_pkg(parser, base_part, rels, tpl, theme, map, ph_rgb)
        },
    }
}

fn resolve_template_fill_no_pkg(
    theme: &Theme,
    map: &ColorMap,
    tpl: &FillTemplate,
    ph: Option<[u8; 3]>,
) -> Option<PptxFill> {
    if matches!(tpl, FillTemplate::Blip { .. }) {
        return None;
    }
    tpl.resolve_with(theme, map, ph)
}

fn resolve_fill_spec_no_pkg(theme: &Theme, map: &ColorMap, spec: &FillSpec) -> Option<PptxFill> {
    match spec {
        FillSpec::Template(tpl) => resolve_template_fill_no_pkg(theme, map, tpl, None),
        FillSpec::ThemeFill { idx, ph } => {
            let tpl = theme.fill_styles.get(idx.checked_sub(1)?)?;
            let ph_rgb = resolve_ph_rgb(theme, map, ph.as_ref(), None);
            resolve_template_fill_no_pkg(theme, map, tpl, ph_rgb)
        },
        FillSpec::ThemeBgFill { idx, ph } => {
            let tpl = theme.bg_fill_styles.get(idx.checked_sub(1)?)?;
            let ph_rgb = resolve_ph_rgb(theme, map, ph.as_ref(), None);
            resolve_template_fill_no_pkg(theme, map, tpl, ph_rgb)
        },
    }
}

fn stroke_color_from_fill(fill: &PptxFill) -> Option<String> {
    match fill {
        PptxFill::Solid { color } => Some(color.clone()),
        PptxFill::LinearGradient { stops, .. } | PptxFill::RadialGradient { stops, .. } => {
            stops.first().map(|s| s.color.clone())
        },
        PptxFill::Pattern { fg_color, .. } => Some(fg_color.clone()),
        PptxFill::Blip { .. } => None,
    }
}

fn resolve_line_template(
    theme: &Theme,
    map: &ColorMap,
    lt: &LineTemplate,
    spec: &LineSpec,
) -> Option<PptxStroke> {
    let mut width = spec.width.unwrap_or(lt.width_emu).max(0.0);
    let mut dash = spec.dash.clone().or_else(|| lt.dash.clone());
    let cap = spec.cap.clone().or_else(|| lt.cap.clone());
    let join = spec.join.clone().or_else(|| lt.join.clone());
    let miter_limit = spec.miter_limit.or(lt.miter_limit);
    let head = match &spec.head {
        Some(value) => value.clone(),
        None => lt.head.clone(),
    };
    let tail = match &spec.tail {
        Some(value) => value.clone(),
        None => lt.tail.clone(),
    };
    let color = match &spec.fill {
        Some(fill_spec) => resolve_fill_spec_no_pkg(theme, map, fill_spec)
            .as_ref()
            .and_then(stroke_color_from_fill),
        None => {
            let ph_rgb = spec
                .theme_ph
                .as_ref()
                .and_then(|ct| theme.resolve_color_rgb_for(ct, map, None));
            resolve_template_fill_no_pkg(theme, map, &lt.fill, ph_rgb)
                .as_ref()
                .and_then(stroke_color_from_fill)
        },
    };
    if width <= 0.0 {
        width = 9525.0;
    }
    if dash.as_deref() == Some("solid") {
        dash = None;
    }
    Some(PptxStroke {
        color: color?,
        width_emu: width,
        dash,
        cap,
        join,
        miter_limit,
        head,
        tail,
    })
}

fn resolve_line_spec(theme: &Theme, map: &ColorMap, spec: &LineSpec) -> Option<PptxStroke> {
    if let Some(idx) = spec.theme_idx
        && let Some(lt) = theme.line_styles.get(idx.checked_sub(1)?)
    {
        return resolve_line_template(theme, map, lt, spec);
    }
    let fill = spec.fill.as_ref()?;
    let color = resolve_fill_spec_no_pkg(theme, map, fill)
        .as_ref()
        .and_then(stroke_color_from_fill)?;
    let mut dash = spec.dash.clone();
    if dash.as_deref() == Some("solid") {
        dash = None;
    }
    Some(PptxStroke {
        color,
        width_emu: spec.width.unwrap_or(9525.0).max(0.0),
        dash,
        cap: spec.cap.clone(),
        join: spec.join.clone(),
        miter_limit: spec.miter_limit,
        head: spec.head.as_ref().and_then(|v| v.clone()),
        tail: spec.tail.as_ref().and_then(|v| v.clone()),
    })
}

fn parse_shape_element(
    parser: &mut Parser,
    ctx: &ShapeCtx<'_>,
    node: XmlNode<'_, '_>,
    group_fill: Option<&PptxFill>,
) -> Result<Vec<PptxNode>> {
    match node.tag_name().name() {
        "sp" | "cxnSp" => Ok(parse_sp(parser, ctx, node, group_fill)?
            .into_iter()
            .collect()),
        "pic" => Ok(parse_pic(parser, ctx, node)?.into_iter().collect()),
        "grpSp" => parse_group(parser, ctx, node, group_fill),
        "graphicFrame" => parse_graphic_frame(parser, ctx, node),
        _ => Ok(Vec::new()),
    }
}

fn parse_sp(
    parser: &mut Parser,
    ctx: &ShapeCtx<'_>,
    sp: XmlNode<'_, '_>,
    group_fill: Option<&PptxFill>,
) -> Result<Option<PptxNode>> {
    let nv = xml::child(sp, "nvSpPr").or_else(|| xml::child(sp, "nvCxnSpPr"));
    let c_nv_pr = nv.and_then(|n| xml::child(n, "cNvPr"));
    let id = node_id(parser, ctx, c_nv_pr);
    let ph_info = shape_ph_info(sp);
    let (layout_ph, master_ph) = match &ph_info {
        Some((kind, idx)) => resolve_placeholders(ctx, kind, idx.as_deref()),
        None => (None, None),
    };

    let sp_pr = xml::child(sp, "spPr");
    let style = xml::child(sp, "style");
    let is_connector = xml::is_node(sp, "cxnSp");
    let object_defaults = ctx.theme.object_defaults.as_ref();
    let xfrm = sp_pr
        .and_then(|p| xml::child(p, "xfrm"))
        .and_then(parse_xfrm_node)
        .or_else(|| layout_ph.and_then(|p| p.xfrm))
        .or_else(|| master_ph.and_then(|p| p.xfrm));
    let Some(xfrm) = xfrm else {
        parser.warn(format!("形状缺少位置信息，已跳过: {id}"));
        return Ok(None);
    };
    let w = xfrm.w.max(0.0);
    let h = xfrm.h.max(0.0);

    let inherited_fill = layout_ph
        .and_then(|p| p.fill.clone())
        .or_else(|| master_ph.and_then(|p| p.fill.clone()))
        .flatten();
    let uses_group_fill = sp_pr.is_some_and(|p| xml::child(p, "grpFill").is_some());
    let fill = if uses_group_fill {
        group_fill.cloned()
    } else {
        match sp_pr.and_then(|p| parse_shape_fill_spec(p, style)) {
            Some(spec) => {
                resolve_fill_spec(parser, ctx.part, ctx.rels, &spec, ctx.theme, ctx.map, None)
            },
            None => inherited_fill.or_else(|| {
                object_defaults
                    .and_then(|d| d.fill_for(is_connector))
                    .and_then(|tpl| resolve_template_fill_no_pkg(ctx.theme, ctx.map, tpl, None))
            }),
        }
    };
    let inherited_stroke = layout_ph
        .and_then(|p| p.stroke.clone())
        .or_else(|| master_ph.and_then(|p| p.stroke.clone()))
        .flatten();
    let stroke = match parse_shape_line_spec(sp_pr, style) {
        Some(spec) => resolve_line_spec(ctx.theme, ctx.map, &spec),
        None => inherited_stroke.or_else(|| {
            object_defaults
                .and_then(|d| d.line_for(is_connector))
                .and_then(|lt| resolve_line_template(ctx.theme, ctx.map, lt, &LineSpec::default()))
        }),
    };
    let effect = parse_shape_effect(
        sp_pr,
        style,
        ctx.theme,
        ctx.map,
        object_defaults,
        is_connector,
    );

    let (preset, path) = if let Some(prst_geom) = sp_pr.and_then(|p| xml::child(p, "prstGeom")) {
        let prst = xml::attr(prst_geom, "prst").unwrap_or("rect").to_string();
        let adj = parse_adjustments(prst_geom);
        let path = geometry::preset_path(&prst, w, h, &adj).unwrap_or_else(|| {
            parser.warn(format!("未支持的预设几何: {prst}"));
            geometry::rect_path(w, h)
        });
        (Some(prst), Some(path))
    } else if let Some(cust) = sp_pr.and_then(|p| xml::child(p, "custGeom")) {
        let path = geometry::custom_geometry_path(cust, w, h).unwrap_or_else(|| {
            parser.warn(format!("自定义几何包含未支持指令，已降级为矩形: {id}"));
            geometry::rect_path(w, h)
        });
        (None, Some(path))
    } else if let Some(tpl_geom) = layout_ph
        .and_then(|p| p.geom.as_ref())
        .or_else(|| master_ph.and_then(|p| p.geom.as_ref()))
    {
        let path = geometry::preset_path(&tpl_geom.preset, w, h, &tpl_geom.adj)
            .unwrap_or_else(|| geometry::rect_path(w, h));
        (Some(tpl_geom.preset.clone()), Some(path))
    } else {
        (None, Some(geometry::rect_path(w, h)))
    };

    let text = xml::child(sp, "txBody").map(|tb| {
        let category = match &ph_info {
            Some((kind, _)) => category_for(kind),
            None => TextCategory::Other,
        };
        let base_list = ctx
            .default_style
            .overlay(ctx.master_styles.list_for(category));
        let mut lists = vec![base_list];
        if let Some(m) = master_ph {
            if let Some(fs) = &m.font_style {
                lists.push(fs.clone());
            }
            if let Some(ls) = &m.list_style {
                lists.push(ls.clone());
            }
        }
        if let Some(l) = layout_ph {
            if let Some(fs) = &l.font_style {
                lists.push(fs.clone());
            }
            if let Some(ls) = &l.list_style {
                lists.push(ls.clone());
            }
        }
        if let Some(fs) = style
            .and_then(|s| xml::child(s, "fontRef"))
            .map(text::font_ref_list_style)
        {
            lists.push(fs);
        }
        let mut inherited_body = BodyProps::default();
        if let Some(m) = master_ph {
            inherited_body = inherited_body.overlay(&m.body_props);
        }
        if let Some(l) = layout_ph {
            inherited_body = inherited_body.overlay(&l.body_props);
        }
        text::parse_text_body(tb, &lists, &inherited_body, ctx.theme, ctx.map)
    });

    Ok(Some(PptxNode {
        id,
        node_type: PptxNodeType::Shape,
        x: xfrm.x,
        y: xfrm.y,
        w,
        h,
        rotation: xfrm.rot,
        flip_h: xfrm.flip_h,
        flip_v: xfrm.flip_v,
        fill,
        stroke,
        borders: None,
        shadow: effect.shadow,
        glow: effect.glow,
        inner_shadow: effect.inner_shadow,
        soft_edge: effect.soft_edge,
        reflection: effect.reflection,
        preset,
        path,
        text,
        src: None,
        source_part: None,
        crop: None,
        stretch: None,
        tile: None,
        blip_effects: None,
        image_size: None,
        label: None,
    }))
}

fn parse_pic(
    parser: &mut Parser,
    ctx: &ShapeCtx<'_>,
    pic: XmlNode<'_, '_>,
) -> Result<Option<PptxNode>> {
    let nv = xml::child(pic, "nvPicPr");
    let c_nv_pr = nv.and_then(|n| xml::child(n, "cNvPr"));
    let id = node_id(parser, ctx, c_nv_pr);
    let ph_info = pic_ph_info(pic);
    let (layout_ph, master_ph) = match &ph_info {
        Some((kind, idx)) => resolve_placeholders(ctx, kind, idx.as_deref()),
        None => (None, None),
    };
    let sp_pr = xml::child(pic, "spPr");
    let xfrm = sp_pr
        .and_then(|p| xml::child(p, "xfrm"))
        .and_then(parse_xfrm_node)
        .or_else(|| layout_ph.and_then(|p| p.xfrm))
        .or_else(|| master_ph.and_then(|p| p.xfrm));
    let Some(xfrm) = xfrm else {
        parser.warn(format!("图片缺少位置信息，已跳过: {id}"));
        return Ok(None);
    };

    let blip_fill = xml::child(pic, "blipFill");
    let blip = blip_fill.map(parse_blip_fill).unwrap_or_default();
    let mut src = None;
    let mut source_part = None;
    let mut loaded = false;
    if let Some(rid) = blip.rel_id() {
        if let Some(rel) = ctx.rels.get(rid) {
            if let Some(target) = parser.pkg.resolve_rel(ctx.part, rel) {
                match parser.pkg.extract_media(&target) {
                    Ok(path) => {
                        src = Some(path);
                        source_part = Some(target);
                        loaded = true;
                    },
                    Err(e) => parser.warn(format!("提取图片失败 ({target}): {e}")),
                }
            } else {
                parser.warn(format!("图片关系目标无效: {rid}"));
            }
        } else {
            parser.warn(format!("图片关系不存在: {rid}"));
        }
    }

    let image_size = if loaded && blip.tile.is_some() {
        source_part
            .as_deref()
            .and_then(|part| parser.pkg.extracted_media_size(part))
    } else {
        None
    };
    let crop = blip.crop;
    let stretch = blip.stretch;
    let tile = blip.tile;
    let blip_effects = blip.effects;
    let style = xml::child(pic, "style");
    let stroke = parse_shape_line_spec(sp_pr, style)
        .and_then(|spec| resolve_line_spec(ctx.theme, ctx.map, &spec));
    let effect = parse_shape_effect(sp_pr, style, ctx.theme, ctx.map, None, false);

    let (node_type, label, path) = if loaded {
        (PptxNodeType::Picture, None, None)
    } else {
        parser.warn(format!("图片缺少可用媒体: {id}"));
        (
            PptxNodeType::Unsupported,
            Some("image".to_string()),
            Some(geometry::rect_path(xfrm.w.max(0.0), xfrm.h.max(0.0))),
        )
    };
    Ok(Some(PptxNode {
        id,
        node_type,
        x: xfrm.x,
        y: xfrm.y,
        w: xfrm.w.max(0.0),
        h: xfrm.h.max(0.0),
        rotation: xfrm.rot,
        flip_h: xfrm.flip_h,
        flip_v: xfrm.flip_v,
        fill: None,
        stroke,
        borders: None,
        shadow: effect.shadow,
        glow: effect.glow,
        inner_shadow: effect.inner_shadow,
        soft_edge: effect.soft_edge,
        reflection: effect.reflection,
        preset: None,
        path,
        text: None,
        src,
        source_part,
        crop: if loaded { crop } else { None },
        stretch: if loaded { stretch } else { None },
        tile: if loaded { tile } else { None },
        blip_effects: if loaded { blip_effects } else { None },
        image_size: if loaded { image_size } else { None },
        label,
    }))
}

#[derive(Debug, Clone, Copy)]
struct GroupXfrm {
    off_x: f64,
    off_y: f64,
    ext_w: f64,
    ext_h: f64,
    ch_off_x: f64,
    ch_off_y: f64,
    ch_w: f64,
    ch_h: f64,
    rot: f64,
    flip_h: bool,
    flip_v: bool,
}

fn parse_group_xfrm(group: XmlNode<'_, '_>) -> GroupXfrm {
    let xfrm = xml::child(group, "grpSpPr").and_then(|g| xml::child(g, "xfrm"));
    let mut out = GroupXfrm {
        off_x: 0.0,
        off_y: 0.0,
        ext_w: 0.0,
        ext_h: 0.0,
        ch_off_x: 0.0,
        ch_off_y: 0.0,
        ch_w: 0.0,
        ch_h: 0.0,
        rot: 0.0,
        flip_h: false,
        flip_v: false,
    };
    if let Some(xfrm) = xfrm {
        if let Some(off) = xml::child(xfrm, "off") {
            out.off_x = xml::attr_f64(off, "x").unwrap_or(0.0);
            out.off_y = xml::attr_f64(off, "y").unwrap_or(0.0);
        }
        if let Some(ext) = xml::child(xfrm, "ext") {
            out.ext_w = xml::attr_f64(ext, "cx").unwrap_or(0.0);
            out.ext_h = xml::attr_f64(ext, "cy").unwrap_or(0.0);
        }
        if let Some(ch_off) = xml::child(xfrm, "chOff") {
            out.ch_off_x = xml::attr_f64(ch_off, "x").unwrap_or(0.0);
            out.ch_off_y = xml::attr_f64(ch_off, "y").unwrap_or(0.0);
        }
        if let Some(ch_ext) = xml::child(xfrm, "chExt") {
            out.ch_w = xml::attr_f64(ch_ext, "cx").unwrap_or(0.0);
            out.ch_h = xml::attr_f64(ch_ext, "cy").unwrap_or(0.0);
        }
        out.rot = normalize_deg(xml::attr_f64(xfrm, "rot").unwrap_or(0.0) / 60_000.0);
        out.flip_h = xml::attr_bool(xfrm, "flipH").unwrap_or(false);
        out.flip_v = xml::attr_bool(xfrm, "flipV").unwrap_or(false);
    }
    out
}

fn transform_node(node: &mut PptxNode, g: &GroupXfrm) {
    let sx = if g.ch_w.abs() > 1e-6 {
        g.ext_w / g.ch_w
    } else {
        1.0
    };
    let sy = if g.ch_h.abs() > 1e-6 {
        g.ext_h / g.ch_h
    } else {
        1.0
    };
    let gcx = g.off_x + g.ext_w / 2.0;
    let gcy = g.off_y + g.ext_h / 2.0;

    let w = (node.w * sx).max(0.0);
    let h = (node.h * sy).max(0.0);
    let x = g.off_x + (node.x - g.ch_off_x) * sx;
    let y = g.off_y + (node.y - g.ch_off_y) * sy;

    if let Some(path) = &node.path {
        node.path = Some(geometry::scale_path(path, sx.abs(), sy.abs()));
    }
    // 与 PowerPoint 一致：组合缩放只作用于几何，文本字号保持原值。

    let mut cx = x + w / 2.0;
    let mut cy = y + h / 2.0;
    if g.flip_h {
        cx = 2.0 * gcx - cx;
        node.flip_h = !node.flip_h;
    }
    if g.flip_v {
        cy = 2.0 * gcy - cy;
        node.flip_v = !node.flip_v;
    }
    // 单轴镜像会反转子节点的旋转方向；双轴镜像（等价 180° 旋转）不改变旋转角符号。
    let mut rotation = if g.flip_h ^ g.flip_v {
        -node.rotation
    } else {
        node.rotation
    };
    if g.rot.abs() > 1e-9 {
        let dx = cx - gcx;
        let dy = cy - gcy;
        let rad = g.rot.to_radians();
        let (sin, cos) = rad.sin_cos();
        cx = gcx + dx * cos - dy * sin;
        cy = gcy + dx * sin + dy * cos;
        rotation += g.rot;
    }
    node.rotation = normalize_deg(rotation);
    node.x = cx - w / 2.0;
    node.y = cy - h / 2.0;
    node.w = w;
    node.h = h;
}

fn resolve_group_fill(
    parser: &mut Parser,
    ctx: &ShapeCtx<'_>,
    group: XmlNode<'_, '_>,
    inherited: Option<&PptxFill>,
) -> Option<PptxFill> {
    if let Some(grp_pr) = xml::child(group, "grpSpPr") {
        if let Some(fill_node) = find_fill_child(grp_pr) {
            return parse_fill_template(fill_node).and_then(|tpl| {
                resolve_fill_template_with_pkg(
                    parser, ctx.part, ctx.rels, &tpl, ctx.theme, ctx.map, None,
                )
            });
        }
        if xml::child(grp_pr, "grpFill").is_some() {
            return inherited.cloned();
        }
    }
    inherited.cloned()
}

fn parse_group(
    parser: &mut Parser,
    ctx: &ShapeCtx<'_>,
    group: XmlNode<'_, '_>,
    inherited_group_fill: Option<&PptxFill>,
) -> Result<Vec<PptxNode>> {
    let group_fill = resolve_group_fill(parser, ctx, group, inherited_group_fill);
    let mut nodes = Vec::new();
    for child in xml::expanded_children(group) {
        let mut child_nodes = parse_shape_element(parser, ctx, child, group_fill.as_ref())?;
        nodes.append(&mut child_nodes);
    }
    let gxfrm = parse_group_xfrm(group);
    for node in &mut nodes {
        transform_node(node, &gxfrm);
    }
    Ok(nodes)
}

fn frame_group_xfrm(xfrm: &Xfrm) -> GroupXfrm {
    GroupXfrm {
        off_x: xfrm.x,
        off_y: xfrm.y,
        ext_w: xfrm.w,
        ext_h: xfrm.h,
        ch_off_x: 0.0,
        ch_off_y: 0.0,
        ch_w: xfrm.w,
        ch_h: xfrm.h,
        rot: xfrm.rot,
        flip_h: xfrm.flip_h,
        flip_v: xfrm.flip_v,
    }
}

fn parse_graphic_frame(
    parser: &mut Parser,
    ctx: &ShapeCtx<'_>,
    frame: XmlNode<'_, '_>,
) -> Result<Vec<PptxNode>> {
    let nv = xml::child(frame, "nvGraphicFramePr");
    let c_nv_pr = nv.and_then(|n| xml::child(n, "cNvPr"));
    let id = node_id(parser, ctx, c_nv_pr);
    let xfrm = xml::child(frame, "xfrm").and_then(parse_xfrm_node);
    let Some(xfrm) = xfrm else {
        parser.warn(format!("图形框缺少位置信息，已跳过: {id}"));
        return Ok(Vec::new());
    };
    let Some(graphic_data) =
        xml::child(frame, "graphic").and_then(|g| xml::child(g, "graphicData"))
    else {
        parser.warn(format!("图形框缺少 graphicData: {id}"));
        return Ok(Vec::new());
    };
    let uri = xml::attr(graphic_data, "uri").unwrap_or("").to_lowercase();
    if uri.contains("/table")
        && let Some(tbl) = xml::child(graphic_data, "tbl")
    {
        return parse_table(parser, ctx, tbl, &id, &xfrm);
    }
    let label = if uri.contains("/chart") {
        "chart".to_string()
    } else if uri.contains("/diagram") {
        "smartart".to_string()
    } else if uri.contains("/ole") {
        "ole".to_string()
    } else {
        uri.rsplit('/').next().unwrap_or("graphicFrame").to_string()
    };
    Ok(vec![PptxNode {
        id,
        node_type: PptxNodeType::Unsupported,
        x: xfrm.x,
        y: xfrm.y,
        w: xfrm.w.max(0.0),
        h: xfrm.h.max(0.0),
        rotation: xfrm.rot,
        flip_h: xfrm.flip_h,
        flip_v: xfrm.flip_v,
        fill: None,
        stroke: None,
        borders: None,
        shadow: None,
        glow: None,
        inner_shadow: None,
        soft_edge: None,
        reflection: None,
        preset: None,
        path: Some(geometry::rect_path(xfrm.w.max(0.0), xfrm.h.max(0.0))),
        text: None,
        src: None,
        source_part: None,
        crop: None,
        stretch: None,
        tile: None,
        blip_effects: None,
        image_size: None,
        label: Some(label),
    }])
}

fn prefix_sums(values: &[f64]) -> Vec<f64> {
    let mut out = Vec::with_capacity(values.len() + 1);
    let mut sum = 0.0;
    out.push(0.0);
    for v in values {
        sum += *v;
        out.push(sum);
    }
    out
}

fn parse_cell_anchor(value: &str) -> Option<PptxAnchor> {
    match value.trim() {
        "t" => Some(PptxAnchor::Top),
        "ctr" => Some(PptxAnchor::Middle),
        "b" => Some(PptxAnchor::Bottom),
        _ => None,
    }
}

#[cfg(test)]
fn parse_cell_borders(
    tc_pr: XmlNode<'_, '_>,
    theme: &Theme,
    map: &ColorMap,
) -> Option<PptxBorders> {
    let side = |name: &str| {
        let ln = xml::child(tc_pr, name)?;
        let spec = parse_line_node(ln);
        resolve_line_spec(theme, map, &spec)
    };
    let borders = PptxBorders {
        top: side("lnT"),
        right: side("lnR"),
        bottom: side("lnB"),
        left: side("lnL"),
    };
    (!borders.is_empty()).then_some(borders)
}

fn resolve_raw_fill_spec(
    parser: &mut Parser,
    base_part: &str,
    rels: Option<&Relationships>,
    spec: &RawFillSpec,
    theme: &Theme,
    map: &ColorMap,
) -> Option<PptxFill> {
    match spec {
        RawFillSpec::Fill(FillTemplate::None) => None,
        RawFillSpec::Fill(tpl @ FillTemplate::Blip { .. }) => {
            let rels = rels?;
            resolve_fill_template_with_pkg(parser, base_part, rels, tpl, theme, map, None)
        },
        RawFillSpec::Fill(tpl) => tpl.resolve_with(theme, map, None),
        RawFillSpec::Ref { idx, ph } => {
            let ph_rgb = resolve_ph_rgb(theme, map, ph.as_ref(), None);
            let tpl = if *idx >= 1001 {
                theme.bg_fill_styles.get(idx.checked_sub(1001)?)?
            } else {
                theme.fill_styles.get(idx.checked_sub(1)?)?
            };
            tpl.resolve_with(theme, map, ph_rgb)
        },
    }
}

fn normalize_border_width(width: Option<f64>) -> f64 {
    let w = width.unwrap_or(9525.0);
    if w.is_finite() && w > 0.0 { w } else { 9525.0 }
}

fn normalize_border_dash(dash: Option<String>) -> Option<String> {
    dash.filter(|d| !d.trim().is_empty() && !d.eq_ignore_ascii_case("solid"))
}

fn resolve_style_border(raw: &RawBorder, theme: &Theme, map: &ColorMap) -> Option<PptxStroke> {
    match raw {
        RawBorder::Clear => None,
        RawBorder::Line { width, dash, fill } => {
            let fill = fill.as_deref()?;
            if matches!(fill, FillTemplate::None) {
                return None;
            }
            let color = resolve_template_fill_no_pkg(theme, map, fill, None)
                .as_ref()
                .and_then(stroke_color_from_fill)?;
            Some(PptxStroke {
                color,
                width_emu: normalize_border_width(*width),
                dash: normalize_border_dash(dash.clone()),
                cap: None,
                join: None,
                miter_limit: None,
                head: None,
                tail: None,
            })
        },
        RawBorder::Ref { idx, ph } => {
            let lt = theme.line_styles.get(idx.checked_sub(1)?)?;
            if matches!(lt.fill, FillTemplate::None) {
                return None;
            }
            let ph_rgb = resolve_ph_rgb(theme, map, ph.as_ref(), None);
            let color = resolve_template_fill_no_pkg(theme, map, &lt.fill, ph_rgb)
                .as_ref()
                .and_then(stroke_color_from_fill)?;
            Some(PptxStroke {
                color,
                width_emu: normalize_border_width(Some(lt.width_emu)),
                dash: normalize_border_dash(lt.dash.clone()),
                cap: lt.cap.clone(),
                join: lt.join.clone(),
                miter_limit: lt.miter_limit,
                head: lt.head.clone(),
                tail: lt.tail.clone(),
            })
        },
    }
}

fn parse_table(
    parser: &mut Parser,
    ctx: &ShapeCtx<'_>,
    tbl: XmlNode<'_, '_>,
    frame_id: &str,
    xfrm: &Xfrm,
) -> Result<Vec<PptxNode>> {
    let mut widths: Vec<f64> = xml::child(tbl, "tblGrid")
        .map(|grid| {
            xml::children(grid, "gridCol")
                .into_iter()
                .map(|c| xml::attr_f64(c, "w").unwrap_or(0.0).max(0.0))
                .collect()
        })
        .unwrap_or_default();
    if widths.is_empty() {
        widths.push(if xfrm.w > 0.0 { xfrm.w } else { 1.0 });
    }
    if widths.iter().all(|w| *w <= 0.0) {
        widths.fill(1.0);
    }
    let sum_w: f64 = widths.iter().sum();
    let table_w = if xfrm.w > 0.0 { xfrm.w } else { sum_w };
    let scale_x = if sum_w > 0.0 { table_w / sum_w } else { 1.0 };
    let scaled_widths: Vec<f64> = widths.iter().map(|w| w * scale_x).collect();

    let rows = xml::children(tbl, "tr");
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let mut row_heights: Vec<f64> = rows
        .iter()
        .map(|tr| xml::attr_f64(*tr, "h").unwrap_or(0.0).max(0.0))
        .collect();
    if row_heights.iter().sum::<f64>() <= 0.0 {
        let default_h = if xfrm.h > 0.0 {
            xfrm.h / rows.len() as f64
        } else {
            1.0
        };
        row_heights.fill(default_h);
    }
    let sum_h: f64 = row_heights.iter().sum();
    let table_h = if xfrm.h > 0.0 { xfrm.h } else { sum_h };
    let scale_y = if sum_h > 0.0 { table_h / sum_h } else { 1.0 };
    let scaled_heights: Vec<f64> = row_heights.iter().map(|h| h * scale_y).collect();

    if rows.len().saturating_mul(scaled_widths.len()) > 200_000 {
        return Err(QuickLookError::PptxTooLarge);
    }

    let col_prefix = prefix_sums(&scaled_widths);
    let row_prefix = prefix_sums(&scaled_heights);
    let mut base_list = ctx.default_style.clone();
    base_list = base_list.overlay(&ctx.master_styles.other);

    let tbl_pr = xml::child(tbl, "tblPr");
    let flags = parse_table_flags(tbl_pr);
    let style_id = tbl_pr
        .and_then(|pr| xml::child(pr, "tableStyleId"))
        .map(xml::text_content)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| ctx.table_styles.default_style_id.clone());
    let style_def: Option<TableStyleDef> = style_id
        .as_deref()
        .and_then(|id| ctx.table_styles.resolve_style(id));
    let style_rels = if ctx.table_styles.part.is_empty() {
        None
    } else {
        Some(parser.pkg.rels(&ctx.table_styles.part))
    };

    let table_bg_fill = if let Some(node) = tbl_pr.and_then(find_fill_child) {
        parse_fill_template(node).and_then(|tpl| {
            resolve_fill_template_with_pkg(
                parser, ctx.part, ctx.rels, &tpl, ctx.theme, ctx.map, None,
            )
        })
    } else if let Some(spec) = style_def.as_ref().and_then(|s| s.tbl_bg.as_ref()) {
        resolve_raw_fill_spec(
            parser,
            &ctx.table_styles.part,
            style_rels.as_ref(),
            spec,
            ctx.theme,
            ctx.map,
        )
    } else {
        None
    };

    let mut out = Vec::new();
    let frame_xfrm = frame_group_xfrm(xfrm);
    let row_count = scaled_heights.len();
    let col_count = scaled_widths.len();
    for (r_idx, tr) in rows.iter().enumerate() {
        let mut col = 0usize;
        for tc in xml::children(*tr, "tc") {
            let grid_span = xml::attr_u32(tc, "gridSpan").unwrap_or(1).max(1) as usize;
            let row_span = xml::attr_u32(tc, "rowSpan").unwrap_or(1).max(1) as usize;
            let h_merge = xml::attr_bool(tc, "hMerge").unwrap_or(false);
            let v_merge = xml::attr_bool(tc, "vMerge").unwrap_or(false);
            if col >= col_count {
                break;
            }
            if !h_merge && !v_merge {
                let col_end_exclusive = (col + grid_span).min(col_count);
                let row_end_exclusive = (r_idx + row_span).min(row_count);
                let col_end = col_end_exclusive.saturating_sub(1).max(col);
                let row_end = row_end_exclusive.saturating_sub(1).max(r_idx);
                let x = col_prefix[col];
                let w = col_prefix[col_end_exclusive] - x;
                let y = row_prefix[r_idx];
                let h = row_prefix[row_end_exclusive] - y;

                let regions = style_def
                    .as_ref()
                    .map(|def| {
                        def.active_regions(
                            &flags, r_idx, col, row_end, col_end, row_count, col_count,
                        )
                    })
                    .unwrap_or_default();

                let mut style_fill_spec: Option<&RawFillSpec> = None;
                let mut text_overlay = TableTextOverlay::default();
                let mut style_sides: [Option<PptxStroke>; 4] = [None, None, None, None];
                let side_order = [
                    BorderSide::Top,
                    BorderSide::Right,
                    BorderSide::Bottom,
                    BorderSide::Left,
                ];
                for region in &regions {
                    if let Some(spec) = region.style.fill.as_ref() {
                        style_fill_spec = Some(spec);
                    }
                    text_overlay.apply(&region.style.text);
                    for (idx, side) in side_order.iter().copied().enumerate() {
                        if let Some(raw) = region.style.borders.effective_border(
                            region.kind,
                            side,
                            r_idx,
                            col,
                            row_end,
                            col_end,
                            row_count,
                            col_count,
                        ) {
                            style_sides[idx] = resolve_style_border(raw, ctx.theme, ctx.map);
                        }
                    }
                }

                let tc_pr = xml::child(tc, "tcPr");
                let explicit_fill = if let Some(node) = tc_pr.and_then(find_fill_child) {
                    parse_fill_template(node).and_then(|tpl| {
                        resolve_fill_template_with_pkg(
                            parser, ctx.part, ctx.rels, &tpl, ctx.theme, ctx.map, None,
                        )
                    })
                } else if let Some(spec) = style_fill_spec {
                    resolve_raw_fill_spec(
                        parser,
                        &ctx.table_styles.part,
                        style_rels.as_ref(),
                        spec,
                        ctx.theme,
                        ctx.map,
                    )
                } else {
                    None
                };
                let fill = explicit_fill.or_else(|| table_bg_fill.clone());

                let mut final_sides = style_sides;
                if let Some(pr) = tc_pr {
                    for (name, idx) in [("lnT", 0usize), ("lnR", 1), ("lnB", 2), ("lnL", 3)] {
                        if let Some(ln) = xml::child(pr, name) {
                            let spec = parse_line_node(ln);
                            final_sides[idx] = resolve_line_spec(ctx.theme, ctx.map, &spec);
                        }
                    }
                }
                let borders = PptxBorders {
                    top: final_sides[0].take(),
                    right: final_sides[1].take(),
                    bottom: final_sides[2].take(),
                    left: final_sides[3].take(),
                };
                let borders = (!borders.is_empty()).then_some(borders);

                let mut text = None;
                let mut has_text = false;
                if let Some(tb) = xml::child(tc, "txBody") {
                    let defaults = BodyProps {
                        anchor: Some(PptxAnchor::Top),
                        l_ins: Some(91_440.0),
                        t_ins: Some(45_720.0),
                        r_ins: Some(91_440.0),
                        b_ins: Some(45_720.0),
                        wrap: Some(true),
                        ..BodyProps::default()
                    };
                    let mut cell = BodyProps::default();
                    if let Some(pr) = tc_pr {
                        cell.anchor = xml::attr(pr, "anchor").and_then(parse_cell_anchor);
                        cell.l_ins = xml::attr_f64(pr, "marL");
                        cell.t_ins = xml::attr_f64(pr, "marT");
                        cell.r_ins = xml::attr_f64(pr, "marR");
                        cell.b_ins = xml::attr_f64(pr, "marB");
                        cell.vert = xml::attr(pr, "vert").map(text::parse_vertical);
                    }
                    let inherited = defaults.overlay(&cell);
                    let lists = [base_list.clone(), text_overlay.to_list_style()];
                    let body = text::parse_text_body(tb, &lists, &inherited, ctx.theme, ctx.map);
                    has_text = text::body_has_text(&body);
                    if has_text {
                        text = Some(body);
                    }
                }
                if !has_text && fill.is_none() && borders.is_none() {
                    col += grid_span;
                    continue;
                }

                let mut node =
                    PptxNode::shape(format!("{}{}-r{}c{}", ctx.id_prefix, frame_id, r_idx, col));
                node.x = x;
                node.y = y;
                node.w = w;
                node.h = h;
                node.fill = fill;
                node.borders = borders;
                node.preset = Some("rect".to_string());
                node.path = Some(geometry::rect_path(w, h));
                node.text = text;
                transform_node(&mut node, &frame_xfrm);
                out.push(node);
            }
            col += grid_span;
        }
    }
    Ok(out)
}

fn parse_bg_spec(root: XmlNode<'_, '_>) -> Option<FillSpec> {
    let c_sld = xml::child(root, "cSld")?;
    let bg = xml::child(c_sld, "bg")?;
    if let Some(bg_pr) = xml::child(bg, "bgPr") {
        let fill_node = bg_pr.children().find(|c| {
            c.is_element()
                && matches!(
                    c.tag_name().name(),
                    "noFill" | "solidFill" | "gradFill" | "pattFill" | "blipFill"
                )
        });
        let tpl = fill_node
            .and_then(parse_fill_template)
            .unwrap_or(FillTemplate::None);
        return Some(FillSpec::Template(tpl));
    }
    if let Some(bg_ref) = xml::child(bg, "bgRef") {
        let idx = xml::attr_u32(bg_ref, "idx").unwrap_or(0) as usize;
        let ph = xml::first_element_child(bg_ref).and_then(parse_color_template);
        return Some(FillSpec::ThemeBgFill { idx, ph });
    }
    None
}

fn parse_notes(
    parser: &mut Parser,
    slide_part: &str,
    slide_rels: &Relationships,
) -> Option<String> {
    let rel = slide_rels.find_by_type_suffix("/notesSlide")?;
    let part = parser.pkg.resolve_rel(slide_part, rel)?;
    let text = match parser.pkg.read_text(&part) {
        Ok(Some(t)) => t,
        _ => return None,
    };
    let doc = match xml::parse_doc(&text, &part) {
        Ok(d) => d,
        Err(_) => return None,
    };
    let root = doc.root_element();
    let sp_tree = xml::child(root, "cSld").and_then(|c| xml::child(c, "spTree"))?;
    let mut lines = Vec::new();
    for child in xml::expanded_children(sp_tree) {
        if child.tag_name().name() != "sp" || !is_notes_text_shape(child) {
            continue;
        }
        if let Some(tb) = xml::child(child, "txBody") {
            let plain = text::text_body_plain(tb);
            if !plain.trim().is_empty() {
                lines.push(plain);
            }
        }
    }
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// 过滤备注页中的页码、页眉页脚、日期等占位符，只保留正文/普通文本框。
fn is_notes_text_shape(sp: XmlNode<'_, '_>) -> bool {
    let Some(ph) = xml::child(sp, "nvSpPr")
        .and_then(|nv| xml::child(nv, "nvPr"))
        .and_then(|nv_pr| xml::child(nv_pr, "ph"))
    else {
        return true;
    };
    let kind = xml::attr(ph, "type").unwrap_or("body");
    !matches!(kind, "sldNum" | "hdr" | "ftr" | "dt" | "sldImg")
}

pub(crate) fn parse_slide(parser: &mut Parser, part: &str, index: u32) -> Result<PptxSlide> {
    let slide_rels = parser.pkg.rels(part);
    let layout_part = slide_rels
        .find_by_type_suffix("/slideLayout")
        .and_then(|r| parser.pkg.resolve_rel(part, r));
    let env = get_env(parser, layout_part.as_deref())?;
    let Some(slide_text) = parser.pkg.read_text(part)? else {
        parser.warn(format!("缺少幻灯片部件: {part}"));
        let background = env
            .layout_background
            .clone()
            .or_else(|| env.master_background.clone())
            .flatten();
        return Ok(PptxSlide {
            index,
            background,
            nodes: Vec::new(),
            // 幻灯片部件缺失时无法读取 show 属性
            hidden: false,
            notes: None,
        });
    };
    let doc = xml::parse_doc(&slide_text, part)?;
    let root = doc.root_element();
    // `p:sld/@show` 缺省为 true；show="0" 表示隐藏幻灯片（普通视图仍渲染）。
    let hidden = !xml::attr_bool(root, "show").unwrap_or(true);
    let mut map = env.base_map.clone();
    apply_clr_map_override(root, &mut map);
    let default_style = parser.default_text_style.clone();
    let table_styles = parser.table_styles.clone();
    let ctx = ShapeCtx {
        part,
        rels: &slide_rels,
        theme: &env.theme,
        map: &map,
        master_styles: &env.master_styles,
        default_style: &default_style,
        layout_phs: &env.layout_placeholders,
        master_phs: &env.master_placeholders,
        table_styles: &table_styles,
        id_prefix: "",
    };

    let background = match parse_bg_spec(root) {
        Some(spec) => resolve_fill_spec(parser, part, &slide_rels, &spec, &env.theme, &map, None),
        None => env
            .layout_background
            .clone()
            .or_else(|| env.master_background.clone())
            .flatten(),
    };

    let mut nodes = Vec::new();
    let slide_hides_master = !show_master_shapes(root);
    if !slide_hides_master && env.layout_show_master {
        let master_nodes = env.master_nodes.clone();
        append_nodes(parser, &mut nodes, master_nodes)?;
    }
    let layout_nodes = env.layout_nodes.clone();
    append_nodes(parser, &mut nodes, layout_nodes)?;

    if let Some(sp_tree) = xml::child(root, "cSld").and_then(|c| xml::child(c, "spTree")) {
        for child in xml::expanded_children(sp_tree) {
            let child_nodes = parse_shape_element(parser, &ctx, child, None)?;
            append_nodes(parser, &mut nodes, child_nodes)?;
        }
    }

    let notes = parse_notes(parser, part, &slide_rels);
    Ok(PptxSlide { index, background, nodes, hidden, notes })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group_xfrm(rot: f64, flip_h: bool, flip_v: bool) -> GroupXfrm {
        GroupXfrm {
            off_x: 0.0,
            off_y: 0.0,
            ext_w: 100.0,
            ext_h: 100.0,
            ch_off_x: 0.0,
            ch_off_y: 0.0,
            ch_w: 100.0,
            ch_h: 100.0,
            rot,
            flip_h,
            flip_v,
        }
    }

    #[test]
    fn show_master_shapes_accepts_xml_boolean_forms() {
        let enabled = |doc: &roxmltree::Document<'_>| show_master_shapes(doc.root_element());
        let off_false = xml::parse_doc(
            r#"<p:sldLayout xmlns:p="urn:p" showMasterSp="false"/>"#,
            "t",
        )
        .unwrap();
        assert!(!enabled(&off_false));
        let off_zero =
            xml::parse_doc(r#"<p:sldLayout xmlns:p="urn:p" showMasterSp="0"/>"#, "t").unwrap();
        assert!(!enabled(&off_zero));
        let on_true =
            xml::parse_doc(r#"<p:sldLayout xmlns:p="urn:p" showMasterSp="true"/>"#, "t").unwrap();
        assert!(enabled(&on_true));
        let default = xml::parse_doc(r#"<p:sldLayout xmlns:p="urn:p"/>"#, "t").unwrap();
        assert!(enabled(&default));
    }

    #[test]
    fn group_flip_negates_child_rotation() {
        let mut node = PptxNode::shape("a".to_string());
        node.x = 0.0;
        node.y = 0.0;
        node.w = 100.0;
        node.h = 100.0;
        node.rotation = 90.0;
        transform_node(&mut node, &group_xfrm(0.0, true, false));
        assert_eq!(node.rotation, 270.0);
        assert!(node.flip_h);
        assert!(!node.flip_v);
    }

    #[test]
    fn group_flip_and_rotation_combine_with_child_rotation() {
        let mut node = PptxNode::shape("a".to_string());
        node.x = 0.0;
        node.y = 0.0;
        node.w = 100.0;
        node.h = 100.0;
        node.rotation = 90.0;
        transform_node(&mut node, &group_xfrm(30.0, false, true));
        assert_eq!(node.rotation, 300.0);
        assert!(node.flip_v);
    }

    #[test]
    fn double_group_flip_preserves_child_rotation() {
        let mut node = PptxNode::shape("a".to_string());
        node.x = 0.0;
        node.y = 0.0;
        node.w = 100.0;
        node.h = 100.0;
        node.rotation = 90.0;
        transform_node(&mut node, &group_xfrm(0.0, true, true));
        assert_eq!(node.rotation, 90.0);
        assert!(node.flip_h);
        assert!(node.flip_v);
    }

    #[test]
    fn parses_outer_shadow_effect() {
        let xml = r#"<p:spPr xmlns:p="urn:p" xmlns:a="urn:a">
            <a:effectLst>
              <a:outerShdw blurRad="63500" dist="38100" dir="2700000" algn="ctr" rotWithShape="0">
                <a:prstClr val="black"><a:alpha val="40000"/></a:prstClr>
              </a:outerShdw>
            </a:effectLst>
          </p:spPr>"#;
        let doc = xml::parse_doc(xml, "shadow").unwrap();
        let shadow = parse_shape_effect(
            Some(doc.root_element()),
            None,
            &Theme::default(),
            &ColorMap::default(),
            None,
            false,
        )
        .shadow
        .expect("shadow");
        assert_eq!(shadow.color, "rgba(0, 0, 0, 0.4)");
        assert_eq!(shadow.blur_emu, 63_500.0);
        assert!(shadow.offset_x_emu > 0.0);
        assert!(shadow.offset_y_emu > 0.0);
    }

    #[test]
    fn effect_ref_uses_theme_effect_style_and_own_effect_wins() {
        use super::super::theme::{EffectTemplate, ShadowTemplate};

        let mut theme = Theme::default();
        theme
            .colors
            .insert("accent1".to_string(), [0x11, 0x22, 0x33]);
        let color_doc = xml::parse_doc(
            r#"<a:schemeClr xmlns:a="urn:a" val="phClr"><a:alpha val="50000"/></a:schemeClr>"#,
            "color",
        )
        .unwrap();
        theme.effect_styles = vec![EffectTemplate {
            shadow: Some(ShadowTemplate {
                color: Some(parse_color_template(color_doc.root_element()).unwrap()),
                blur_emu: 63_500.0,
                dist_emu: 38_100.0,
                dir_deg: 270.0,
            }),
            glow: None,
            inner_shadow: None,
            soft_edge: None,
            reflection: None,
        }];

        let style_doc = xml::parse_doc(
            r#"<p:style xmlns:p="urn:p" xmlns:a="urn:a"><a:effectRef idx="1"><a:schemeClr val="accent1"/></a:effectRef></p:style>"#,
            "style",
        )
        .unwrap();
        let effect = parse_shape_effect(
            None,
            Some(style_doc.root_element()),
            &theme,
            &ColorMap::default(),
            None,
            false,
        );
        let shadow = effect
            .shadow
            .expect("effectRef should resolve theme shadow");
        assert_eq!(shadow.color, "rgba(17, 34, 51, 0.5)");
        assert_eq!(shadow.blur_emu, 63_500.0);
        assert!(shadow.offset_x_emu.abs() < 1e-6);
        assert!((shadow.offset_y_emu + 38_100.0).abs() < 1e-6);

        let own_doc = xml::parse_doc(
            r#"<p:spPr xmlns:p="urn:p" xmlns:a="urn:a"><a:effectLst><a:outerShdw blurRad="1000" dist="0" dir="0"><a:srgbClr val="FF0000"/></a:outerShdw></a:effectLst></p:spPr>"#,
            "spPr",
        )
        .unwrap();
        let own = parse_shape_effect(
            Some(own_doc.root_element()),
            Some(style_doc.root_element()),
            &theme,
            &ColorMap::default(),
            None,
            false,
        );
        let own_shadow = own.shadow.expect("own effectLst should win");
        assert_eq!(own_shadow.color, "#FF0000");
        assert_eq!(own_shadow.blur_emu, 1000.0);
    }

    #[test]
    fn cell_borders_preserve_each_side_independently() {
        let xml = r#"<a:tcPr xmlns:a="urn:a">
            <a:lnT><a:noFill/></a:lnT>
            <a:lnR w="12700"><a:solidFill><a:srgbClr val="00FF00"/></a:solidFill></a:lnR>
            <a:lnB w="12700"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:lnB>
          </a:tcPr>"#;
        let doc = xml::parse_doc(xml, "tcPr").unwrap();
        let borders =
            parse_cell_borders(doc.root_element(), &Theme::default(), &ColorMap::default())
                .expect("should have borders");
        assert!(borders.top.is_none());
        assert!(borders.left.is_none());
        let right = borders.right.expect("right border");
        assert_eq!(right.color, "#00FF00");
        assert_eq!(right.width_emu, 12_700.0);
        let bottom = borders.bottom.expect("bottom border");
        assert_eq!(bottom.color, "#FF0000");
        assert_eq!(bottom.width_emu, 12_700.0);
    }

    #[test]
    fn parses_line_cap_join_and_arrow_heads() {
        let xml = r#"<p:spPr xmlns:p="urn:p" xmlns:a="urn:a"><a:ln w="25400" cap="sq">
            <a:solidFill><a:srgbClr val="112233"/></a:solidFill>
            <a:prstDash val="dash"/>
            <a:miter lim="400000"/>
            <a:headEnd type="triangle" w="lg" len="sm"/>
            <a:tailEnd type="none"/>
          </a:ln></p:spPr>"#;
        let doc = xml::parse_doc(xml, "ln").unwrap();
        let spec = parse_shape_line_spec(Some(doc.root_element()), None).expect("line spec");
        let stroke = resolve_line_spec(&Theme::default(), &ColorMap::default(), &spec)
            .expect("stroke should resolve");
        assert_eq!(stroke.color, "#112233");
        assert_eq!(stroke.width_emu, 25_400.0);
        assert_eq!(stroke.dash.as_deref(), Some("dash"));
        assert_eq!(stroke.cap.as_deref(), Some("square"));
        assert_eq!(stroke.join.as_deref(), Some("miter"));
        assert_eq!(stroke.miter_limit, Some(4.0));
        let head = stroke.head.expect("head arrow");
        assert_eq!(head.kind, "triangle");
        assert_eq!(head.width.as_deref(), Some("lg"));
        assert_eq!(head.length.as_deref(), Some("sm"));
        assert!(stroke.tail.is_none());
    }

    #[test]
    fn parses_inner_shadow_soft_edge_and_reflection() {
        let xml = r#"<p:spPr xmlns:p="urn:p" xmlns:a="urn:a">
            <a:effectLst>
              <a:innerShdw blurRad="25400" dist="12700" dir="5400000">
                <a:srgbClr val="0000FF"/>
              </a:innerShdw>
              <a:softEdge rad="63500"/>
              <a:reflection blurRad="12700" stA="38000" endA="300" endPos="28000" dist="5000" dir="5400000" fadeDir="5400000" sy="-100000" algn="bl"/>
            </a:effectLst>
          </p:spPr>"#;
        let doc = xml::parse_doc(xml, "effectLst").unwrap();
        let effect = parse_shape_effect(
            Some(doc.root_element()),
            None,
            &Theme::default(),
            &ColorMap::default(),
            None,
            false,
        );
        let inner = effect.inner_shadow.expect("inner shadow");
        assert_eq!(inner.color, "#0000FF");
        assert_eq!(inner.blur_emu, 25_400.0);
        assert!(inner.offset_x_emu.abs() < 1e-6);
        assert!((inner.offset_y_emu - 12_700.0).abs() < 1e-6);
        let soft = effect.soft_edge.expect("soft edge");
        assert_eq!(soft.radius_emu, 63_500.0);
        let reflection = effect.reflection.expect("reflection");
        assert_eq!(reflection.blur_emu, 12_700.0);
        assert!((reflection.start_opacity - 0.38).abs() < 1e-9);
        assert!((reflection.end_opacity - 0.003).abs() < 1e-9);
        assert!((reflection.end_pos - 0.28).abs() < 1e-9);
        assert!((reflection.offset_y_emu - 5_000.0).abs() < 1e-6);
        assert!((reflection.scale_y + 1.0).abs() < 1e-9);
        assert_eq!(reflection.alignment, "bl");
        assert!((reflection.fade_dir_deg - 90.0).abs() < 1e-9);
    }
}
