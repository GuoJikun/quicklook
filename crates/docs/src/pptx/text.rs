//! 文本体解析：段落/文本运行样式、列表样式、项目符号与继承合并。

use super::color::{ColorTemplate, parse_color_template};
use super::model::*;
use super::theme::{ColorMap, Theme};
use super::xml::{self, XmlNode};

#[derive(Debug, Clone, Copy)]
pub(crate) enum SpacingVal {
    Pct(f64),
    Pts(f64),
}

#[derive(Debug, Clone)]
enum BulletSpec {
    None,
    Char(String),
    AutoNum { kind: String, start_at: u32 },
}

#[derive(Debug, Clone, Copy)]
enum BulletSize {
    Pct(f64),
    Pts(f64),
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CapsSpec {
    None,
    All,
    Small,
}

/// 文本属性补丁：所有字段为 `None` 表示不覆盖下层样式。
#[derive(Debug, Clone, Default)]
pub(crate) struct TextStyle {
    size_pt: Option<f64>,
    bold: Option<bool>,
    italic: Option<bool>,
    underline: Option<bool>,
    underline_style: Option<String>,
    strike: Option<bool>,
    color: Option<ColorTemplate>,
    highlight: Option<ColorTemplate>,
    char_spacing_pt: Option<f64>,
    caps: Option<CapsSpec>,
    latin: Option<String>,
    ea: Option<String>,
    baseline: Option<f64>,
    bullet: Option<BulletSpec>,
    bullet_color: Option<Option<ColorTemplate>>,
    bullet_size: Option<BulletSize>,
    bullet_font: Option<Option<String>>,
    align: Option<PptxAlign>,
    mar_l: Option<f64>,
    indent: Option<f64>,
    line_spacing: Option<SpacingVal>,
    space_before: Option<SpacingVal>,
    space_after: Option<SpacingVal>,
}

impl TextStyle {
    /// `top` 中已设置的字段覆盖 `self`。
    pub fn overlay(&self, top: &TextStyle) -> TextStyle {
        let underline_style = if top.underline == Some(false) {
            None
        } else if let Some(style) = top.underline_style.clone() {
            Some(style)
        } else if top.underline == Some(true) {
            // 显式 `u="sng"` 等实线样式会清掉下层继承的 wavy/dotted 等装饰
            None
        } else {
            self.underline_style.clone()
        };
        TextStyle {
            size_pt: top.size_pt.or(self.size_pt),
            bold: top.bold.or(self.bold),
            italic: top.italic.or(self.italic),
            underline: top.underline.or(self.underline),
            underline_style,
            strike: top.strike.or(self.strike),
            color: top.color.clone().or_else(|| self.color.clone()),
            highlight: top.highlight.clone().or_else(|| self.highlight.clone()),
            char_spacing_pt: top.char_spacing_pt.or(self.char_spacing_pt),
            caps: top.caps.or(self.caps),
            latin: top.latin.clone().or_else(|| self.latin.clone()),
            ea: top.ea.clone().or_else(|| self.ea.clone()),
            baseline: top.baseline.or(self.baseline),
            bullet: top.bullet.clone().or_else(|| self.bullet.clone()),
            bullet_color: top
                .bullet_color
                .clone()
                .or_else(|| self.bullet_color.clone()),
            bullet_size: top.bullet_size.or(self.bullet_size),
            bullet_font: top.bullet_font.clone().or_else(|| self.bullet_font.clone()),
            align: top.align.or(self.align),
            mar_l: top.mar_l.or(self.mar_l),
            indent: top.indent.or(self.indent),
            line_spacing: top.line_spacing.or(self.line_spacing),
            space_before: top.space_before.or(self.space_before),
            space_after: top.space_after.or(self.space_after),
        }
    }
}

/// 列表样式：包含默认段落属性与 9 级缩进样式（每级已合并 defPPr）。
#[derive(Debug, Clone)]
pub(crate) struct ListStyle {
    def: TextStyle,
    levels: [TextStyle; 9],
}

impl Default for ListStyle {
    fn default() -> Self {
        Self {
            def: TextStyle::default(),
            levels: std::array::from_fn(|_| TextStyle::default()),
        }
    }
}

impl ListStyle {
    pub fn parse(node: XmlNode<'_, '_>) -> Self {
        let def = xml::child(node, "defPPr")
            .map(parse_para_props)
            .unwrap_or_default();
        let mut levels: [TextStyle; 9] = std::array::from_fn(|_| TextStyle::default());
        for (idx, slot) in levels.iter_mut().enumerate() {
            let name = format!("lvl{}pPr", idx + 1);
            let level = xml::child(node, &name)
                .map(parse_para_props)
                .unwrap_or_default();
            *slot = def.overlay(&level);
        }
        Self { def, levels }
    }

