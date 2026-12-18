//! 表格样式解析（`ppt/tableStyles.xml`）、内置样式映射与条件区域计算。

use std::collections::HashMap;

use quicklook_error::Result;

use super::color::{ColorTemplate, parse_color_template};
use super::table_builtin;
use super::theme::FillTemplate;
use super::xml::{self, XmlNode};

#[derive(Debug, Clone, Default)]
pub(crate) struct TableStyles {
    /// `tableStyles.xml` 部件路径（样式内的 blip 填充关系需要）
    pub part: String,
    /// `a:tblStyleLst/@def`
    pub default_style_id: Option<String>,
    pub defs: HashMap<String, TableStyleDef>,
}

impl TableStyles {
    pub fn parse(text: &str, part: &str) -> Result<Self> {
        let doc = xml::parse_doc(text, part)?;
        let root = doc.root_element();
        let mut out = Self {
            part: part.to_string(),
            default_style_id: xml::attr(root, "def")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string),
            defs: HashMap::new(),
        };
        for style in root.children().filter(|c| xml::is_node(*c, "tblStyle")) {
            let Some(id) = xml::attr(style, "styleId")
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            out.defs
                .insert(id.to_string(), parse_table_style(style, id));
        }
        Ok(out)
    }

    /// 查找自定义样式；未命中时按 GUID 解析常见内置样式。
    pub fn resolve_style(&self, style_id: &str) -> Option<TableStyleDef> {
        if let Some(def) = self.defs.get(style_id) {
            return Some(def.clone());
        }
        if let Some((_, def)) = self
            .defs
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(style_id))
        {
            return Some(def.clone());
        }
        let inner = table_builtin::builtin_style_xml(style_id)?;
        let wrapped = format!(
            r#"<a:tblStyleLst xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">{inner}</a:tblStyleLst>"#
        );
        let doc = xml::parse_doc(&wrapped, "builtin-table-style").ok()?;
        let style = doc
            .root_element()
            .children()
            .find(|c| xml::is_node(*c, "tblStyle"))?;
        Some(parse_table_style(style, style_id))
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct TableStyleDef {
    pub tbl_bg: Option<RawFillSpec>,
    pub whole: TableRegionStyle,
    pub band1h: TableRegionStyle,
    pub band2h: TableRegionStyle,
    pub band1v: TableRegionStyle,
    pub band2v: TableRegionStyle,
    pub first_row: TableRegionStyle,
    pub last_row: TableRegionStyle,
    pub first_col: TableRegionStyle,
    pub last_col: TableRegionStyle,
    pub ne_cell: TableRegionStyle,
    pub nw_cell: TableRegionStyle,
    pub se_cell: TableRegionStyle,
    pub sw_cell: TableRegionStyle,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct TableRegionStyle {
    /// `None` 表示该区域不覆盖填充；`Fill(FillTemplate::None)` 表示显式清除。
    pub fill: Option<RawFillSpec>,
    pub borders: RawTableBorders,
    pub text: RawTextStyle,
}

#[derive(Debug, Clone)]
pub(crate) enum RawFillSpec {
    Fill(FillTemplate),
    Ref {
        idx: usize,
        ph: Option<ColorTemplate>,
    },
}

#[derive(Debug, Clone, Default)]
pub(crate) struct RawTableBorders {
    pub left: Option<RawBorder>,
    pub right: Option<RawBorder>,
    pub top: Option<RawBorder>,
    pub bottom: Option<RawBorder>,
    pub inside_h: Option<RawBorder>,
    pub inside_v: Option<RawBorder>,
}

#[derive(Debug, Clone)]
pub(crate) enum RawBorder {
    Clear,
    Line {
        width: Option<f64>,
        dash: Option<String>,
        fill: Option<Box<FillTemplate>>,
    },
    Ref {
        idx: usize,
        ph: Option<ColorTemplate>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BorderSide {
    Top,
    Right,
    Bottom,
    Left,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RegionKind {
    Whole,
    Band,
    FirstRow,
    LastRow,
    FirstCol,
    LastCol,
    NwCell,
    NeCell,
    SeCell,
    SwCell,
}

#[derive(Debug, Clone, Copy)]
enum BorderField {
    Left,
    Right,
    Top,
    Bottom,
    InsideH,
    InsideV,
}

fn direct_field(side: BorderSide) -> BorderField {
    match side {
        BorderSide::Left => BorderField::Left,
        BorderSide::Right => BorderField::Right,
        BorderSide::Top => BorderField::Top,
        BorderSide::Bottom => BorderField::Bottom,
    }
}

impl RawTableBorders {
    fn get(&self, field: BorderField) -> Option<&RawBorder> {
        match field {
            BorderField::Left => self.left.as_ref(),
            BorderField::Right => self.right.as_ref(),
            BorderField::Top => self.top.as_ref(),
            BorderField::Bottom => self.bottom.as_ref(),
            BorderField::InsideH => self.inside_h.as_ref(),
            BorderField::InsideV => self.inside_v.as_ref(),
        }
    }

    /// 把样式区域中的边框映射到单元格实际四边。区域缺失的边不覆盖下层；
    /// 条带区域优先取直接边，缺失时回退 `insideH` / `insideV`。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn effective_border(
        &self,
        kind: RegionKind,
        side: BorderSide,
        r: usize,
        c: usize,
        row_end: usize,
        col_end: usize,
        rows: usize,
        cols: usize,
    ) -> Option<&RawBorder> {
        let on_top = r == 0;
        let on_bottom = row_end + 1 >= rows;
        let on_left = c == 0;
        let on_right = col_end + 1 >= cols;
        if kind == RegionKind::Band {
            if let Some(line) = self.get(direct_field(side)) {
                return Some(line);
            }
            let interior = match side {
                BorderSide::Top => (!on_top).then_some(BorderField::InsideH),
                BorderSide::Bottom => (!on_bottom).then_some(BorderField::InsideH),
                BorderSide::Left => (!on_left).then_some(BorderField::InsideV),
                BorderSide::Right => (!on_right).then_some(BorderField::InsideV),
            };
            return interior.and_then(|field| self.get(field));
        }
        let field = match kind {
            RegionKind::Whole => match side {
                BorderSide::Top => {
                    if on_top {
                        BorderField::Top
                    } else {
                        BorderField::InsideH
                    }
                },
                BorderSide::Bottom => {
                    if on_bottom {
                        BorderField::Bottom
                    } else {
                        BorderField::InsideH
                    }
                },
                BorderSide::Left => {
                    if on_left {
                        BorderField::Left
                    } else {
                        BorderField::InsideV
                    }
                },
                BorderSide::Right => {
                    if on_right {
                        BorderField::Right
                    } else {
                        BorderField::InsideV
                    }
                },
            },
            RegionKind::FirstRow | RegionKind::LastRow => match side {
                BorderSide::Left | BorderSide::Right => {
                    if matches!(side, BorderSide::Left) && on_left {
                        BorderField::Left
                    } else if matches!(side, BorderSide::Right) && on_right {
                        BorderField::Right
                    } else {
                        BorderField::InsideV
                    }
                },
                BorderSide::Top | BorderSide::Bottom => direct_field(side),
            },
            RegionKind::FirstCol | RegionKind::LastCol => match side {
                BorderSide::Top | BorderSide::Bottom => {
                    if matches!(side, BorderSide::Top) && on_top {
                        BorderField::Top
                    } else if matches!(side, BorderSide::Bottom) && on_bottom {
                        BorderField::Bottom
                    } else {
                        BorderField::InsideH
                    }
                },
                BorderSide::Left | BorderSide::Right => direct_field(side),
            },
            RegionKind::NwCell
            | RegionKind::NeCell
            | RegionKind::SeCell
            | RegionKind::SwCell
            | RegionKind::Band => direct_field(side),
        };
        self.get(field)
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct RawTextStyle {
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub color: Option<ColorTemplate>,
    pub latin: Option<String>,
    pub ea: Option<String>,
    pub font_ref: Option<RawFontRef>,
}

#[derive(Debug, Clone)]
pub(crate) struct RawFontRef {
    pub idx: Option<String>,
    pub color: Option<ColorTemplate>,
}

/// 按区域优先级叠加后的单元格文本样式。
#[derive(Debug, Clone, Default)]
pub(crate) struct TableTextOverlay {
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub color: Option<ColorTemplate>,
    pub latin: Option<String>,
    pub ea: Option<String>,
}

impl TableTextOverlay {
    pub fn to_list_style(&self) -> super::text::ListStyle {
        super::text::table_text_list_style(
            self.bold,
            self.italic,
            self.color.clone(),
            self.latin.clone(),
            self.ea.clone(),
        )
    }

    pub fn apply(&mut self, raw: &RawTextStyle) {
        if let Some(v) = raw.bold {
            self.bold = Some(v);
        }
        if let Some(v) = raw.italic {
            self.italic = Some(v);
        }
        let font_ref_color = raw.font_ref.as_ref().and_then(|f| f.color.clone());
        if let Some(color) = raw.color.clone().or(font_ref_color) {
            self.color = Some(color);
        }
        let font_ref_idx = raw.font_ref.as_ref().and_then(|f| f.idx.as_deref());
        let (ref_latin, ref_ea) = match font_ref_idx.map(str::trim) {
            Some(idx) if idx.eq_ignore_ascii_case("major") => {
                (Some("+mj-lt".to_string()), Some("+mj-ea".to_string()))
            },
            Some(idx) if idx.eq_ignore_ascii_case("minor") => {
                (Some("+mn-lt".to_string()), Some("+mn-ea".to_string()))
            },
            _ => (None, None),
        };
        if let Some(latin) = raw.latin.clone().or(ref_latin) {
            self.latin = Some(latin);
        }
        if let Some(ea) = raw.ea.clone().or(ref_ea) {
            self.ea = Some(ea);
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct TableFlags {
    pub first_row: bool,
    pub first_col: bool,
    pub last_row: bool,
    pub last_col: bool,
    pub band_row: bool,
    pub band_col: bool,
}

pub(crate) fn parse_table_flags(tbl_pr: Option<XmlNode<'_, '_>>) -> TableFlags {
    let Some(pr) = tbl_pr else {
        return TableFlags::default();
    };
    let flag = |name: &str| xml::attr_bool(pr, name).unwrap_or(false);
    TableFlags {
        first_row: flag("firstRow"),
        first_col: flag("firstCol"),
        last_row: flag("lastRow"),
        last_col: flag("lastCol"),
        band_row: flag("bandRow"),
        band_col: flag("bandCol"),
    }
}

pub(crate) struct ActiveRegion<'a> {
    pub style: &'a TableRegionStyle,
    pub kind: RegionKind,
}

impl TableStyleDef {
    /// 按 ECMA-376 条件区域叠加顺序返回生效区域；`row_end` / `col_end`
    /// 为合并单元格覆盖到的最后一行/列（含）。后者覆盖前者。
    #[allow(clippy::too_many_arguments)]
    pub fn active_regions(
        &self,
        flags: &TableFlags,
        r: usize,
        c: usize,
        row_end: usize,
        col_end: usize,
        rows: usize,
        cols: usize,
    ) -> Vec<ActiveRegion<'_>> {
        let mut out = Vec::with_capacity(12);
        out.push(ActiveRegion {
            style: &self.whole,
            kind: RegionKind::Whole,
        });
        let row_start = usize::from(flags.first_row);
        let body_rows = rows
            .saturating_sub(usize::from(flags.first_row))
            .saturating_sub(usize::from(flags.last_row));
        let col_start = usize::from(flags.first_col);
        let body_cols = cols
            .saturating_sub(usize::from(flags.first_col))
            .saturating_sub(usize::from(flags.last_col));
        if flags.band_row
            && body_rows > 0
            && let Some(body_row) = r.checked_sub(row_start)
            && body_row < body_rows
        {
            let style = if body_row % 2 == 0 {
                &self.band1h
            } else {
                &self.band2h
            };
            out.push(ActiveRegion { style, kind: RegionKind::Band });
        }
        if flags.band_col
            && body_cols > 0
            && let Some(body_col) = c.checked_sub(col_start)
            && body_col < body_cols
        {
            let style = if body_col % 2 == 0 {
                &self.band1v
            } else {
                &self.band2v
            };
            out.push(ActiveRegion { style, kind: RegionKind::Band });
        }
        let first_r = flags.first_row && r == 0;
        let last_r = flags.last_row && row_end + 1 >= rows;
        let first_c = flags.first_col && c == 0;
        let last_c = flags.last_col && col_end + 1 >= cols;
        if last_c {
            out.push(ActiveRegion {
                style: &self.last_col,
                kind: RegionKind::LastCol,
            });
        }
        if first_c {
            out.push(ActiveRegion {
                style: &self.first_col,
                kind: RegionKind::FirstCol,
            });
        }
        if last_r {
            out.push(ActiveRegion {
                style: &self.last_row,
                kind: RegionKind::LastRow,
            });
        }
        if last_r && last_c {
            out.push(ActiveRegion {
                style: &self.se_cell,
                kind: RegionKind::SeCell,
            });
        }
        if last_r && first_c {
            out.push(ActiveRegion {
                style: &self.sw_cell,
                kind: RegionKind::SwCell,
            });
        }
        if first_r {
            out.push(ActiveRegion {
                style: &self.first_row,
                kind: RegionKind::FirstRow,
            });
        }
        if first_r && last_c {
            out.push(ActiveRegion {
                style: &self.ne_cell,
                kind: RegionKind::NeCell,
            });
        }
        if first_r && first_c {
            out.push(ActiveRegion {
                style: &self.nw_cell,
                kind: RegionKind::NwCell,
            });
        }
        out
    }
}

fn parse_table_style(style: XmlNode<'_, '_>, style_id: &str) -> TableStyleDef {
    let mut def = TableStyleDef {
        tbl_bg: xml::child(style, "tblBg").and_then(parse_tbl_bg),
        ..TableStyleDef::default()
    };
    def.whole = parse_region(style, "wholeTbl");
    def.band1h = parse_region(style, "band1H");
    def.band2h = parse_region(style, "band2H");
    def.band1v = parse_region(style, "band1V");
    def.band2v = parse_region(style, "band2V");
    def.first_row = parse_region(style, "firstRow");
    def.last_row = parse_region(style, "lastRow");
    def.first_col = parse_region(style, "firstCol");
    def.last_col = parse_region(style, "lastCol");
    def.ne_cell = parse_region(style, "neCell");
    def.nw_cell = parse_region(style, "nwCell");
    def.se_cell = parse_region(style, "seCell");
    def.sw_cell = parse_region(style, "swCell");
    let _ = style_id;
    def
}

fn parse_region(style: XmlNode<'_, '_>, name: &str) -> TableRegionStyle {
    let Some(node) = xml::child(style, name) else {
        return TableRegionStyle::default();
    };
    let mut out = TableRegionStyle::default();
    if let Some(tx) = xml::child(node, "tcTxStyle") {
        out.text = parse_tc_tx_style(tx);
    }
    if let Some(ts) = xml::child(node, "tcStyle") {
        if let Some(bdr) = xml::child(ts, "tcBdr") {
            out.borders = parse_tc_bdr(bdr);
        }
        if let Some(fill) = xml::child(ts, "fill") {
            if let Some(child) = xml::first_element_child(fill)
                && let Some(tpl) = super::theme::parse_fill_template(child)
            {
                out.fill = Some(RawFillSpec::Fill(tpl));
            }
        } else if let Some(fill_ref) = xml::child(ts, "fillRef") {
            out.fill = parse_fill_ref(fill_ref);
        }
    }
    out
}

fn parse_tbl_bg(node: XmlNode<'_, '_>) -> Option<RawFillSpec> {
    xml::child(node, "fillRef").and_then(parse_fill_ref)
}

fn parse_fill_ref(node: XmlNode<'_, '_>) -> Option<RawFillSpec> {
    let idx = xml::attr_u32(node, "idx")? as usize;
    if idx == 0 {
        return Some(RawFillSpec::Fill(FillTemplate::None));
    }
    let ph = xml::first_element_child(node).and_then(parse_color_template);
    Some(RawFillSpec::Ref { idx, ph })
}

fn parse_tc_bdr(node: XmlNode<'_, '_>) -> RawTableBorders {
    let side = |name: &str| xml::child(node, name).and_then(|n| parse_tc_border_side(n));
    RawTableBorders {
        left: side("left"),
        right: side("right"),
        top: side("top"),
        bottom: side("bottom"),
        inside_h: side("insideH"),
        inside_v: side("insideV"),
    }
}

fn parse_tc_border_side(node: XmlNode<'_, '_>) -> Option<RawBorder> {
    let child = xml::first_element_child(node)?;
    match child.tag_name().name() {
        "ln" => parse_tc_ln(child),
        "lnRef" => parse_ln_ref(child),
        "noFill" => Some(RawBorder::Clear),
        _ => None,
    }
}

fn parse_tc_ln(node: XmlNode<'_, '_>) -> Option<RawBorder> {
    if xml::child(node, "noFill").is_some() {
        return Some(RawBorder::Clear);
    }
    let width = xml::attr_f64(node, "w");
    let dash = xml::child(node, "prstDash")
        .and_then(|d| xml::attr(d, "val"))
        .map(str::to_string);
    let fill = node
        .children()
        .find(|c| {
            c.is_element()
                && matches!(
                    c.tag_name().name(),
                    "solidFill" | "gradFill" | "pattFill" | "blipFill"
                )
        })
        .and_then(super::theme::parse_fill_template)
        .map(Box::new);
    Some(RawBorder::Line { width, dash, fill })
}

fn parse_ln_ref(node: XmlNode<'_, '_>) -> Option<RawBorder> {
    let idx = xml::attr_u32(node, "idx")? as usize;
    if idx == 0 {
        return Some(RawBorder::Clear);
    }
    let ph = xml::first_element_child(node).and_then(parse_color_template);
    Some(RawBorder::Ref { idx, ph })
}

fn is_color_tag(name: &str) -> bool {
    matches!(
        name,
        "srgbClr" | "schemeClr" | "sysClr" | "prstClr" | "scrgbClr" | "hslClr"
    )
}

fn typeface_attr(node: XmlNode<'_, '_>) -> Option<String> {
    xml::attr(node, "typeface")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn parse_font_children(node: XmlNode<'_, '_>, latin: &mut Option<String>, ea: &mut Option<String>) {
    for child in node.children().filter(|c| c.is_element()) {
        match child.tag_name().name() {
            "latin" => {
                if let Some(tf) = typeface_attr(child) {
                    *latin = Some(tf);
                }
            },
            "ea" => {
                if let Some(tf) = typeface_attr(child) {
                    *ea = Some(tf);
                }
            },
            _ => {},
        }
    }
}

fn parse_tc_tx_style(node: XmlNode<'_, '_>) -> RawTextStyle {
    let mut out = RawTextStyle {
        bold: xml::attr_bool(node, "b"),
        italic: xml::attr_bool(node, "i"),
        ..RawTextStyle::default()
    };
    for child in node.children().filter(|c| c.is_element()) {
        let name = child.tag_name().name();
        if is_color_tag(name) {
            if let Some(ct) = parse_color_template(child) {
                out.color = Some(ct);
            }
            continue;
        }
        match name {
            "fontRef" => {
                out.font_ref = Some(RawFontRef {
                    idx: xml::attr(child, "idx").map(str::to_string),
                    color: xml::first_element_child(child).and_then(parse_color_template),
                });
            },
            "font" => parse_font_children(child, &mut out.latin, &mut out.ea),
            "latin" => {
                if let Some(tf) = typeface_attr(child) {
                    out.latin = Some(tf);
                }
            },
            "ea" => {
                if let Some(tf) = typeface_attr(child) {
                    out.ea = Some(tf);
                }
            },
            _ => {},
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pptx::color::ColorBase;

    fn line_width(border: Option<&RawBorder>) -> Option<f64> {
        match border {
            Some(RawBorder::Line { width, .. }) => *width,
            _ => None,
        }
    }

    #[test]
    fn builtin_medium_style_maps_fill_borders_and_text() {
        let styles = TableStyles::default();
        let def = styles
            .resolve_style("{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}")
            .expect("built-in Medium Style 2 - Accent 1");
        assert!(matches!(
            def.whole.fill,
            Some(RawFillSpec::Fill(FillTemplate::Solid(_)))
        ));
        assert!(matches!(
            &def.whole.text.color,
            Some(ct) if matches!(&ct.base, ColorBase::Scheme(name) if name == "dk1")
        ));
        assert_eq!(def.first_row.text.bold, Some(true));
        assert!(matches!(
            &def.first_row.text.color,
            Some(ct) if matches!(&ct.base, ColorBase::Scheme(name) if name == "lt1")
        ));
        assert_eq!(
            def.first_row
                .text
                .font_ref
                .as_ref()
                .and_then(|f| f.idx.as_deref()),
            Some("minor")
        );
        assert!(matches!(
            def.whole.borders.left,
            Some(RawBorder::Line { width: Some(w), .. }) if (w - 12_700.0).abs() < 1e-6
        ));
        assert!(matches!(
            def.first_row.borders.bottom,
            Some(RawBorder::Line { width: Some(w), .. }) if (w - 38_100.0).abs() < 1e-6
        ));
    }

    #[test]
    fn border_mapping_and_region_priority_follow_ecma_rules() {
        let styles_xml = r#"<a:tblStyleLst xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" def="{TEST}">
          <a:tblStyle styleId="{TEST}">
            <a:wholeTbl>
              <a:tcStyle>
                <a:tcBdr>
                  <a:left><a:ln w="101"><a:solidFill><a:srgbClr val="010101"/></a:solidFill></a:ln></a:left>
                  <a:right><a:ln w="104"><a:solidFill><a:srgbClr val="010101"/></a:solidFill></a:ln></a:right>
                  <a:top><a:ln w="105"><a:solidFill><a:srgbClr val="010101"/></a:solidFill></a:ln></a:top>
                  <a:bottom><a:ln w="106"><a:solidFill><a:srgbClr val="010101"/></a:solidFill></a:ln></a:bottom>
                  <a:insideH><a:ln w="102"><a:solidFill><a:srgbClr val="010101"/></a:solidFill></a:ln></a:insideH>
                  <a:insideV><a:ln w="103"><a:solidFill><a:srgbClr val="010101"/></a:solidFill></a:ln></a:insideV>
                </a:tcBdr>
              </a:tcStyle>
            </a:wholeTbl>
            <a:band1H>
              <a:tcStyle>
                <a:tcBdr>
                  <a:top><a:ln w="202"><a:solidFill><a:srgbClr val="010101"/></a:solidFill></a:ln></a:top>
                  <a:insideH><a:ln w="204"><a:solidFill><a:srgbClr val="010101"/></a:solidFill></a:ln></a:insideH>
                  <a:insideV><a:ln w="205"><a:solidFill><a:srgbClr val="010101"/></a:solidFill></a:ln></a:insideV>
                </a:tcBdr>
              </a:tcStyle>
            </a:band1H>
            <a:firstRow>
              <a:tcStyle>
                <a:tcBdr>
                  <a:bottom><a:ln w="303"><a:solidFill><a:srgbClr val="010101"/></a:solidFill></a:ln></a:bottom>
                </a:tcBdr>
              </a:tcStyle>
            </a:firstRow>
          </a:tblStyle>
        </a:tblStyleLst>"#;
        let styles = TableStyles::parse(styles_xml, "ppt/tableStyles.xml").expect("parse styles");
        let def = styles.resolve_style("{TEST}").expect("custom style");
        let whole = &def.whole.borders;
        assert_eq!(
            line_width(whole.effective_border(
                RegionKind::Whole,
                BorderSide::Top,
                1,
                1,
                1,
                1,
                3,
                3
            )),
            Some(102.0)
        );
        assert_eq!(
            line_width(whole.effective_border(
                RegionKind::Whole,
                BorderSide::Left,
                0,
                0,
                0,
                0,
                3,
                3
            )),
            Some(101.0)
        );
        assert_eq!(
            line_width(whole.effective_border(
                RegionKind::Whole,
                BorderSide::Right,
                2,
                2,
                2,
                2,
                3,
                3
            )),
            Some(104.0)
        );
        assert_eq!(
            line_width(whole.effective_border(
                RegionKind::Whole,
                BorderSide::Bottom,
                1,
                1,
                1,
                1,
                3,
                3
            )),
            Some(102.0)
        );

        let band = &def.band1h.borders;
        assert_eq!(
            line_width(band.effective_border(RegionKind::Band, BorderSide::Top, 1, 1, 1, 1, 3, 3)),
            Some(202.0)
        );
        assert_eq!(
            line_width(band.effective_border(RegionKind::Band, BorderSide::Left, 1, 1, 1, 1, 3, 3)),
            Some(205.0)
        );
        assert_eq!(
            line_width(band.effective_border(RegionKind::Band, BorderSide::Left, 1, 0, 1, 0, 3, 3)),
            None
        );
        assert_eq!(
            line_width(band.effective_border(
                RegionKind::Band,
                BorderSide::Bottom,
                1,
                1,
                1,
                1,
                3,
                3
            )),
            Some(204.0)
        );

        let first_row = &def.first_row.borders;
        assert_eq!(
            line_width(first_row.effective_border(
                RegionKind::FirstRow,
                BorderSide::Bottom,
                0,
                1,
                0,
                1,
                3,
                3
            )),
            Some(303.0)
        );
        assert_eq!(
            line_width(first_row.effective_border(
                RegionKind::FirstRow,
                BorderSide::Left,
                0,
                1,
                0,
                1,
                3,
                3
            )),
            None
        );

        let flags = TableFlags {
            first_row: true,
            first_col: true,
            last_row: false,
            last_col: false,
            band_row: true,
            band_col: false,
        };
        let corner = def.active_regions(&flags, 0, 0, 0, 0, 3, 3);
        let corner_kinds: Vec<RegionKind> = corner.iter().map(|r| r.kind).collect();
        assert_eq!(
            corner_kinds,
            vec![
                RegionKind::Whole,
                RegionKind::FirstCol,
                RegionKind::FirstRow,
                RegionKind::NwCell
            ]
        );
        let body = def.active_regions(&flags, 1, 1, 1, 1, 3, 3);
        assert_eq!(body.len(), 2);
        assert_eq!(body[1].kind, RegionKind::Band);
        assert!(std::ptr::eq(body[1].style, &def.band1h));
        let last_row_cell = def.active_regions(
            &TableFlags {
                last_row: true,
                last_col: true,
                band_row: true,
                ..TableFlags::default()
            },
            2,
            2,
            2,
            2,
            3,
            3,
        );
        let kinds: Vec<RegionKind> = last_row_cell.iter().map(|r| r.kind).collect();
        assert_eq!(
            kinds,
            vec![
                RegionKind::Whole,
                RegionKind::LastCol,
                RegionKind::LastRow,
                RegionKind::SeCell
            ]
        );
    }
}
