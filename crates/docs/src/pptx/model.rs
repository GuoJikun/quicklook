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
    /// 幻灯片 XML 中 `show="0"` / `show="false"`（普通视图仍渲染，仅标记）
    pub hidden: bool,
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
    /// 分边描边（表格单元格等需要区分四边样式的元素）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub borders: Option<PptxBorders>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadow: Option<PptxShadow>,
    /// 形状发光（`a:glow`，来自本地 `effectLst` 或主题 `effectStyleLst`）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glow: Option<PptxGlow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inner_shadow: Option<PptxInnerShadow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub soft_edge: Option<PptxSoftEdge>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reflection: Option<PptxReflection>,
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
    /// 图片拉伸目标子矩形（`a:stretch/a:fillRect`）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stretch: Option<PptxStretch>,
    /// 图片平铺（`a:tile`）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tile: Option<PptxTile>,
    /// 图片色调/透明度效果（`a:blip` 子节点）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blip_effects: Option<PptxBlipEffects>,
    /// 原始图像像素尺寸（平铺缩放需要）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_size: Option<PptxImageSize>,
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
            borders: None,
            shadow: None,
            glow: None,
            inner_shadow: None,
            soft_edge: None,
            reflection: None,
            preset: None,
            path: None,
            text: None,
            src: None,
            source_part: None,
            crop: None,
            stretch: None,
            tile: None,
            blip_effects: None,
            image_size: None,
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
    RadialGradient {
        /// 中心点（0..1，相对形状包围盒）
        cx: f64,
        cy: f64,
        /// 半径（相对包围盒，覆盖最远角）
        r: f64,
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
        #[serde(skip_serializing_if = "Option::is_none")]
        crop: Option<PptxCrop>,
        #[serde(skip_serializing_if = "Option::is_none")]
        stretch: Option<PptxStretch>,
        #[serde(skip_serializing_if = "Option::is_none")]
        tile: Option<Box<PptxTile>>,
        #[serde(skip_serializing_if = "Option::is_none")]
        effects: Option<Box<PptxBlipEffects>>,
        #[serde(skip_serializing_if = "Option::is_none")]
        image_size: Option<PptxImageSize>,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct PptxStroke {
    pub color: String,
    pub width_emu: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cap: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub join: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub miter_limit: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub head: Option<PptxLineEnd>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tail: Option<PptxLineEnd>,
}

/// 线端箭头（`a:headEnd` / `a:tailEnd`）。
#[derive(Debug, Clone, Serialize)]
pub struct PptxLineEnd {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length: Option<String>,
}

/// 四边独立描边；缺失的一侧表示该边无描边。
#[derive(Debug, Clone, Default, Serialize)]
pub struct PptxBorders {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top: Option<PptxStroke>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub right: Option<PptxStroke>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bottom: Option<PptxStroke>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left: Option<PptxStroke>,
}

/// 形状外阴影（`a:outerShdw` / `a:prstShdw`）。
#[derive(Debug, Clone, Serialize)]
pub struct PptxShadow {
    /// CSS 颜色（可含 alpha）
    pub color: String,
    pub blur_emu: f64,
    pub offset_x_emu: f64,
    pub offset_y_emu: f64,
}

/// 形状发光（`a:glow`）；前端以零偏移阴影近似渲染。
#[derive(Debug, Clone, Serialize)]
pub struct PptxGlow {
    /// CSS 颜色（可含 alpha）
    pub color: String,
    pub radius_emu: f64,
}

/// 形状内阴影（`a:innerShdw`）。
#[derive(Debug, Clone, Serialize)]
pub struct PptxInnerShadow {
    pub color: String,
    pub blur_emu: f64,
    pub offset_x_emu: f64,
    pub offset_y_emu: f64,
}

/// 柔化边缘（`a:softEdge`）。
#[derive(Debug, Clone, Serialize)]
pub struct PptxSoftEdge {
    pub radius_emu: f64,
}

/// 倒影（`a:reflection`）。
#[derive(Debug, Clone, Serialize)]
pub struct PptxReflection {
    pub blur_emu: f64,
    pub offset_x_emu: f64,
    pub offset_y_emu: f64,
    pub start_opacity: f64,
    pub end_opacity: f64,
    pub start_pos: f64,
    pub end_pos: f64,
    pub fade_dir_deg: f64,
    pub scale_x: f64,
    pub scale_y: f64,
    pub alignment: String,
}

impl PptxBorders {
    pub fn is_empty(&self) -> bool {
        self.top.is_none() && self.right.is_none() && self.bottom.is_none() && self.left.is_none()
    }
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

/// 图片在形状内的拉伸区域（四边相对形状的内缩比例，0..1）。
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct PptxStretch {
    pub l: f64,
    pub t: f64,
    pub r: f64,
    pub b: f64,
}

/// 图片平铺参数：`tx/ty` 为 EMU 偏移，`sx/sy` 为缩放比例。
#[derive(Debug, Clone, Default, Serialize)]
pub struct PptxTile {
    pub tx: f64,
    pub ty: f64,
    pub sx: f64,
    pub sy: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flip: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub algn: Option<String>,
}

/// `a:blip` 图片效果（透明度、灰度、二值化、亮度/对比度）。
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct PptxBlipEffects {
    /// 不透明度倍率（0..1）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alpha: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grayscale: Option<bool>,
    /// 二值化阈值（0..1）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bi_level: Option<f64>,
    /// 亮度补偿（-1..1）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lum_bright: Option<f64>,
    /// 对比度补偿（-1..1）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lum_contrast: Option<f64>,
}

impl PptxBlipEffects {
    pub fn is_empty(&self) -> bool {
        self.alpha.is_none()
            && self.grayscale.is_none()
            && self.bi_level.is_none()
            && self.lum_bright.is_none()
            && self.lum_contrast.is_none()
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct PptxImageSize {
    pub w_px: f64,
    pub h_px: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PptxAnchor {
    Top,
    Middle,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum PptxTextVertical {
    #[serde(rename = "vert")]
    Vert,
    #[serde(rename = "vert270")]
    Vert270,
    #[serde(rename = "eaVert")]
    EaVert,
    #[serde(rename = "mongolianVert")]
    MongolianVert,
    #[serde(rename = "wordArtVert")]
    WordArtVert,
    #[serde(rename = "wordArtVertRtl")]
    WordArtVertRtl,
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
    /// `a:bodyPr/@vert` 指定竖排方向；缺省为横排
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vertical: Option<PptxTextVertical>,
    /// `a:bodyPr/@rot` 文本旋转角度（度）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotation_deg: Option<f64>,
    pub paragraphs: Vec<PptxParagraph>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PptxParagraph {
    pub align: PptxAlign,
    pub level: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_spacing: Option<f64>, // CSS line-height 倍数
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
    /// 项目符号颜色（CSS）；`a:buClr` 或回退文本颜色
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bullet_color: Option<String>,
    /// 项目符号字号（pt）；按 `a:buSzPct` / `a:buSzPts` 解析
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bullet_size_pt: Option<f64>,
    /// 项目符号字体（`a:buFont`）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bullet_font: Option<String>,
    pub runs: Vec<PptxRun>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PptxCaps {
    All,
    Small,
}

#[derive(Debug, Clone, Serialize)]
pub struct PptxRun {
    pub text: String,
    pub size_pt: f64,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    /// 下划线样式（`a:rPr/@u`，如 dbl / wavy / dotted）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub underline_style: Option<String>,
    /// 文本高亮背景色（CSS）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub highlight: Option<String>,
    /// 字符间距（pt，`a:rPr/@spc`，可为负）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub char_spacing_pt: Option<f64>,
    /// 大小写转换（`a:rPr/@cap`）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caps: Option<PptxCaps>,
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