    pub fn resolve(&self, level: u32) -> TextStyle {
        let idx = (level as usize).min(8);
        let mut style = self.def.clone();
        style = style.overlay(&self.levels[idx]);
        style
    }

    pub fn overlay(&self, top: &ListStyle) -> ListStyle {
        ListStyle {
            def: self.def.overlay(&top.def),
            levels: std::array::from_fn(|i| self.levels[i].overlay(&top.levels[i])),
        }
    }

    /// 将单个文本样式补丁展开为列表样式（所有层级使用同一补丁）。
    fn uniform(patch: TextStyle) -> Self {
        Self {
            def: patch.clone(),
            levels: std::array::from_fn(|_| patch.clone()),
        }
    }
}

/// 构造表格样式 `tcTxStyle` 对应的默认文本列表样式。
pub(crate) fn table_text_list_style(
    bold: Option<bool>,
    italic: Option<bool>,
    color: Option<ColorTemplate>,
    latin: Option<String>,
    ea: Option<String>,
) -> ListStyle {
    ListStyle::uniform(TextStyle {
        bold,
        italic,
        color,
        latin,
        ea,
        ..TextStyle::default()
    })
}

/// 解析形状样式中的 `a:fontRef`（主题字体引用 + 文本默认颜色）。
pub(crate) fn font_ref_list_style(node: XmlNode<'_, '_>) -> ListStyle {
    let mut style = TextStyle::default();
    match xml::attr(node, "idx") {
        Some(idx) if idx.eq_ignore_ascii_case("major") => {
            style.latin = Some("+mj-lt".to_string());
            style.ea = Some("+mj-ea".to_string());
        },
        Some(idx) if idx.eq_ignore_ascii_case("minor") => {
            style.latin = Some("+mn-lt".to_string());
            style.ea = Some("+mn-ea".to_string());
        },
        _ => {},
    }
    if let Some(ct) = xml::first_element_child(node).and_then(parse_color_template) {
        style.color = Some(ct);
    }
    ListStyle::uniform(style)
}

#[derive(Debug, Clone, Default)]
pub(crate) struct BodyProps {
    pub anchor: Option<PptxAnchor>,
    pub l_ins: Option<f64>,
    pub t_ins: Option<f64>,
    pub r_ins: Option<f64>,
    pub b_ins: Option<f64>,
    pub wrap: Option<bool>,
    /// 外层 `Some(None)` 表示显式 `vert="horz"`，用于覆盖占位符继承的竖排。
    pub vert: Option<Option<PptxTextVertical>>,
    pub rot: Option<f64>,
    pub font_scale: Option<f64>,
    pub ln_spc_reduction: Option<f64>,
}

impl BodyProps {
    pub fn parse(node: XmlNode<'_, '_>) -> Self {
        let anchor = xml::attr(node, "anchor").and_then(parse_anchor);
        let l_ins = xml::attr_f64(node, "lIns");
        let t_ins = xml::attr_f64(node, "tIns");
        let r_ins = xml::attr_f64(node, "rIns");
        let b_ins = xml::attr_f64(node, "bIns");
        let wrap = xml::attr(node, "wrap").map(|v| !v.eq_ignore_ascii_case("none"));
        let vert = xml::attr(node, "vert").map(parse_vertical);
        let rot = xml::attr_f64(node, "rot").map(|v| v / 60_000.0);
        let mut font_scale = None;
        let mut ln_spc_reduction = None;
        for child in node.children().filter(|c| c.is_element()) {
            match child.tag_name().name() {
                "normAutofit" => {
                    font_scale = Some(xml::attr_pct(child, "fontScale").unwrap_or(1.0));
                    ln_spc_reduction = Some(xml::attr_pct(child, "lnSpcReduction").unwrap_or(0.0));
                },
                "noAutofit" | "spAutoFit" => {
                    font_scale = Some(1.0);
                    ln_spc_reduction = Some(0.0);
                },
                _ => {},
            }
        }
        Self {
            anchor,
            l_ins,
            t_ins,
            r_ins,
            b_ins,
            wrap,
            vert,
            rot,
            font_scale,
            ln_spc_reduction,
        }
    }

    pub fn overlay(&self, top: &BodyProps) -> BodyProps {
        BodyProps {
            anchor: top.anchor.or(self.anchor),
            l_ins: top.l_ins.or(self.l_ins),
            t_ins: top.t_ins.or(self.t_ins),
            r_ins: top.r_ins.or(self.r_ins),
            b_ins: top.b_ins.or(self.b_ins),
            wrap: top.wrap.or(self.wrap),
            vert: top.vert.or(self.vert),
            rot: top.rot.or(self.rot),
            font_scale: top.font_scale.or(self.font_scale),
            ln_spc_reduction: top.ln_spc_reduction.or(self.ln_spc_reduction),
        }
    }

