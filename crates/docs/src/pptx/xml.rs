//! OOXML 只读 DOM 辅助函数（基于 roxmltree）。
//!
//! 约定：元素按本地名匹配（调用上下文已区分 PresentationML / DrawingML），
//! 关系属性（r:id / r:embed）按命名空间匹配，避免与普通 `id` 属性冲突。

use quicklook_error::{QuickLookError, Result};
use roxmltree::{Document, Node, ParsingOptions};

pub const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
/// Strict OOXML（ISO/IEC 29500 Strict）使用独立的关系命名空间。
pub const NS_R_STRICT: &str = "http://purl.oclc.org/ooxml/officeDocument/relationships";

pub type XmlNode<'a, 'i> = Node<'a, 'i>;

/// 解析 XML 文本：禁用 DTD 与外部实体，限制节点数量（由 Package 层控制字节上限）。
pub fn parse_doc<'a>(text: &'a str, part: &str) -> Result<Document<'a>> {
    let options = ParsingOptions {
        allow_dtd: false,
        nodes_limit: 2_000_000,
        entity_resolver: None,
    };
    Document::parse_with_options(text, options)
        .map_err(|e| QuickLookError::PptxParse(format!("XML 解析失败 ({part}): {e}")))
}

pub fn is_node(node: Node<'_, '_>, local: &str) -> bool {
    node.is_element() && node.tag_name().name() == local
}

/// 第一个指定本地名的元素子节点。
pub fn child<'a, 'i>(parent: Node<'a, 'i>, local: &str) -> Option<Node<'a, 'i>> {
    parent.children().find(|n| is_node(*n, local))
}

/// 指定本地名的直接元素子节点。
pub fn children<'a, 'i>(parent: Node<'a, 'i>, local: &str) -> Vec<Node<'a, 'i>> {
    parent.children().filter(|n| is_node(*n, local)).collect()
}

pub fn first_element_child<'a, 'i>(parent: Node<'a, 'i>) -> Option<Node<'a, 'i>> {
    parent.children().find(|n| n.is_element())
}

/// 展开 `mc:AlternateContent`：优先选用 `Fallback`（通常更简单、可渲染），
/// 否则使用第一个 `Choice`；返回该分支内的元素子节点（递归展开嵌套的 AlternateContent）。
pub fn expanded_children<'a, 'i>(parent: Node<'a, 'i>) -> Vec<Node<'a, 'i>> {
    let mut out = Vec::new();
    for node in parent.children().filter(|n| n.is_element()) {
        if is_node(node, "AlternateContent") {
            let branch = child(node, "Fallback").or_else(|| child(node, "Choice"));
            if let Some(branch) = branch {
                out.extend(expanded_children(branch));
            }
        } else {
            out.push(node);
        }
    }
    out
}

/// 普通（无命名空间）属性。
pub fn attr<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.attribute(name)
}

/// OOXML 关系命名空间属性（`r:id` / `r:embed` / `r:link` 等），同时兼容 Transitional 与 Strict。
pub fn rel_attr<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.attribute((NS_R, name))
        .or_else(|| node.attribute((NS_R_STRICT, name)))
}

pub fn attr_f64(node: Node<'_, '_>, name: &str) -> Option<f64> {
    attr(node, name).and_then(|v| v.trim().parse::<f64>().ok())
}

pub fn attr_u32(node: Node<'_, '_>, name: &str) -> Option<u32> {
    attr(node, name)
        .and_then(|v| v.trim().parse::<u64>().ok())
        .and_then(|v| u32::try_from(v).ok())
}

pub fn attr_bool(node: Node<'_, '_>, name: &str) -> Option<bool> {
    attr(node, name).and_then(parse_bool)
}

pub fn parse_bool(value: &str) -> Option<bool> {
    match value.trim() {
        "1" | "true" | "on" => Some(true),
        "0" | "false" | "off" => Some(false),
        _ => None,
    }
}

/// 解析 OOXML 百分比：`"50%"` 或 `"50000"` 均返回 `0.5`。
pub fn pct_value(value: &str) -> Option<f64> {
    let v = value.trim();
    if let Some(num) = v.strip_suffix('%') {
        return num.trim().parse::<f64>().ok().map(|n| n / 100.0);
    }
    v.parse::<f64>().ok().map(|n| n / 100_000.0)
}

pub fn attr_pct(node: Node<'_, '_>, name: &str) -> Option<f64> {
    attr(node, name).and_then(pct_value)
}

/// 解析 ST_Coordinate（EMU，支持 mm/cm/in/pt/pc/pi 物理单位）。
pub fn parse_coord_value(value: &str) -> Option<f64> {
    let v = value.trim();
    for (suffix, factor) in [
        ("mm", 36_000.0),
        ("cm", 360_000.0),
        ("in", 914_400.0),
        ("pt", 12_700.0),
        ("pc", 152_400.0),
        ("pi", 152_400.0),
    ] {
        if let Some(num) = v.strip_suffix(suffix) {
            return num.trim().parse::<f64>().ok().map(|n| n * factor);
        }
    }
    v.parse::<f64>().ok()
}

pub fn attr_coord(node: Node<'_, '_>, name: &str) -> Option<f64> {
    attr(node, name).and_then(parse_coord_value)
}

/// 元素自身及其后代文本节点的拼接（用于 `a:t` 等）。
pub fn text_content(node: Node<'_, '_>) -> String {
    let mut out = String::new();
    for d in node.descendants() {
        if d.is_text()
            && let Some(t) = d.text()
        {
            out.push_str(t);
        }
    }
    out
}
