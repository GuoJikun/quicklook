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

/// 文本属性补丁：所有字段为 `None` 表示不覆盖下层样式。
#[derive(Debug, Clone, Default)]
pub(crate) struct TextStyle {
    size_pt: Option<f64>,
    bold: Option<bool>,
    italic: Option<bool>,
    underline: Option<bool>,
    strike: Option<bool>,
    color: Option<ColorTemplate>,
    latin: Option<String>,
    ea: Option<String>,
    baseline: Option<f64>,
    bullet: Option<BulletSpec>,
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
        TextStyle {
            size_pt: top.size_pt.or(self.size_pt),
            bold: top.bold.or(self.bold),
            italic: top.italic.or(self.italic),
            underline: top.underline.or(self.underline),
            strike: top.strike.or(self.strike),
            color: top.color.clone().or_else(|| self.color.clone()),
            latin: top.latin.clone().or_else(|| self.latin.clone()),
            ea: top.ea.clone().or_else(|| self.ea.clone()),
            baseline: top.baseline.or(self.baseline),
            bullet: top.bullet.clone().or_else(|| self.bullet.clone()),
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
}

#[derive(Debug, Clone, Default)]
pub(crate) struct BodyProps {
    pub anchor: Option<PptxAnchor>,
    pub l_ins: Option<f64>,
    pub t_ins: Option<f64>,
    pub r_ins: Option<f64>,
    pub b_ins: Option<f64>,
    pub wrap: Option<bool>,
}

impl BodyProps {
    pub fn parse(node: XmlNode<'_, '_>) -> Self {
        let anchor = xml::attr(node, "anchor").and_then(parse_anchor);
        let l_ins = xml::attr_f64(node, "lIns");
        let t_ins = xml::attr_f64(node, "tIns");
        let r_ins = xml::attr_f64(node, "rIns");
        let b_ins = xml::attr_f64(node, "bIns");
        let wrap = xml::attr(node, "wrap").map(|v| !v.eq_ignore_ascii_case("none"));
        Self { anchor, l_ins, t_ins, r_ins, b_ins, wrap }
    }

    pub fn overlay(&self, top: &BodyProps) -> BodyProps {
        BodyProps {
            anchor: top.anchor.or(self.anchor),
            l_ins: top.l_ins.or(self.l_ins),
            t_ins: top.t_ins.or(self.t_ins),
            r_ins: top.r_ins.or(self.r_ins),
            b_ins: top.b_ins.or(self.b_ins),
            wrap: top.wrap.or(self.wrap),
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
        style.underline = Some(!v.is_empty() && !v.eq_ignore_ascii_case("none"));
    }
    if let Some(v) = xml::attr(node, "strike") {
        let v = v.trim();
        style.strike = Some(!v.is_empty() && !v.eq_ignore_ascii_case("noStrike"));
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
    PptxRun {
        text,
        size_pt: style.size_pt.unwrap_or(18.0),
        bold: style.bold.unwrap_or(false),
        italic: style.italic.unwrap_or(false),
        underline: style.underline.unwrap_or(false),
        strike: style.strike.unwrap_or(false),
        color,
        font_family,
        font_family_ea,
        baseline: style.baseline,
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

    let mut paragraphs = Vec::new();
    let mut auto_counters: [Option<(String, u32)>; 9] = std::array::from_fn(|_| None);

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
            runs.push(resolve_run(&run_style, text, theme, map));
        }

        let base_size = runs
            .first()
            .map(|r| r.size_pt)
            .or(para_style.size_pt)
            .unwrap_or(18.0)
            .max(1.0);

        let line_spacing = match para_style.line_spacing {
            Some(SpacingVal::Pct(v)) => Some(v.max(0.1)),
            Some(SpacingVal::Pts(pt)) => Some((pt / base_size).max(0.1)),
            None => None,
        };
        let to_pt = |v: SpacingVal| match v {
            SpacingVal::Pts(pt) => pt,
            SpacingVal::Pct(f) => f * base_size,
        };
        let space_before_pt = para_style.space_before.map(to_pt);
        let space_after_pt = para_style.space_after.map(to_pt);

        let visible = runs.iter().any(|r| !r.text.trim().is_empty());
        let bullet = if visible {
            match &para_style.bullet {
                Some(BulletSpec::Char(ch)) if !ch.is_empty() => Some(ch.clone()),
                Some(BulletSpec::AutoNum { kind, start_at }) => {
                    let slot = level as usize;
                    for deeper in auto_counters.iter_mut().skip(slot + 1) {
                        *deeper = None;
                    }
                    let counter = match &mut auto_counters[slot] {
                        Some((k, count)) if k == kind => {
                            *count = count.saturating_add(1);
                            *count
                        },
                        slot_val => {
                            let count = *start_at;
                            *slot_val = Some((kind.clone(), count));
                            count
                        },
                    };
                    Some(format_auto_num(kind, counter))
                },
                _ => None,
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
            runs,
        });
    }

    PptxTextBody {
        anchor: body.anchor_or(),
        inset: body.inset_or(),
        wrap: body.wrap_or(),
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
        assert_eq!(p.line_spacing, Some(1.5));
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
    fn formats_romans_and_letters() {
        assert_eq!(format_auto_num("romanUcPeriod", 4), "IV.");
        assert_eq!(format_auto_num("alphaLcParenR", 27), "aa)");
        assert_eq!(format_auto_num("arabicParenBoth", 3), "(3)");
    }
}