    pub fn anchor_or(&self) -> PptxAnchor {
        self.anchor.unwrap_or(PptxAnchor::Top)
    }

    pub fn inset_or(&self) -> [f64; 4] {
        [
            self.l_ins.unwrap_or(91_440.0),
            self.t_ins.unwrap_or(45_720.0),
            self.r_ins.unwrap_or(91_440.0),
            self.b_ins.unwrap_or(45_720.0),
        ]
    }

    pub fn wrap_or(&self) -> bool {
        self.wrap.unwrap_or(true)
    }
}

fn parse_anchor(value: &str) -> Option<PptxAnchor> {
    match value.trim() {
        "t" => Some(PptxAnchor::Top),
        "ctr" => Some(PptxAnchor::Middle),
        "b" => Some(PptxAnchor::Bottom),
        "just" | "dist" => Some(PptxAnchor::Top),
        _ => None,
    }
}

fn parse_align(value: &str) -> Option<PptxAlign> {
    match value.trim() {
        "l" => Some(PptxAlign::Left),
        "ctr" => Some(PptxAlign::Center),
        "r" => Some(PptxAlign::Right),
        "just" | "justLow" | "dist" | "thaiDist" => Some(PptxAlign::Justify),
        _ => None,
    }
}

pub(crate) fn parse_vertical(value: &str) -> Option<PptxTextVertical> {
    match value.trim() {
        "vert" => Some(PptxTextVertical::Vert),
        "vert270" => Some(PptxTextVertical::Vert270),
        "eaVert" => Some(PptxTextVertical::EaVert),
        "mongolianVert" => Some(PptxTextVertical::MongolianVert),
        "wordArtVert" => Some(PptxTextVertical::WordArtVert),
        "wordArtVertRtl" => Some(PptxTextVertical::WordArtVertRtl),
        // horz 为默认横排
        _ => None,
    }
}

fn parse_spacing(node: XmlNode<'_, '_>) -> Option<SpacingVal> {
    let child = xml::first_element_child(node)?;
    match child.tag_name().name() {
        "spcPct" => xml::attr_pct(child, "val").map(SpacingVal::Pct),
        "spcPts" => xml::attr_f64(child, "val").map(|v| SpacingVal::Pts(v / 100.0)),
        _ => None,
    }
}

fn color_from_fill(node: XmlNode<'_, '_>) -> Option<ColorTemplate> {
    match node.tag_name().name() {
        "solidFill" => xml::first_element_child(node).and_then(parse_color_template),
        "gradFill" => xml::child(node, "gsLst")
            .and_then(|lst| xml::child(lst, "gs"))
            .and_then(xml::first_element_child)
            .and_then(parse_color_template),
        "pattFill" => xml::child(node, "fgClr")
            .and_then(xml::first_element_child)
            .and_then(parse_color_template),
        _ => None,
    }
}

fn apply_run_props(node: XmlNode<'_, '_>, style: &mut TextStyle) {
    if let Some(v) = xml::attr_f64(node, "sz") {
        style.size_pt = Some(v / 100.0);
    }
    if let Some(v) = xml::attr_bool(node, "b") {
        style.bold = Some(v);
    }
    if let Some(v) = xml::attr_bool(node, "i") {
        style.italic = Some(v);
    }
    if let Some(v) = xml::attr(node, "u") {
        let v = v.trim();
        let enabled = !v.is_empty() && !v.eq_ignore_ascii_case("none");
        style.underline = Some(enabled);
        style.underline_style = if enabled && !v.eq_ignore_ascii_case("sng") {
            Some(v.to_string())
        } else {
            None
        };
    }
    if let Some(v) = xml::attr(node, "strike") {
        let v = v.trim();
        style.strike = Some(!v.is_empty() && !v.eq_ignore_ascii_case("noStrike"));
    }
    if let Some(v) = xml::attr_f64(node, "spc") {
        style.char_spacing_pt = Some(v / 100.0);
    }
    if let Some(v) = xml::attr(node, "cap") {
        style.caps = match v.trim() {
            "all" => Some(CapsSpec::All),
            "small" => Some(CapsSpec::Small),
            "none" => Some(CapsSpec::None),
            _ => style.caps,
        };
    }
    if let Some(v) = xml::attr_pct(node, "baseline") {
        style.baseline = Some(v);
    }
    for child in node.children().filter(|c| c.is_element()) {
        match child.tag_name().name() {
            "solidFill" | "gradFill" | "pattFill" => {
                if let Some(ct) = color_from_fill(child) {
                    style.color = Some(ct);
                }
            },
            "latin" => {
                if let Some(tf) = xml::attr(child, "typeface")
                    && !tf.trim().is_empty()
                {
                    style.latin = Some(tf.trim().to_string());
                }
            },
            "ea" => {
                if let Some(tf) = xml::attr(child, "typeface")
                    && !tf.trim().is_empty()
                {
                    style.ea = Some(tf.trim().to_string());
                }
            },
            "highlight" => {
                if let Some(ct) = xml::first_element_child(child).and_then(parse_color_template) {
                    style.highlight = Some(ct);
                }
            },
            _ => {},
        }
    }
}

fn parse_para_props(node: XmlNode<'_, '_>) -> TextStyle {
    let mut style = TextStyle::default();
    if let Some(v) = xml::attr(node, "algn").and_then(parse_align) {
        style.align = Some(v);
    }
    if let Some(v) = xml::attr_f64(node, "marL") {
        style.mar_l = Some(v);
    }
    if let Some(v) = xml::attr_f64(node, "indent") {
        style.indent = Some(v);
    }
    for child in node.children().filter(|c| c.is_element()) {
        match child.tag_name().name() {
            "lnSpc" => {
                if let Some(v) = parse_spacing(child) {
                    style.line_spacing = Some(v);
                }
            },
            "spcBef" => {
                if let Some(v) = parse_spacing(child) {
                    style.space_before = Some(v);
                }
            },
            "spcAft" => {
                if let Some(v) = parse_spacing(child) {
                    style.space_after = Some(v);
                }
            },
            "buNone" | "buBlip" => style.bullet = Some(BulletSpec::None),
            "buClr" => {
                if let Some(ct) = xml::first_element_child(child).and_then(parse_color_template) {
                    style.bullet_color = Some(Some(ct));
                }
            },
            "buClrTx" => style.bullet_color = Some(None),
            "buSzPct" => {
                if let Some(v) = xml::attr_pct(child, "val") {
                    style.bullet_size = Some(BulletSize::Pct(v));
                }
            },
            "buSzPts" => {
                if let Some(v) = xml::attr_f64(child, "val") {
                    style.bullet_size = Some(BulletSize::Pts(v / 100.0));
                }
            },
            "buSzTx" => style.bullet_size = Some(BulletSize::Text),
            "buFont" => {
                style.bullet_font = Some(
                    xml::attr(child, "typeface")
                        .map(|v| v.trim().to_string())
                        .filter(|v| !v.is_empty()),
                );
            },
            "buFontTx" => style.bullet_font = Some(None),
            "buChar" => {
                if let Some(ch) = xml::attr(child, "char") {
                    style.bullet = Some(BulletSpec::Char(ch.to_string()));
                }
            },
            "buAutoNum" => {
                let kind = xml::attr(child, "type")
                    .unwrap_or("arabicPeriod")
                    .to_string();
                let start_at = xml::attr_u32(child, "startAt").unwrap_or(1).max(1);
                style.bullet = Some(BulletSpec::AutoNum { kind, start_at });
            },
            "defRPr" => apply_run_props(child, &mut style),
            _ => {},
        }
    }
    style
}

fn to_roman(mut value: u32) -> String {
    if value == 0 {
        return "0".to_string();
    }
    let table = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut out = String::new();
    for (n, sym) in table {
        while value >= n {
            out.push_str(sym);
            value -= n;
        }
    }
    out
}

fn to_alpha(mut value: u32, upper: bool) -> String {
    if value == 0 {
        return "0".to_string();
    }
    let mut chars = Vec::new();
    while value > 0 {
        let rem = (value - 1) % 26;
        value = (value - 1) / 26;
        let base = if upper { b'A' } else { b'a' };
        chars.push(char::from(base + rem as u8));
    }
    chars.reverse();
    chars.into_iter().collect()
}

fn format_auto_num(kind: &str, value: u32) -> String {
    let (core, prefix, suffix) = if let Some(v) = kind.strip_suffix("ParenR") {
        (v, "", ")")
    } else if let Some(v) = kind.strip_suffix("ParenBoth") {
        (v, "(", ")")
    } else if let Some(v) = kind.strip_suffix("Period") {
        (v, "", ".")
    } else if let Some(v) = kind.strip_suffix("Plain") {
        (v, "", "")
    } else {
        (kind, "", ".")
    };
    let text = if core.starts_with("romanUc") {
        to_roman(value)
    } else if core.starts_with("romanLc") {
        to_roman(value).to_lowercase()
    } else if core.starts_with("alphaUc") {
        to_alpha(value, true)
    } else if core.starts_with("alphaLc") {
        to_alpha(value, false)
    } else {
        value.to_string()
    };
    format!("{prefix}{text}{suffix}")
}

fn resolve_run(style: &TextStyle, text: String, theme: &Theme, map: &ColorMap) -> PptxRun {
    let color = style
        .color
        .as_ref()
        .and_then(|ct| theme.resolve_color_template_for(ct, map, None))
        .unwrap_or_else(|| theme.default_text_color_for(map));
    let font_family = style
        .latin
        .as_deref()
        .and_then(|tf| theme.resolve_typeface(tf))
        .or_else(|| theme.minor_latin.clone());
    let font_family_ea = style
        .ea
        .as_deref()
        .and_then(|tf| theme.resolve_typeface(tf))
        .or_else(|| theme.minor_ea.clone());
    let underline = style.underline.unwrap_or(false);
    let highlight = style
        .highlight
        .as_ref()
        .and_then(|ct| theme.resolve_color_template_for(ct, map, None));
    let caps = style.caps.and_then(|c| match c {
        CapsSpec::All => Some(PptxCaps::All),
        CapsSpec::Small => Some(PptxCaps::Small),
        CapsSpec::None => None,
    });
    PptxRun {
        text,
        size_pt: style.size_pt.unwrap_or(18.0),
        bold: style.bold.unwrap_or(false),
        italic: style.italic.unwrap_or(false),
        underline,
        strike: style.strike.unwrap_or(false),
        underline_style: if underline {
            style.underline_style.clone()
        } else {
            None
        },
        highlight,
        char_spacing_pt: style.char_spacing_pt,
        caps,
        color,
        font_family,
        font_family_ea,
        baseline: style.baseline,
    }
}

fn reset_auto_counters_from(counters: &mut [Option<(String, u32, u32)>; 9], level: usize) {
    for slot in counters.iter_mut().skip(level) {
        *slot = None;
    }
}

/// 解析 `p:txBody`。`base_lists` 为从低到高优先级的继承列表样式，
/// `inherited_body` 为占位符继承的 bodyPr 属性。
pub(crate) fn parse_text_body(
    tx_body: XmlNode<'_, '_>,
    base_lists: &[ListStyle],
    inherited_body: &BodyProps,
    theme: &Theme,
    map: &ColorMap,
) -> PptxTextBody {
    let own_body = xml::child(tx_body, "bodyPr")
        .map(BodyProps::parse)
        .unwrap_or_default();
    let body = inherited_body.overlay(&own_body);
    let own_list = xml::child(tx_body, "lstStyle").map(ListStyle::parse);
    let font_scale = body.font_scale.unwrap_or(1.0).clamp(0.01, 1.0);
    let ln_spc_reduction = body.ln_spc_reduction.unwrap_or(0.0).clamp(0.0, 1.0);

    let mut paragraphs = Vec::new();
    let mut auto_counters: [Option<(String, u32, u32)>; 9] = std::array::from_fn(|_| None);

    for p in xml::children(tx_body, "p") {
        let p_pr = xml::child(p, "pPr");
        let level = p_pr
            .and_then(|n| xml::attr_u32(n, "lvl"))
            .unwrap_or(0)
            .min(8);
        let mut para_style = TextStyle::default();
        for list in base_lists {
            para_style = para_style.overlay(&list.resolve(level));
        }
        if let Some(list) = &own_list {
            para_style = para_style.overlay(&list.resolve(level));
        }
        if let Some(p_pr) = p_pr {
            para_style = para_style.overlay(&parse_para_props(p_pr));
        }

        let mut runs = Vec::new();
        for node in p.children().filter(|c| c.is_element()) {
            let (r_pr, text) = match node.tag_name().name() {
                "r" | "fld" => (
                    xml::child(node, "rPr"),
                    xml::child(node, "t")
                        .map(xml::text_content)
                        .unwrap_or_default(),
                ),
                "br" => (xml::child(node, "rPr"), "\n".to_string()),
                _ => continue,
            };
            let mut run_style = para_style.clone();
            if let Some(r_pr) = r_pr {
                let mut patch = TextStyle::default();
                apply_run_props(r_pr, &mut patch);
                run_style = run_style.overlay(&patch);
            }
            let mut run = resolve_run(&run_style, text, theme, map);
            run.size_pt *= font_scale;
            runs.push(run);
        }

        let base_size = runs
            .first()
            .map(|r| r.size_pt)
            .or(para_style.size_pt)
            .unwrap_or(18.0)
            .max(1.0);

        let line_spacing = match para_style.line_spacing {
            // OOXML 百分比行距相对单倍行高（约 1.2em）；转换为 CSS line-height 倍数。
            Some(SpacingVal::Pct(v)) => Some((v * (1.0 - ln_spc_reduction) * 1.2).max(0.1)),
            Some(SpacingVal::Pts(pt)) => Some((pt / base_size).max(0.1)),
            None => None,
        };
        let bullet_color = para_style
            .bullet_color
            .as_ref()
            .and_then(|v| v.as_ref())
            .and_then(|ct| theme.resolve_color_template_for(ct, map, None));
        let bullet_size_pt = match para_style.bullet_size {
            Some(BulletSize::Pct(v)) => Some((base_size * v).max(1.0)),
            Some(BulletSize::Pts(pt)) => Some((pt * font_scale).max(1.0)),
            Some(BulletSize::Text) | None => None,
        };
        let bullet_font = para_style
            .bullet_font
            .as_ref()
            .and_then(|v| v.as_deref())
            .and_then(|tf| theme.resolve_typeface(tf));
        let to_pt = |v: SpacingVal| match v {
            SpacingVal::Pts(pt) => pt,
            SpacingVal::Pct(f) => f * base_size,
        };
        let space_before_pt = para_style.space_before.map(to_pt);
        let space_after_pt = para_style.space_after.map(to_pt);

        let visible = runs.iter().any(|r| !r.text.trim().is_empty());
        let bullet = if visible {
            match &para_style.bullet {
                Some(BulletSpec::Char(ch)) if !ch.is_empty() => {
                    reset_auto_counters_from(&mut auto_counters, level as usize);
                    Some(ch.clone())
                },
                Some(BulletSpec::AutoNum { kind, start_at }) => {
                    let slot = level as usize;
                    reset_auto_counters_from(&mut auto_counters, slot + 1);
                    let counter = match &mut auto_counters[slot] {
                        Some((k, start, count)) if k == kind && *start == *start_at => {
                            *count = count.saturating_add(1);
                            *count
                        },
                        slot_val => {
                            *slot_val = Some((kind.clone(), *start_at, *start_at));
                            *start_at
                        },
                    };
                    Some(format_auto_num(kind, counter))
                },
                _ => {
                    // 普通段落/无项目符号段落会中断当前层级及更深层级的自动编号
                    reset_auto_counters_from(&mut auto_counters, level as usize);
                    None
                },
            }
        } else {
            None
        };

        paragraphs.push(PptxParagraph {
            align: para_style.align.unwrap_or(PptxAlign::Left),
            level,
            line_spacing,
            space_before_pt,
            space_after_pt,
            mar_l: para_style.mar_l.unwrap_or(0.0),
            indent: para_style.indent.unwrap_or(0.0),
            bullet,
            bullet_color,
            bullet_size_pt,
            bullet_font,
            runs,
        });
    }

    PptxTextBody {
        anchor: body.anchor_or(),
        inset: body.inset_or(),
        wrap: body.wrap_or(),
        vertical: body.vert.flatten(),
        rotation_deg: body.rot,
        paragraphs,
    }
}

/// 提取用于 notes 的纯文本。
pub(crate) fn text_body_plain(tx_body: XmlNode<'_, '_>) -> String {
    let mut lines = Vec::new();
    for p in xml::children(tx_body, "p") {
        let mut line = String::new();
        for node in p.children().filter(|c| c.is_element()) {
            match node.tag_name().name() {
                "r" | "fld" => {
                    if let Some(t) = xml::child(node, "t") {
                        line.push_str(&xml::text_content(t));
                    }
                },
                "br" => line.push('\n'),
                _ => {},
            }
        }
        if !line.trim().is_empty() {
            lines.push(line);
        }
    }
    lines.join("\n")
}

/// 判断文本体中是否包含非空文本。
pub(crate) fn body_has_text(body: &PptxTextBody) -> bool {
    body.paragraphs
        .iter()
        .any(|p| p.runs.iter().any(|r| !r.text.trim().is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(body_xml: &str, base: &ListStyle) -> PptxTextBody {
        let doc = roxmltree::Document::parse(body_xml).unwrap();
        let theme = Theme {
            minor_latin: Some("Calibri".to_string()),
            ..Theme::default()
        };
        parse_text_body(
            doc.root_element(),
            std::slice::from_ref(base),
            &BodyProps::default(),
            &theme,
            &ColorMap::default(),
        )
    }

    #[test]
    fn parses_paragraphs_runs_and_spacing() {
        let base = ListStyle::default();
        let xml = r#"<p:txBody xmlns:p="urn:p" xmlns:a="urn:a">
          <a:bodyPr anchor="ctr" lIns="100" wrap="none"/>
          <a:p>
            <a:pPr algn="ctr" marL="200" indent="-100">
              <a:lnSpc><a:spcPct val="150000"/></a:lnSpc>
              <a:spcBef><a:spcPts val="1200"/></a:spcBef>
              <a:buChar char="-"/>
            </a:pPr>
            <a:r><a:rPr sz="2400" b="1"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:rPr><a:t>Hello</a:t></a:r>
            <a:r><a:rPr i="1" baseline="30000"/><a:t>World</a:t></a:r>
            <a:br/>
          </a:p>
        </p:txBody>"#;
        let body = parse(xml, &base);
        assert_eq!(body.anchor, PptxAnchor::Middle);
        assert_eq!(body.inset[0], 100.0);
        assert!(!body.wrap);
        let p = &body.paragraphs[0];
        assert_eq!(p.align, PptxAlign::Center);
        assert_eq!(p.mar_l, 200.0);
        assert_eq!(p.indent, -100.0);
        assert!(p.line_spacing.is_some_and(|v| (v - 1.8).abs() < 1e-9));
        assert_eq!(p.space_before_pt, Some(12.0));
        assert_eq!(p.bullet.as_deref(), Some("-"));
        assert_eq!(p.runs.len(), 3);
        assert_eq!(p.runs[0].text, "Hello");
        assert_eq!(p.runs[0].size_pt, 24.0);
        assert!(p.runs[0].bold);
        assert_eq!(p.runs[0].color, "#FF0000");
        assert_eq!(p.runs[0].font_family.as_deref(), Some("Calibri"));
        assert!(p.runs[1].italic);
        assert_eq!(p.runs[1].baseline, Some(0.3));
        assert_eq!(p.runs[2].text, "\n");
    }

    #[test]
    fn auto_numbering_increments_and_resets() {
        let mut base = ListStyle::default();
        base.levels[0].bullet = Some(BulletSpec::AutoNum {
            kind: "arabicPeriod".to_string(),
            start_at: 1,
        });
        let xml = r#"<p:txBody xmlns:p="urn:p" xmlns:a="urn:a">
          <a:p><a:r><a:t>one</a:t></a:r></a:p>
          <a:p><a:r><a:t>two</a:t></a:r></a:p>
          <a:p><a:pPr lvl="1"/><a:r><a:t>sub</a:t></a:r></a:p>
          <a:p><a:r><a:t>three</a:t></a:r></a:p>
        </p:txBody>"#;
        let body = parse(xml, &base);
        assert_eq!(body.paragraphs[0].bullet.as_deref(), Some("1."));
        assert_eq!(body.paragraphs[1].bullet.as_deref(), Some("2."));
        assert!(body.paragraphs[2].bullet.is_none());
        assert_eq!(body.paragraphs[3].bullet.as_deref(), Some("3."));
    }

    #[test]
    fn font_ref_supplies_default_color_and_theme_font() {
        let font_ref =
            r#"<a:fontRef xmlns:a="urn:a" idx="major"><a:schemeClr val="lt1"/></a:fontRef>"#;
        let font_doc = roxmltree::Document::parse(font_ref).unwrap();
        let list = font_ref_list_style(font_doc.root_element());
        let body_xml = r#"<p:txBody xmlns:p="urn:p" xmlns:a="urn:a">
          <a:bodyPr/>
          <a:p><a:r><a:rPr lang="en-US"/><a:t>White</a:t></a:r></a:p>
        </p:txBody>"#;
        let doc = roxmltree::Document::parse(body_xml).unwrap();
        let theme = Theme {
            major_latin: Some("Calibri Light".to_string()),
            ..Theme::default()
        };
        let body = parse_text_body(
            doc.root_element(),
            std::slice::from_ref(&list),
            &BodyProps::default(),
            &theme,
            &ColorMap::default(),
        );
        let run = &body.paragraphs[0].runs[0];
        assert_eq!(run.color, "#FFFFFF");
        assert_eq!(run.font_family.as_deref(), Some("Calibri Light"));
    }

    #[test]
    fn auto_numbering_resets_after_plain_paragraph_and_restart() {
        let mut base = ListStyle::default();
        base.levels[0].bullet = Some(BulletSpec::AutoNum {
            kind: "arabicPeriod".to_string(),
            start_at: 1,
        });
        let xml = r#"<p:txBody xmlns:p="urn:p" xmlns:a="urn:a">
          <a:p><a:r><a:t>one</a:t></a:r></a:p>
          <a:p><a:pPr><a:buNone/></a:pPr><a:r><a:t>break</a:t></a:r></a:p>
          <a:p><a:r><a:t>restart</a:t></a:r></a:p>
          <a:p><a:pPr><a:buAutoNum type="arabicPeriod" startAt="5"/></a:pPr><a:r><a:t>five</a:t></a:r></a:p>
          <a:p><a:r><a:t>after-custom</a:t></a:r></a:p>
        </p:txBody>"#;
        let body = parse(xml, &base);
        assert_eq!(body.paragraphs[0].bullet.as_deref(), Some("1."));
        assert!(body.paragraphs[1].bullet.is_none());
        assert_eq!(body.paragraphs[2].bullet.as_deref(), Some("1."));
        assert_eq!(body.paragraphs[3].bullet.as_deref(), Some("5."));
        assert_eq!(body.paragraphs[4].bullet.as_deref(), Some("1."));
    }

    #[test]
    fn formats_romans_and_letters() {
        assert_eq!(format_auto_num("romanUcPeriod", 4), "IV.");
        assert_eq!(format_auto_num("alphaLcParenR", 27), "aa)");
        assert_eq!(format_auto_num("arabicParenBoth", 3), "(3)");
    }

    #[test]
    fn parses_character_effects_autofit_vertical_and_bullet_style() {
        let xml = r#"<p:txBody xmlns:p="urn:p" xmlns:a="urn:a">
          <a:bodyPr vert="vert270" rot="-5400000">
            <a:normAutofit fontScale="80000" lnSpcReduction="20000"/>
          </a:bodyPr>
          <a:p>
            <a:pPr>
              <a:buChar char="•"/>
              <a:buClr><a:srgbClr val="FF0000"/></a:buClr>
              <a:buSzPts val="1800"/>
              <a:buFont typeface="Arial"/>
              <a:lnSpc><a:spcPct val="100000"/></a:lnSpc>
            </a:pPr>
            <a:r>
              <a:rPr sz="2000" u="wavyHeavy" spc="150" cap="all">
                <a:highlight><a:srgbClr val="FFFF00"/></a:highlight>
              </a:rPr>
              <a:t>Hi</a:t>
            </a:r>
            <a:r><a:rPr sz="2000" u="none"/><a:t>Low</a:t></a:r>
          </a:p>
        </p:txBody>"#;
        let body = parse(xml, &ListStyle::default());
        assert_eq!(body.vertical, Some(PptxTextVertical::Vert270));
        assert_eq!(body.rotation_deg, Some(-90.0));
        let p = &body.paragraphs[0];
        assert_eq!(p.bullet.as_deref(), Some("•"));
        assert_eq!(p.bullet_color.as_deref(), Some("#FF0000"));
        assert_eq!(p.bullet_size_pt, Some(14.4));
        assert_eq!(p.bullet_font.as_deref(), Some("Arial"));
        // 100000 * (1 - 0.2) * 1.2 = 0.96
        assert!(p.line_spacing.is_some_and(|v| (v - 0.96).abs() < 1e-9));
        let run = &p.runs[0];
        assert_eq!(run.size_pt, 16.0);
        assert!(run.underline);
        assert_eq!(run.underline_style.as_deref(), Some("wavyHeavy"));
        assert_eq!(run.char_spacing_pt, Some(1.5));
        assert_eq!(run.caps, Some(PptxCaps::All));
        assert_eq!(run.highlight.as_deref(), Some("#FFFF00"));
        assert!(!p.runs[1].underline);
        assert!(p.runs[1].underline_style.is_none());
    }

    #[test]
    fn explicit_horizontal_and_underline_style_inheritance() {
        let mut base = ListStyle::default();
        base.levels[0].underline = Some(true);
        base.levels[0].underline_style = Some("wavy".to_string());
        let xml = r#"<p:txBody xmlns:p="urn:p" xmlns:a="urn:a">
          <a:bodyPr vert="horz"/>
          <a:p><a:r><a:rPr u="sng"/><a:t>plain</a:t></a:r></a:p>
        </p:txBody>"#;
        let doc = roxmltree::Document::parse(xml).unwrap();
        let theme = Theme::default();
        let body = parse_text_body(
            doc.root_element(),
            std::slice::from_ref(&base),
            &BodyProps {
                vert: Some(Some(PptxTextVertical::Vert)),
                ..BodyProps::default()
            },
            &theme,
            &ColorMap::default(),
        );
        assert_eq!(body.vertical, None);
        let run = &body.paragraphs[0].runs[0];
        assert!(run.underline);
        assert!(run.underline_style.is_none());
    }
}
