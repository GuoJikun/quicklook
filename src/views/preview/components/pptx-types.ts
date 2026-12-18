/** PPTX 只读解析模型（与 crates/docs/src/pptx/model.rs 序列化结果对应） */

export interface PptxGradientStop {
    pos: number
    color: string
}

export type PptxFill =
    | { type: 'solid'; color: string }
    | { type: 'linear_gradient'; angle_deg: number; stops: PptxGradientStop[] }
    | {
          type: 'radial_gradient'
          cx: number
          cy: number
          r: number
          stops: PptxGradientStop[]
      }
    | { type: 'pattern'; preset: string; fg_color: string; bg_color: string }
    | {
          type: 'blip'
          src: string
          source_part: string
          crop?: PptxCrop
          stretch?: PptxStretch
          tile?: PptxTile
          effects?: PptxBlipEffects
          image_size?: PptxImageSize
      }

export type PptxLineCap = 'flat' | 'round' | 'square'
export type PptxLineJoin = 'round' | 'bevel' | 'miter'

export interface PptxLineEnd {
    type: string
    width?: string
    length?: string
}

export interface PptxStroke {
    color: string
    width_emu: number
    dash?: string
    cap?: PptxLineCap
    join?: PptxLineJoin
    miter_limit?: number
    head?: PptxLineEnd
    tail?: PptxLineEnd
}

export interface PptxBorders {
    top?: PptxStroke
    right?: PptxStroke
    bottom?: PptxStroke
    left?: PptxStroke
}

export interface PptxShadow {
    color: string
    blur_emu: number
    offset_x_emu: number
    offset_y_emu: number
}

/** 形状发光（`a:glow`），前端以零偏移阴影近似渲染 */
export interface PptxGlow {
    color: string
    radius_emu: number
}

export interface PptxInnerShadow {
    color: string
    blur_emu: number
    offset_x_emu: number
    offset_y_emu: number
}

export interface PptxSoftEdge {
    radius_emu: number
}

export interface PptxReflection {
    blur_emu: number
    offset_x_emu: number
    offset_y_emu: number
    start_opacity: number
    end_opacity: number
    start_pos: number
    end_pos: number
    fade_dir_deg: number
    scale_x: number
    scale_y: number
    alignment: string
}

export interface PptxCrop {
    /** 四边被裁掉的比例（0..1） */
    l: number
    t: number
    r: number
    b: number
}

/** 图片拉伸目标子矩形（四边相对形状的内缩比例，0..1） */
export interface PptxStretch {
    l: number
    t: number
    r: number
    b: number
}

/** 图片平铺：tx/ty 为 EMU 偏移，sx/sy 为缩放比例 */
export interface PptxTile {
    tx: number
    ty: number
    sx: number
    sy: number
    flip?: string
    algn?: string
}

/** `a:blip` 图片色调/透明度效果 */
export interface PptxBlipEffects {
    /** 不透明度倍率（0..1） */
    alpha?: number
    grayscale?: boolean
    /** 二值化阈值（0..1） */
    bi_level?: number
    /** 亮度补偿（-1..1） */
    lum_bright?: number
    /** 对比度补偿（-1..1） */
    lum_contrast?: number
}

/** 原始图像像素尺寸 */
export interface PptxImageSize {
    w_px: number
    h_px: number
}

export type PptxNodeType = 'shape' | 'picture' | 'unsupported'

export type PptxAnchor = 'top' | 'middle' | 'bottom'
export type PptxAlign = 'left' | 'center' | 'right' | 'justify'
export type PptxTextVertical =
    | 'vert'
    | 'vert270'
    | 'eaVert'
    | 'mongolianVert'
    | 'wordArtVert'
    | 'wordArtVertRtl'
export type PptxCaps = 'all' | 'small'

export interface PptxRun {
    text: string
    size_pt: number
    bold: boolean
    italic: boolean
    underline: boolean
    strike: boolean
    /** 下划线样式（sng / dbl / wavy / dotted / dash 等） */
    underline_style?: string
    /** 文本高亮背景色（CSS） */
    highlight?: string
    /** 字符间距（pt，可为负） */
    char_spacing_pt?: number
    /** 大小写转换 */
    caps?: PptxCaps
    color: string
    font_family?: string
    font_family_ea?: string
    /** 上标为正、下标为负的比例 */
    baseline?: number
}

export interface PptxParagraph {
    align: PptxAlign
    level: number
    line_spacing?: number
    space_before_pt?: number
    space_after_pt?: number
    /** EMU */
    mar_l: number
    /** EMU，首行缩进（负值表示悬挂缩进） */
    indent: number
    bullet?: string
    /** 项目符号颜色（CSS） */
    bullet_color?: string
    /** 项目符号字号（pt） */
    bullet_size_pt?: number
    /** 项目符号字体 */
    bullet_font?: string
    runs: PptxRun[]
}

export interface PptxTextBody {
    anchor: PptxAnchor
    /** left, top, right, bottom（EMU） */
    inset: [number, number, number, number]
    wrap: boolean
    /** 竖排方向；缺省为横排 */
    vertical?: PptxTextVertical
    /** 文本旋转角度（度） */
    rotation_deg?: number
    paragraphs: PptxParagraph[]
}

export interface PptxNode {
    id: string
    type: PptxNodeType
    x: number
    y: number
    w: number
    h: number
    rotation: number
    flip_h: boolean
    flip_v: boolean
    fill?: PptxFill
    stroke?: PptxStroke
    borders?: PptxBorders
    shadow?: PptxShadow
    glow?: PptxGlow
    inner_shadow?: PptxInnerShadow
    soft_edge?: PptxSoftEdge
    reflection?: PptxReflection
    preset?: string
    path?: string
    text?: PptxTextBody
    src?: string
    source_part?: string
    crop?: PptxCrop
    stretch?: PptxStretch
    tile?: PptxTile
    blip_effects?: PptxBlipEffects
    image_size?: PptxImageSize
    label?: string
}

export interface PptxSlide {
    index: number
    background: PptxFill | null
    nodes: PptxNode[]
    notes?: string
    /** 幻灯片 `show="0"`：普通视图仍渲染，仅作标记 */
    hidden: boolean
}

export interface PptxDeck {
    width_emu: number
    height_emu: number
    slides: PptxSlide[]
    warnings: string[]
}

export interface PptxState {
    /** 当前页（1-based） */
    current: number
    total: number
    /** 相对「适应窗口」的缩放倍数，1 即 100% */
    zoom: number
}
