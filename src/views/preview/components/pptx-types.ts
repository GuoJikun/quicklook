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
    | { type: 'blip'; src: string; source_part: string }

export interface PptxStroke {
    color: string
    width_emu: number
    dash?: string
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

export interface PptxCrop {
    /** 四边被裁掉的比例（0..1） */
    l: number
    t: number
    r: number
    b: number
}

export type PptxNodeType = 'shape' | 'picture' | 'unsupported'

export type PptxAnchor = 'top' | 'middle' | 'bottom'
export type PptxAlign = 'left' | 'center' | 'right' | 'justify'

export interface PptxRun {
    text: string
    size_pt: number
    bold: boolean
    italic: boolean
    underline: boolean
    strike: boolean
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
    runs: PptxRun[]
}

export interface PptxTextBody {
    anchor: PptxAnchor
    /** left, top, right, bottom（EMU） */
    inset: [number, number, number, number]
    wrap: boolean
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
    preset?: string
    path?: string
    text?: PptxTextBody
    src?: string
    source_part?: string
    crop?: PptxCrop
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
