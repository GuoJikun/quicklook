use serde::Serialize;

/// 只读 PPTX 解析结果（对齐预览渲染所需的扁平模型，不包含写入/编辑状态）。
#[derive(Debug, Clone, Serialize, Default)]
pub struct PptxDeck {
    pub width_emu: f64,
    pub height_emu: f64,
    pub slides: Vec<PptxSlide>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PptxSlide {
    /// 0-based 页码
    pub index: u32,
    pub background: Option<PptxFill>,
    pub nodes: Vec<PptxNode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PptxNodeType {
    Shape,
    Picture,
    Unsupported,
}

/// 已展开组合变换、坐标位于幻灯片绝对坐标系（EMU）的扁平节点。
#[derive(Debug, Clone, Serialize)]
pub struct PptxNode {
    pub id: String,
    #[serde(rename = "type")]
    pub node_type: PptxNodeType,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// 顺时针旋转角度（度），绕节点中心
    pub rotation: f64,
    pub flip_h: bool,
    pub flip_v: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<PptxFill>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stroke: Option<PptxStroke>,
    /// 预设几何名称（自定义几何为 None）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    /// 本地坐标系（0..w, 0..h，EMU）下的 SVG path
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<PptxTextBody>,
    /// 图片缓存文件绝对路径
    #[serde(skip_serializing_if = "Option::is_none")]
    pub src: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_part: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crop: Option<PptxCrop>,
    /// 未支持元素的类型标签（chart / smartart / ole ...）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

impl PptxNode {
    pub(crate) fn shape(id: String) -> Self {
        Self {
            id,
            node_type: PptxNodeType::Shape,
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
            rotation: 0.0,
            flip_h: false,
            flip_v: false,
            fill: None,
            stroke: None,
            preset: None,
            path: None,
            text: None,
            src: None,
            source_part: None,
            crop: None,
            label: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PptxGradientStop {
    /// 0..1
    pub pos: f64,
    pub color: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PptxFill {
    Solid {
        color: String,
    },
    LinearGradient {
        angle_deg: f64,
        stops: Vec<PptxGradientStop>,
    },
    Pattern {
        preset: String,
        fg_color: String,
        bg_color: String,
    },
    Blip {
        src: String,
        source_part: String,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct PptxStroke {
    pub color: String,
    pub width_emu: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dash: Option<String>,
}

/// 图片裁剪比例（0..1，表示四边被裁掉的比例）。
#[derive(Debug, Clone, Copy, Serialize, Default)]
pub struct PptxCrop {
    pub l: f64,
    pub t: f64,
    pub r: f64,
    pub b: f64,
}

impl PptxCrop {
    pub fn is_zero(&self) -> bool {
        self.l == 0.0 && self.t == 0.0 && self.r == 0.0 && self.b == 0.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PptxAnchor {
    Top,
    Middle,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PptxAlign {
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Debug, Clone, Serialize)]
pub struct PptxTextBody {
    pub anchor: PptxAnchor,
    /// left, top, right, bottom（EMU）
    pub inset: [f64; 4],
    pub wrap: bool,
    pub paragraphs: Vec<PptxParagraph>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PptxParagraph {
    pub align: PptxAlign,
    pub level: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_spacing: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub space_before_pt: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub space_after_pt: Option<f64>,
    /// EMU
    pub mar_l: f64,
    /// EMU（首行缩进，可为负表示悬挂）
    pub indent: f64,
    /// 已计算好的项目符号/编号标记文本（如 "•" / "1."）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bullet: Option<String>,
    pub runs: Vec<PptxRun>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PptxRun {
    pub text: String,
    pub size_pt: f64,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub color: String,
    /// 拉丁/默认字体
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    /// 东亚字体（CJK 回退）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_family_ea: Option<String>,
    /// 上标为正、下标为负的比例（如 0.3 / -0.25）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub baseline: Option<f64>,
}
