<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { convertFileSrc } from '@tauri-apps/api/core'
import type {
    PptxBlipEffects,
    PptxDeck,
    PptxFill,
    PptxNode,
    PptxParagraph,
    PptxRun,
    PptxBorders,
    PptxCrop,
    PptxImageSize,
    PptxLineEnd,
    PptxState,
    PptxStretch,
    PptxStroke,
    PptxTextBody,
    PptxTile,
} from './pptx-types'

defineOptions({
    name: 'PptxViewer',
})

const props = defineProps<{
    deck: PptxDeck
}>()

const emit = defineEmits<{
    (e: 'state', value: PptxState): void
}>()

const { t, te } = useI18n()

/** 1pt = 12700 EMU；SVG 用户坐标即 EMU */
const EMU_PER_PT = 12700
/** foreignObject 内先按 1 CSS px = 9525 EMU 布局（960×540 级别），再整体缩放到 SVG 用户坐标。
 *  直接把 EMU 当 CSS px 会让字号达到数十万 px，Chromium/WebView2 会跳过文字绘制。 */
const EMU_PER_CSS_PX = 9525
const emuToCssPx = (emu: number) => (Number.isFinite(emu) ? emu : 0) / EMU_PER_CSS_PX
const ptToCssPx = (pt: number) => (Number.isFinite(pt) ? pt : 0) * (EMU_PER_PT / EMU_PER_CSS_PX)
const ZOOM_MIN = 0.5
const ZOOM_MAX = 4
const ZOOM_STEP = 0.1
/** 需与样式 .pptx-stage 的 padding 保持一致 */
const STAGE_PAD = 24
const DEFAULT_FONT_SIZE = 18

interface GradientDef {
    id: string
    kind: 'linear' | 'radial'
    x1: number
    y1: number
    x2: number
    y2: number
    cx: number
    cy: number
    r: number
    stops: { offset: string; color: string }[]
}

interface PatternShape {
    d: string
    fill?: 'fg' | 'bg'
    stroke?: 'fg' | 'bg'
    strokeWidth?: number
}

interface PatternDef {
    id: string
    fg: string
    bg: string
    size: number
    shapes: PatternShape[]
}

interface ClipDef {
    id: string
    path?: string
    rect?: { x: number; y: number; w: number; h: number }
}

interface ImagePatternDef {
    id: string
    href: string
    x: number
    y: number
    tileW: number
    tileH: number
    imageX: number
    imageY: number
    imageW: number
    imageH: number
    transform?: string
    style?: Record<string, string>
}

interface MarkerDef {
    id: string
    kind: string
    color: string
    markerWidth: number
    markerHeight: number
    refX: number
}

interface MaskDef {
    id: string
    x: number
    y: number
    w: number
    h: number
    fill: string
}

interface InnerShadowFilterDef {
    id: string
    color: string
    opacity: number
    dx: number
    dy: number
    blur: number
}

interface RenderDefs {
    gradients: GradientDef[]
    patterns: PatternDef[]
    imagePatterns: ImagePatternDef[]
    clips: ClipDef[]
    markers: MarkerDef[]
    masks: MaskDef[]
    filters: InnerShadowFilterDef[]
}

interface RenderImage {
    href: string
    x: number
    y: number
    w: number
    h: number
    clipId: string
    style?: Record<string, string>
}

interface RenderImageTile {
    paint: string
    style?: Record<string, string>
}

interface RenderStroke {
    color: string
    width: number
    dasharray?: string
    cap?: 'butt' | 'round' | 'square'
    join?: 'round' | 'bevel' | 'miter'
    miterLimit?: number
    markerStart?: string
    markerEnd?: string
}

interface RenderReflection {
    maskId: string
    transform: string
    style?: Record<string, string>
}

interface RenderBorderLine {
    x1: number
    y1: number
    x2: number
    y2: number
    stroke: RenderStroke
}

interface RenderRun {
    text: string
    style: Record<string, string>
}

interface RenderParagraph {
    style: Record<string, string>
    bulletStyle?: Record<string, string>
    bullet?: string
    runs: RenderRun[]
    empty: boolean
}

interface RenderText {
    frameStyle: Record<string, string>
    containerStyle: Record<string, string>
    paragraphs: RenderParagraph[]
}

interface RenderedNode {
    key: string
    kind: 'shape' | 'picture' | 'unsupported'
    transform: string
    path?: string
    fillPaint: string
    fillImage?: RenderImage
    stroke?: RenderStroke
    pathStroke?: RenderStroke
    shadowStyle?: Record<string, string>
    borderLines: RenderBorderLine[]
    image?: RenderImage
    imageTile?: RenderImageTile
    innerShadowFilter?: string
    reflection?: RenderReflection
    strokeBox?: RenderStroke
    text?: RenderText
    textTransform?: string
    label?: string
    labelSize?: number
    labelStroke?: RenderStroke
    w: number
    h: number
}

const current = ref(1)
const zoom = ref(1)
const viewportRef = ref<HTMLDivElement>()
const viewportSize = ref({ w: 960, h: 600 })

const total = computed(() => props.deck.slides.length)
const slideIndex = computed(() =>
    Math.min(Math.max(current.value - 1, 0), Math.max(total.value - 1, 0)),
)
const slide = computed(() => props.deck.slides[slideIndex.value] ?? null)
const slideWidth = computed(() => (props.deck.width_emu > 0 ? props.deck.width_emu : 9144000))
const slideHeight = computed(() => (props.deck.height_emu > 0 ? props.deck.height_emu : 6858000))

const fitScale = computed(() => {
    const availW = Math.max(viewportSize.value.w - STAGE_PAD * 2, 80)
    const availH = Math.max(viewportSize.value.h - STAGE_PAD * 2, 80)
    return Math.min(availW / slideWidth.value, availH / slideHeight.value)
})

const displayWidth = computed(() => Math.max(1, slideWidth.value * fitScale.value * zoom.value))
const displayHeight = computed(() => Math.max(1, slideHeight.value * fitScale.value * zoom.value))

const fileUrl = (path?: string): string | undefined => {
    if (!path) return undefined
    try {
        return convertFileSrc(path)
    } catch {
        return undefined
    }
}

const rectPath = (w: number, h: number) =>
    `M 0 0 L ${Math.max(0, w)} 0 L ${Math.max(0, w)} ${Math.max(0, h)} L 0 ${Math.max(0, h)} Z`

const clamp01 = (v: number) => Math.min(1, Math.max(0, Number.isFinite(v) ? v : 0))

const buildPatternShapes = (presetRaw: string, size: number, strokeWidth: number): PatternShape[] => {
    const preset = (presetRaw || 'pct50').trim()
    const f = (v: number) => String(Math.round(v * 100) / 100)
    const line = (
        x1: number,
        y1: number,
        x2: number,
        y2: number,
        stroke: 'fg' | 'bg' = 'fg',
        width = strokeWidth,
    ): PatternShape => ({
        d: `M ${f(x1)} ${f(y1)} L ${f(x2)} ${f(y2)}`,
        stroke,
        strokeWidth: width,
    })
    const dot = (
        cx: number,
        cy: number,
        r: number,
        fill: 'fg' | 'bg' = 'fg',
    ): PatternShape => ({
        d: `M ${f(cx - r)} ${f(cy)} a ${f(r)} ${f(r)} 0 1 0 ${f(2 * r)} 0 a ${f(r)} ${f(r)} 0 1 0 ${f(-2 * r)} 0 Z`,
        fill,
    })
    const rect = (x: number, y: number, w: number, h: number, fill: 'fg' | 'bg' = 'fg'): PatternShape => ({
        d: `M ${f(x)} ${f(y)} L ${f(x + w)} ${f(y)} L ${f(x + w)} ${f(y + h)} L ${f(x)} ${f(y + h)} Z`,
        fill,
    })
    const mid = size / 2
    const thin = Math.max(strokeWidth * 0.5, 0.01)
    const thick = strokeWidth * 2
    const gridDots = (count: number, fill: 'fg' | 'bg', radius: number) => {
        const shapes: PatternShape[] = []
        const cols = 4
        const total = cols * cols
        for (let i = 0; i < Math.min(count, total); i++) {
            const col = i % cols
            const row = Math.floor(i / cols)
            shapes.push(dot(((col + 0.5) / cols) * size, ((row + 0.5) / cols) * size, radius, fill))
        }
        return shapes
    }

    const pctMatch = /^pct(\d+)$/.exec(preset)
    if (pctMatch) {
        const pct = Math.min(100, Math.max(0, Number(pctMatch[1])))
        const radius = Math.max(size * 0.08, strokeWidth * 0.45)
        if (pct >= 50) {
            const holes = Math.round((16 * (100 - pct)) / 100)
            return [rect(0, 0, size, size), ...gridDots(holes, 'bg', radius)]
        }
        const dots = Math.max(1, Math.round((16 * pct) / 100))
        return gridDots(dots, 'fg', radius)
    }

    switch (preset) {
        case 'solidFg':
        case 'solidBg':
            return [rect(0, 0, size, size, preset === 'solidFg' ? 'fg' : 'bg')]
        case 'horz':
            return [line(0, mid, size, mid)]
        case 'ltHorz':
            return [line(0, mid, size, mid, 'fg', thin)]
        case 'dkHorz':
            return [line(0, mid, size, mid, 'fg', thick)]
        case 'narHorz':
            return [line(0, size * 0.25, size, size * 0.25), line(0, size * 0.75, size, size * 0.75)]
        case 'dashHorz':
            return [line(0, mid, size * 0.45, mid), line(size * 0.55, mid, size, mid)]
        case 'vert':
            return [line(mid, 0, mid, size)]
        case 'ltVert':
            return [line(mid, 0, mid, size, 'fg', thin)]
        case 'dkVert':
            return [line(mid, 0, mid, size, 'fg', thick)]
        case 'narVert':
            return [line(size * 0.25, 0, size * 0.25, size), line(size * 0.75, 0, size * 0.75, size)]
        case 'dashVert':
            return [line(mid, 0, mid, size * 0.45), line(mid, size * 0.55, mid, size)]
        case 'cross':
            return [line(0, mid, size, mid), line(mid, 0, mid, size)]
        case 'diagCross':
            return [line(0, 0, size, size), line(0, size, size, 0)]
        case 'dnDiag':
            return [line(0, 0, size, size)]
        case 'upDiag':
            return [line(0, size, size, 0)]
        case 'ltDnDiag':
            return [line(0, 0, size, size, 'fg', thin)]
        case 'ltUpDiag':
            return [line(0, size, size, 0, 'fg', thin)]
        case 'dkDnDiag':
            return [line(0, 0, size, size, 'fg', thick)]
        case 'dkUpDiag':
            return [line(0, size, size, 0, 'fg', thick)]
        case 'wdDnDiag':
            return [line(0, 0, size, size, 'fg', thick * 1.4)]
        case 'wdUpDiag':
            return [line(0, size, size, 0, 'fg', thick * 1.4)]
        case 'dashDnDiag':
            return [line(0, 0, size * 0.4, size * 0.4), line(size * 0.5, size * 0.5, size * 0.9, size * 0.9)]
        case 'dashUpDiag':
            return [line(0, size, size * 0.4, size * 0.6), line(size * 0.5, size * 0.5, size * 0.9, size * 0.1)]
        case 'smGrid':
            return [
                line(0, mid, size, mid, 'fg', thin),
                line(mid, 0, mid, size, 'fg', thin),
                line(0, 0, size, 0, 'fg', thin),
                line(0, 0, 0, size, 'fg', thin),
            ]
        case 'lgGrid':
            return [line(0, mid, size, mid), line(mid, 0, mid, size)]
        case 'dotGrid': {
            const r = Math.max(size * 0.1, strokeWidth * 0.5)
            return [dot(0, 0, r), dot(size, 0, r), dot(0, size, r), dot(size, size, r)]
        }
        case 'smCheck':
        case 'lgCheck': {
            const cells = preset === 'smCheck' ? 4 : 2
            const cell = size / cells
            const shapes: PatternShape[] = []
            for (let row = 0; row < cells; row++) {
                for (let col = 0; col < cells; col++) {
                    if ((row + col) % 2 === 0) shapes.push(rect(col * cell, row * cell, cell, cell))
                }
            }
            return shapes
        }
        case 'smConfetti':
        case 'lgConfetti': {
            const r = Math.max(size * (preset === 'smConfetti' ? 0.07 : 0.11), strokeWidth * 0.4)
            const pts: [number, number][] =
                preset === 'smConfetti'
                    ? [
                          [0.2, 0.15],
                          [0.7, 0.3],
                          [0.45, 0.55],
                          [0.15, 0.8],
                          [0.8, 0.75],
                      ]
                    : [
                          [0.25, 0.25],
                          [0.75, 0.6],
                      ]
            return pts.map(([x, y]) => dot(x * size, y * size, r))
        }
        case 'horzBrick':
            return [
                line(0, mid, size, mid),
                line(0, 0, 0, mid),
                line(mid, mid, mid, size),
            ]
        case 'diagBrick':
            return [
                line(0, 0, size, size, 'fg', thin),
                line(0, mid, mid, 0),
                line(mid, size, size, mid),
            ]
        case 'solidDmnd':
            return [{ d: `M ${f(mid)} 0 L ${f(size)} ${f(mid)} L ${f(mid)} ${f(size)} L 0 ${f(mid)} Z`, fill: 'fg' }]
        case 'openDmnd':
            return [
                {
                    d: `M ${f(mid)} 0 L ${f(size)} ${f(mid)} L ${f(mid)} ${f(size)} L 0 ${f(mid)} Z`,
                    stroke: 'fg',
                    strokeWidth,
                },
            ]
        case 'dotDmnd':
            return [
                dot(0, 0, Math.max(size * 0.08, strokeWidth * 0.4)),
                dot(size, 0, Math.max(size * 0.08, strokeWidth * 0.4)),
                dot(0, size, Math.max(size * 0.08, strokeWidth * 0.4)),
                dot(size, size, Math.max(size * 0.08, strokeWidth * 0.4)),
                dot(mid, 0, Math.max(size * 0.08, strokeWidth * 0.4)),
                dot(0, mid, Math.max(size * 0.08, strokeWidth * 0.4)),
                dot(size, mid, Math.max(size * 0.08, strokeWidth * 0.4)),
                dot(mid, size, Math.max(size * 0.08, strokeWidth * 0.4)),
            ]
        case 'plaid':
            return [
                line(mid, 0, mid, size, 'fg', thick),
                line(0, mid, size, mid, 'fg', thick),
                line(0, 0, size, 0, 'fg', thin),
                line(0, size, size, size, 'fg', thin),
            ]
        case 'weave':
            return [
                line(0, size * 0.25, size * 0.75, size * 0.25),
                line(size * 0.25, 0, size * 0.25, size * 0.75),
                line(size * 0.25, size * 0.75, size, size * 0.75),
                line(size * 0.75, size * 0.25, size * 0.75, size),
            ]
        case 'wave':
            return [
                {
                    d: `M 0 ${f(mid)} Q ${f(size * 0.25)} 0 ${f(mid)} ${f(mid)} T ${f(size)} ${f(mid)}`,
                    stroke: 'fg',
                    strokeWidth,
                },
            ]
        case 'zigZag':
            return [
                {
                    d: `M 0 ${f(size * 0.75)} L ${f(size * 0.25)} ${f(size * 0.25)} L ${f(mid)} ${f(size * 0.75)} L ${f(size * 0.75)} ${f(size * 0.25)} L ${f(size)} ${f(size * 0.75)}`,
                    stroke: 'fg',
                    strokeWidth,
                },
            ]
        case 'sphere':
            return [
                dot(mid, mid, size * 0.22),
                dot(mid, mid, size * 0.1, 'bg'),
            ]
        case 'trellis':
            return [
                line(0, 0, size, size, 'fg', thin),
                line(0, size, size, 0, 'fg', thin),
                line(0, mid, size, mid, 'fg', thin),
                line(mid, 0, mid, size, 'fg', thin),
            ]
        case 'divot':
        case 'shingle':
        default:
            return [line(0, size, size, 0)]
    }
}

/** 将后端填充模型转换为 SVG paint（blip 图片由调用方叠加并裁剪） */
const buildFillPaint = (
    fill: PptxFill | null | undefined,
    key: string,
    defs: RenderDefs,
    patternSize: number,
): string => {
    if (!fill) return 'none'
    switch (fill.type) {
        case 'solid':
            return fill.color || '#000000'
        case 'linear_gradient': {
            const stops = fill.stops ?? []
            if (stops.length === 0) return 'none'
            const rad = ((fill.angle_deg || 0) * Math.PI) / 180
            const dx = Math.cos(rad) / 2
            const dy = Math.sin(rad) / 2
            const id = `pl-grad-${key}`
            defs.gradients.push({
                id,
                kind: 'linear',
                x1: 0.5 - dx,
                y1: 0.5 - dy,
                x2: 0.5 + dx,
                y2: 0.5 + dy,
                cx: 0.5,
                cy: 0.5,
                r: 0.5,
                stops: stops.map(stop => ({
                    offset: `${clamp01(stop.pos) * 100}%`,
                    color: stop.color || '#000000',
                })),
            })
            return `url(#${id})`
        }
        case 'radial_gradient': {
            const stops = fill.stops ?? []
            if (stops.length === 0) return 'none'
            const id = `pl-grad-${key}`
            defs.gradients.push({
                id,
                kind: 'radial',
                x1: 0,
                y1: 0.5,
                x2: 1,
                y2: 0.5,
                cx: clamp01(fill.cx ?? 0.5),
                cy: clamp01(fill.cy ?? 0.5),
                r: Math.max(0.01, Number.isFinite(fill.r) ? fill.r : 0.5),
                stops: stops.map(stop => ({
                    offset: `${clamp01(stop.pos) * 100}%`,
                    color: stop.color || '#000000',
                })),
            })
            return `url(#${id})`
        }
        case 'pattern': {
            const id = `pl-pat-${key}`
            const strokeWidth = Math.max(patternSize * 0.1, 1)
            defs.patterns.push({
                id,
                fg: fill.fg_color || '#000000',
                bg: fill.bg_color || '#ffffff',
                size: patternSize,
                shapes: buildPatternShapes(fill.preset || 'pct50', patternSize, strokeWidth),
            })
            return `url(#${id})`
        }
        case 'blip':
            return 'none'
    }
}

const DASH_FACTORS: Record<string, number[]> = {
    dot: [1, 3],
    dash: [4, 3],
    lgDash: [8, 3],
    dashDot: [4, 3, 1, 3],
    lgDashDot: [8, 3, 1, 3],
    lgDashDotDot: [8, 3, 1, 3, 1, 3],
    sysDash: [3, 1],
    sysDot: [1, 1],
    sysDashDot: [3, 1, 1, 1],
    sysDashDotDot: [3, 1, 1, 1, 1, 1],
}

const lineEndSizeFactor = (value: string | undefined, fallback: number): number => {
    switch ((value || '').trim().toLowerCase()) {
        case 'sm':
            return Math.max(1, fallback * 0.65)
        case 'lg':
            return fallback * 1.5
        default:
            return fallback
    }
}

const buildStroke = (stroke: PptxStroke, key?: string, defs?: RenderDefs): RenderStroke => {
    const width = Math.max(1, stroke.width_emu || 9525)
    const color = stroke.color || '#000000'
    const dash = stroke.dash?.trim()
    let dasharray: string | undefined
    if (dash && dash !== 'solid' && dash !== 'none') {
        const factors = DASH_FACTORS[dash] ?? [4, 3]
        dasharray = factors.map(factor => (factor * width).toFixed(0)).join(' ')
    }
    const addMarker = (end: PptxLineEnd | undefined, suffix: string): string | undefined => {
        if (!end || !defs || !key) return undefined
        const kind = (end.type || '').trim().toLowerCase()
        if (!kind || kind === 'none') return undefined
        const id = `${key}-${suffix}`
        const centered = kind === 'diamond' || kind === 'oval'
        defs.markers.push({
            id,
            kind,
            color,
            markerWidth: lineEndSizeFactor(end.length, 4),
            markerHeight: lineEndSizeFactor(end.width, 4),
            refX: centered ? 5 : 10,
        })
        return id
    }
    return {
        color,
        width,
        dasharray,
        cap: stroke.cap === 'flat' ? 'butt' : stroke.cap,
        join: stroke.join,
        miterLimit: stroke.miter_limit,
        markerStart: addMarker(stroke.head, 'head'),
        markerEnd: addMarker(stroke.tail, 'tail'),
    }
}

const buildBorderLines = (
    borders: PptxBorders | undefined,
    w: number,
    h: number,
): RenderBorderLine[] => {
    if (!borders) return []
    const lines: RenderBorderLine[] = []
    const push = (stroke: PptxStroke | undefined, x1: number, y1: number, x2: number, y2: number) => {
        if (!stroke) return
        lines.push({ x1, y1, x2, y2, stroke: buildStroke(stroke) })
    }
    push(borders.top, 0, 0, w, 0)
    push(borders.right, w, 0, w, h)
    push(borders.bottom, 0, h, w, h)
    push(borders.left, 0, 0, 0, h)
    return lines
}

const quoteFont = (name: string) => `'${name.replace(/\\/g, '\\\\').replace(/'/g, "\\'")}'`

const fontStack = (run: PptxRun): string => {
    const fonts: string[] = []
    const add = (name?: string) => {
        const trimmed = (name ?? '').trim()
        if (trimmed && !fonts.includes(trimmed)) fonts.push(trimmed)
    }
    add(run.font_family)
    // 缺失的西文字体（如 Bell Gothic Std Black / Agency FB）用 Segoe UI 先兜底，
    // 避免直接落到中文字体导致字宽变大、与相邻文本框重叠。
    add('Segoe UI')
    add(run.font_family_ea)
    const stack = fonts.map(quoteFont)
    stack.push("'Microsoft YaHei'", "'PingFang SC'", "'Noto Sans CJK SC'", 'sans-serif')
    return stack.join(', ')
}

const alignToCss = (align: PptxParagraph['align']): string => {
    switch (align) {
        case 'center':
            return 'center'
        case 'right':
            return 'right'
        case 'justify':
            return 'justify'
        default:
            return 'left'
    }
}

const underlineDecoration = (raw?: string): { style: string; thickness?: string } => {
    const value = (raw ?? '').trim().toLowerCase()
    if (!value || value === 'sng') return { style: 'solid' }
    if (value.startsWith('dbl')) return { style: 'double', thickness: '0.12em' }
    if (value.startsWith('dotted')) {
        return value.includes('heavy') ? { style: 'dotted', thickness: '0.14em' } : { style: 'dotted' }
    }
    if (value.startsWith('dotdash') || value.startsWith('dotdotdash')) {
        return value.includes('heavy') ? { style: 'dashed', thickness: '0.14em' } : { style: 'dashed' }
    }
    if (value.startsWith('dash')) {
        return value.includes('heavy') ? { style: 'dashed', thickness: '0.14em' } : { style: 'dashed' }
    }
    if (value.startsWith('wavy')) {
        return value.includes('heavy') || value.includes('dbl')
            ? { style: 'wavy', thickness: '0.14em' }
            : { style: 'wavy' }
    }
    return { style: 'solid' }
}

const buildRunStyle = (run: PptxRun): Record<string, string> => {
    const style: Record<string, string> = {
        fontSize: `${ptToCssPx(run.size_pt || DEFAULT_FONT_SIZE)}px`,
        fontWeight: run.bold ? '700' : '400',
        fontStyle: run.italic ? 'italic' : 'normal',
        color: run.color || '#000000',
        fontFamily: fontStack(run),
    }
    const decorations: string[] = []
    if (run.underline) decorations.push('underline')
    if (run.strike) decorations.push('line-through')
    if (decorations.length > 0) style.textDecoration = decorations.join(' ')
    if (run.underline && run.underline_style) {
        const deco = underlineDecoration(run.underline_style)
        style.textDecorationStyle = deco.style
        if (deco.thickness) style.textDecorationThickness = deco.thickness
    }
    if (typeof run.char_spacing_pt === 'number' && run.char_spacing_pt !== 0) {
        style.letterSpacing = `${ptToCssPx(run.char_spacing_pt)}px`
    }
    if (run.caps === 'all') style.textTransform = 'uppercase'
    else if (run.caps === 'small') style.textTransform = 'small-caps'
    if (run.highlight) style.backgroundColor = run.highlight
    if (typeof run.baseline === 'number' && run.baseline !== 0) {
        style.verticalAlign = `${run.baseline}em`
    }
    return style
}

const buildText = (body: PptxTextBody, w: number, h: number): RenderText => {
    const inset = body.inset ?? [91440, 45720, 91440, 45720]
    const justifyContent =
        body.anchor === 'middle' ? 'center' : body.anchor === 'bottom' ? 'flex-end' : 'flex-start'
    const frameStyle: Record<string, string> = {
        width: `${emuToCssPx(w)}px`,
        height: `${emuToCssPx(h)}px`,
        transform: `scale(${EMU_PER_CSS_PX})`,
        transformOrigin: '0 0',
    }
    const containerStyle: Record<string, string> = {
        padding: `${emuToCssPx(inset[1])}px ${emuToCssPx(inset[2])}px ${emuToCssPx(inset[3])}px ${emuToCssPx(inset[0])}px`,
        justifyContent,
        whiteSpace: body.wrap === false ? 'nowrap' : 'pre-wrap',
        fontSize: `${ptToCssPx(DEFAULT_FONT_SIZE)}px`,
    }
    if (body.vertical === 'vert270') {
        containerStyle.writingMode = 'sideways-lr'
    } else if (body.vertical) {
        containerStyle.writingMode = 'vertical-rl'
    }
    if (typeof body.rotation_deg === 'number' && body.rotation_deg !== 0) {
        containerStyle.transform = `rotate(${body.rotation_deg}deg)`
        containerStyle.transformOrigin = 'center center'
    }
    const paragraphs = (body.paragraphs ?? []).map(paragraph => {
        const runs = (paragraph.runs ?? []).map(run => ({
            text: run.text ?? '',
            style: buildRunStyle(run),
        }))
        const paragraphSizePt = paragraph.runs?.[0]?.size_pt || DEFAULT_FONT_SIZE
        const style: Record<string, string> = {
            // 行盒的 strut 字号必须与正文一致，否则会沿用容器默认 18pt 行高，
            // 导致 12pt 文本行距过大、文本框内文字被裁切。
            fontSize: `${ptToCssPx(paragraphSizePt)}px`,
            textAlign: alignToCss(paragraph.align),
            marginTop: `${ptToCssPx(paragraph.space_before_pt ?? 0)}px`,
            marginBottom: `${ptToCssPx(paragraph.space_after_pt ?? 0)}px`,
            marginLeft: `${emuToCssPx(paragraph.mar_l ?? 0)}px`,
            marginRight: '0px',
            textIndent: `${emuToCssPx(paragraph.indent ?? 0)}px`,
            lineHeight:
                typeof paragraph.line_spacing === 'number' && paragraph.line_spacing > 0
                    ? String(paragraph.line_spacing)
                    : '1.2',
        }
        const bulletStyle: Record<string, string> = {}
        if (paragraph.bullet_color) bulletStyle.color = paragraph.bullet_color
        if (typeof paragraph.bullet_size_pt === 'number' && paragraph.bullet_size_pt > 0) {
            bulletStyle.fontSize = `${ptToCssPx(paragraph.bullet_size_pt)}px`
        }
        if (paragraph.bullet_font) {
            bulletStyle.fontFamily = [
                quoteFont(paragraph.bullet_font),
                "'Microsoft YaHei'",
                "'PingFang SC'",
                "'Noto Sans CJK SC'",
                'sans-serif',
            ].join(', ')
        }
        const empty = runs.every(run => !run.text) && !paragraph.bullet
        return { style, bulletStyle, bullet: paragraph.bullet, runs, empty }
    })
    return { frameStyle, containerStyle, paragraphs }
}

const mergeStyles = (
    base?: Record<string, string>,
    extra?: Record<string, string>,
): Record<string, string> | undefined => {
    if (!base && !extra) return undefined
    const merged: Record<string, string> = { ...base }
    for (const [key, value] of Object.entries(extra ?? {})) {
        if (key === 'filter' && merged.filter) {
            merged.filter = `${merged.filter} ${value}`
        } else {
            merged[key] = value
        }
    }
    return merged
}

const buildBlipEffectStyle = (
    effects?: PptxBlipEffects,
): Record<string, string> | undefined => {
    if (!effects) return undefined
    const style: Record<string, string> = {}
    const filters: string[] = []
    if (typeof effects.alpha === 'number' && Number.isFinite(effects.alpha)) {
        const alpha = clamp01(effects.alpha)
        if (alpha < 0.999) style.opacity = String(alpha)
    }
    if (typeof effects.lum_bright === 'number' && effects.lum_bright !== 0) {
        filters.push(`brightness(${Math.max(0, 1 + effects.lum_bright).toFixed(3)})`)
    }
    if (typeof effects.lum_contrast === 'number' && effects.lum_contrast !== 0) {
        filters.push(`contrast(${Math.max(0, 1 + effects.lum_contrast).toFixed(3)})`)
    }
    if (effects.grayscale) {
        filters.push('grayscale(1)')
    }
    if (typeof effects.bi_level === 'number' && Number.isFinite(effects.bi_level)) {
        const threshold = clamp01(effects.bi_level)
        const gain = threshold > 0.001 ? Math.min(20, 0.5 / threshold) : 20
        filters.push('grayscale(1)', `brightness(${gain.toFixed(3)})`, 'contrast(100)')
    }
    if (filters.length > 0) style.filter = filters.join(' ')
    return Object.keys(style).length > 0 ? style : undefined
}

interface ImageFillOptions {
    crop?: PptxCrop
    stretch?: PptxStretch
    tile?: PptxTile
    effects?: PptxBlipEffects
    imageSize?: PptxImageSize
}

interface ImageLayout {
    image?: RenderImage
    patternPaint?: string
}

const buildImageLayout = (
    href: string,
    key: string,
    clipId: string,
    areaW: number,
    areaH: number,
    opts: ImageFillOptions,
    defs: RenderDefs,
    extraStyle?: Record<string, string>,
): ImageLayout => {
    const crop = {
        l: clamp01(opts.crop?.l ?? 0),
        t: clamp01(opts.crop?.t ?? 0),
        r: clamp01(opts.crop?.r ?? 0),
        b: clamp01(opts.crop?.b ?? 0),
    }
    const fracW = Math.max(0.01, 1 - crop.l - crop.r)
    const fracH = Math.max(0.01, 1 - crop.t - crop.b)
    const effectStyle = buildBlipEffectStyle(opts.effects)

    if (opts.tile) {
        const tile = opts.tile
        const sx = Number.isFinite(tile.sx) && tile.sx > 0 ? tile.sx : 1
        const sy = Number.isFinite(tile.sy) && tile.sy > 0 ? tile.sy : 1
        const pxW = opts.imageSize && opts.imageSize.w_px > 0 ? opts.imageSize.w_px : undefined
        const pxH = opts.imageSize && opts.imageSize.h_px > 0 ? opts.imageSize.h_px : undefined
        // 固有像素按 96 DPI 换算为 EMU；缺失时用形状尺寸近似。
        const baseW = pxW !== undefined ? pxW * EMU_PER_CSS_PX : areaW
        const baseH = pxH !== undefined ? pxH * EMU_PER_CSS_PX : areaH
        const tileW = Math.max(1, baseW * sx)
        const tileH = Math.max(1, baseH * sy)
        const imageW = tileW / fracW
        const imageH = tileH / fracH
        const align = (tile.algn || 'tl').trim()
        const alignX =
            align === 't' || align === 'ctr' || align === 'b'
                ? (areaW - tileW) / 2
                : align === 'tr' || align === 'r' || align === 'br'
                  ? areaW - tileW
                  : 0
        const alignY =
            align === 'l' || align === 'ctr' || align === 'r'
                ? (areaH - tileH) / 2
                : align === 'bl' || align === 'b' || align === 'br'
                  ? areaH - tileH
                  : 0
        const flip = (tile.flip || 'none').trim()
        const flipX = flip === 'x' || flip === 'xy'
        const flipY = flip === 'y' || flip === 'xy'
        const id = `pl-imgpat-${key}`
        const transform =
            flipX || flipY
                ? `translate(${flipX ? tileW : 0} ${flipY ? tileH : 0}) scale(${flipX ? -1 : 1} ${flipY ? -1 : 1})`
                : undefined
        defs.imagePatterns.push({
            id,
            href,
            x: alignX + (Number.isFinite(tile.tx) ? tile.tx : 0),
            y: alignY + (Number.isFinite(tile.ty) ? tile.ty : 0),
            tileW,
            tileH,
            imageX: -crop.l * imageW,
            imageY: -crop.t * imageH,
            imageW,
            imageH,
            transform,
            style: effectStyle,
        })
        return { patternPaint: `url(#${id})` }
    }

    const stretch = opts.stretch
    const l = clamp01(stretch?.l ?? 0)
    const t = clamp01(stretch?.t ?? 0)
    const r = clamp01(stretch?.r ?? 0)
    const b = clamp01(stretch?.b ?? 0)
    const targetW = Math.max(0.0001, (1 - l - r) * areaW)
    const targetH = Math.max(0.0001, (1 - t - b) * areaH)
    const imageW = targetW / fracW
    const imageH = targetH / fracH
    return {
        image: {
            href,
            x: l * areaW - crop.l * imageW,
            y: t * areaH - crop.t * imageH,
            w: imageW,
            h: imageH,
            clipId,
            style: mergeStyles(effectStyle, extraStyle),
        },
    }
}

const splitColorAlpha = (color: string): { color: string; opacity: number } => {
    const match =
        /^rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)(?:\s*,\s*([\d.]+))?\s*\)$/i.exec(color.trim())
    if (!match) return { color, opacity: 1 }
    const alpha = match[4] === undefined ? 1 : clamp01(Number(match[4]))
    return { color: `rgb(${match[1]}, ${match[2]}, ${match[3]})`, opacity: alpha }
}

const reflectionAnchor = (alignment: string, w: number, h: number): [number, number] => {
    switch ((alignment || 'bl').trim().toLowerCase()) {
        case 'tl':
            return [0, 0]
        case 't':
            return [w / 2, 0]
        case 'tr':
            return [w, 0]
        case 'l':
            return [0, h / 2]
        case 'ctr':
            return [w / 2, h / 2]
        case 'r':
            return [w, h / 2]
        case 'b':
            return [w / 2, h]
        case 'br':
            return [w, h]
        default:
            return [0, h]
    }
}

const buildReflection = (
    node: PptxNode,
    key: string,
    w: number,
    h: number,
    defs: RenderDefs,
): RenderReflection | undefined => {
    const reflection = node.reflection
    if (!reflection) return undefined
    const sx = Number.isFinite(reflection.scale_x) ? reflection.scale_x : 1
    const sy = Number.isFinite(reflection.scale_y) ? reflection.scale_y : -1
    const offsetX = Number.isFinite(reflection.offset_x_emu) ? reflection.offset_x_emu : 0
    const offsetY = Number.isFinite(reflection.offset_y_emu) ? reflection.offset_y_emu : 0
    const [ax, ay] = reflectionAnchor(reflection.alignment, w, h)
    const tx = ax + offsetX
    const ty = ay + offsetY
    const transform = `translate(${tx} ${ty}) scale(${sx} ${sy}) translate(${-ax} ${-ay})`
    const mapPoint = (x: number, y: number): [number, number] => [
        tx + (x - ax) * sx,
        ty + (y - ay) * sy,
    ]
    const corners = [
        mapPoint(0, 0),
        mapPoint(w, 0),
        mapPoint(w, h),
        mapPoint(0, h),
    ]
    const minX = Math.min(...corners.map(point => point[0]))
    const maxX = Math.max(...corners.map(point => point[0]))
    const minY = Math.min(...corners.map(point => point[1]))
    const maxY = Math.max(...corners.map(point => point[1]))
    const maskW = Math.max(1, maxX - minX)
    const maskH = Math.max(1, maxY - minY)

    const fadeRad = ((reflection.fade_dir_deg || 90) * Math.PI) / 180
    const dx = Math.cos(fadeRad)
    const dy = Math.sin(fadeRad)
    const gradientId = `${key}-reflgrad`
    const startPos = clamp01(reflection.start_pos)
    let endPos = clamp01(reflection.end_pos)
    if (endPos <= startPos) endPos = Math.min(1, startPos + 0.001)
    defs.gradients.push({
        id: gradientId,
        kind: 'linear',
        x1: 0.5 - 0.5 * dx,
        y1: 0.5 - 0.5 * dy,
        x2: 0.5 + 0.5 * dx,
        y2: 0.5 + 0.5 * dy,
        cx: 0.5,
        cy: 0.5,
        r: 0.5,
        stops: [
            {
                offset: `${startPos * 100}%`,
                color: `rgba(255, 255, 255, ${clamp01(reflection.start_opacity)})`,
            },
            {
                offset: `${endPos * 100}%`,
                color: `rgba(255, 255, 255, ${clamp01(reflection.end_opacity)})`,
            },
        ],
    })
    const maskId = `${key}-reflmask`
    defs.masks.push({
        id: maskId,
        x: minX,
        y: minY,
        w: maskW,
        h: maskH,
        fill: `url(#${gradientId})`,
    })
    const blur = reflection.blur_emu > 0 ? reflection.blur_emu / 2 : 0
    return {
        maskId,
        transform,
        style: blur > 0 ? { filter: `blur(${blur}px)` } : undefined,
    }
}

const buildRenderedNode = (
    node: PptxNode,
    index: number,
    currentSlideIndex: number,
    defs: RenderDefs,
    patternSize: number,
): RenderedNode => {
    const key = `s${currentSlideIndex}n${index}`
    const w = Math.max(0, node.w || 0)
    const h = Math.max(0, node.h || 0)
    const cx = (node.x || 0) + w / 2
    const cy = (node.y || 0) + h / 2
    const rotation = node.rotation || 0
    const scaleX = node.flip_h ? -1 : 1
    const scaleY = node.flip_v ? -1 : 1
    const transform = `translate(${cx} ${cy}) rotate(${rotation}) scale(${scaleX} ${scaleY}) translate(${-w / 2} ${-h / 2})`
    // 翻转只作用于形状几何；文本保持正向可读（取消翻转），与 PowerPoint 一致。
    const textTransform =
        scaleX !== 1 || scaleY !== 1
            ? `translate(${w / 2} ${h / 2}) scale(${scaleX} ${scaleY}) translate(${-w / 2} ${-h / 2})`
            : undefined

    let kind: RenderedNode['kind'] =
        node.type === 'picture' ? 'picture' : node.type === 'unsupported' ? 'unsupported' : 'shape'
    let path = typeof node.path === 'string' ? node.path : undefined
    if (!path && kind === 'shape' && w > 0 && h > 0) path = rectPath(w, h)

    let fillPaint = 'none'
    let fillImage: RenderImage | undefined
    if (node.fill) {
        if (node.fill.type === 'blip') {
            const href = fileUrl(node.fill.src)
            if (href) {
                const clipId = `${key}-fillclip`
                const layout = buildImageLayout(
                    href,
                    `${key}-fill`,
                    clipId,
                    w,
                    h,
                    {
                        crop: node.fill.crop,
                        stretch: node.fill.stretch,
                        tile: node.fill.tile,
                        effects: node.fill.effects,
                        imageSize: node.fill.image_size,
                    },
                    defs,
                )
                if (layout.image) {
                    defs.clips.push({ id: clipId, path: path ?? rectPath(w, h) })
                    fillImage = layout.image
                } else if (layout.patternPaint) {
                    fillPaint = layout.patternPaint
                }
            }
        } else {
            fillPaint = buildFillPaint(node.fill, key, defs, patternSize)
        }
    }

    const stroke = node.stroke ? buildStroke(node.stroke, `${key}-stroke`, defs) : undefined
    // 相邻同色形状共边时 SVG 抗锯齿会漏出背景细缝；给无描边的纯色形状加一圈同色细描边遮住接缝。
    const pathStroke =
        stroke ??
        (kind === 'shape' && !node.borders && node.fill?.type === 'solid'
            ? { color: node.fill.color || '#000000', width: 9525 }
            : undefined)
    // 发光以零偏移阴影近似（CSS drop-shadow 无扩散半径）；与阴影同时存在时按顺序串联。
    const filters: string[] = []
    if (node.soft_edge && node.soft_edge.radius_emu > 0) {
        filters.push(`blur(${node.soft_edge.radius_emu / 2}px)`)
    }
    if (node.glow) {
        filters.push(`drop-shadow(0 0 ${node.glow.radius_emu}px ${node.glow.color})`)
    }
    if (node.shadow) {
        filters.push(
            `drop-shadow(${node.shadow.offset_x_emu}px ${node.shadow.offset_y_emu}px ${node.shadow.blur_emu}px ${node.shadow.color})`,
        )
    }
    const shadowStyle = filters.length > 0 ? { filter: filters.join(' ') } : undefined
    let innerShadowFilter: string | undefined
    if (node.inner_shadow) {
        const filterId = `${key}-innershadow`
        const flood = splitColorAlpha(node.inner_shadow.color)
        defs.filters.push({
            id: filterId,
            color: flood.color,
            opacity: flood.opacity,
            dx: node.inner_shadow.offset_x_emu,
            dy: node.inner_shadow.offset_y_emu,
            blur: Math.max(0.01, node.inner_shadow.blur_emu / 2),
        })
        innerShadowFilter = filterId
    }
    let image: RenderImage | undefined
    let imageTile: RenderImageTile | undefined
    let label: string | undefined
    let labelSize: number | undefined
    let labelStroke: RenderStroke | undefined

    if (kind === 'picture') {
        const href = fileUrl(node.src)
        if (href) {
            const clipId = `${key}-picclip`
            const layout = buildImageLayout(
                href,
                `${key}-pic`,
                clipId,
                w,
                h,
                {
                    crop: node.crop,
                    stretch: node.stretch,
                    tile: node.tile,
                    effects: node.blip_effects,
                    imageSize: node.image_size,
                },
                defs,
            )
            if (layout.image) {
                defs.clips.push({ id: clipId, rect: { x: 0, y: 0, w, h } })
                image = layout.image
            } else if (layout.patternPaint) {
                imageTile = { paint: layout.patternPaint }
            }
        } else {
            kind = 'unsupported'
            label = node.label || 'image'
        }
    }
    const reflection =
        kind === 'unsupported'
            ? undefined
            : buildReflection(node, `${key}-refl`, w, h, defs)

    if (kind === 'unsupported') {
        label = label ?? node.label ?? 'graphic'
        const minSide = Math.max(Math.min(w, h), 1)
        labelSize = Math.max(76200, Math.min(minSide * 0.16, 508000))
        const dashUnit = Math.max(9525, Math.min(minSide * 0.01, 25400))
        labelStroke = {
            color: 'rgba(128, 136, 148, 0.75)',
            width: dashUnit,
            dasharray: `${dashUnit * 4} ${dashUnit * 3}`,
        }
    }

    return {
        key,
        kind,
        transform,
        path,
        fillPaint,
        fillImage,
        stroke,
        pathStroke,
        shadowStyle,
        borderLines: buildBorderLines(node.borders, w, h),
        image,
        imageTile,
        innerShadowFilter,
        reflection,
        strokeBox: kind === 'picture' ? stroke : undefined,
        text: node.text ? buildText(node.text, w, h) : undefined,
        textTransform,
        label,
        labelSize,
        labelStroke,
        w,
        h,
    }
}

const renderSlide = computed(() => {
    const defs: RenderDefs = {
        gradients: [],
        patterns: [],
        imagePatterns: [],
        clips: [],
        markers: [],
        masks: [],
        filters: [],
    }
    const width = slideWidth.value
    const height = slideHeight.value
    const patternSize = Math.max(12700, Math.min(width, height) / 160)

    let backgroundPaint = '#ffffff'
    let backgroundImage: RenderImage | undefined
    const activeSlide = slide.value
    if (activeSlide?.background) {
        const background = activeSlide.background
        if (background.type === 'blip') {
            const href = fileUrl(background.src)
            if (href) {
                const clipId = `pl-bgclip-${slideIndex.value}`
                const layout = buildImageLayout(
                    href,
                    `bg${slideIndex.value}`,
                    clipId,
                    width,
                    height,
                    {
                        crop: background.crop,
                        stretch: background.stretch,
                        tile: background.tile,
                        effects: background.effects,
                        imageSize: background.image_size,
                    },
                    defs,
                )
                if (layout.image) {
                    defs.clips.push({ id: clipId, rect: { x: 0, y: 0, w: width, h: height } })
                    backgroundImage = layout.image
                } else if (layout.patternPaint) {
                    backgroundPaint = layout.patternPaint
                }
            }
        } else {
            backgroundPaint = buildFillPaint(background, `bg${slideIndex.value}`, defs, patternSize)
        }
    }

    const nodes = (activeSlide?.nodes ?? []).map((node, index) =>
        buildRenderedNode(node, index, slideIndex.value, defs, patternSize),
    )
    return { defs, backgroundPaint, backgroundImage, nodes, width, height }
})

const labelText = (label?: string): string => {
    const raw = (label || 'graphic').trim()
    const key = `pptx.unsupported.${raw.toLowerCase()}`
    return te(key) ? t(key) : t('pptx.unsupported.graphic')
}

const emitState = () => {
    emit('state', { current: current.value, total: total.value, zoom: zoom.value })
}

const clampCurrent = () => {
    if (total.value <= 0) {
        current.value = 1
        return
    }
    current.value = Math.min(total.value, Math.max(1, current.value))
}

const goToSlide = (page: number) => {
    if (total.value <= 0) return
    const target = Number.isFinite(page) ? Math.round(page) : 1
    current.value = Math.min(total.value, Math.max(1, target))
}

const stepSlide = (delta: number) => {
    goToSlide(current.value + delta)
}

const zoomIn = () => {
    zoom.value = Math.min(ZOOM_MAX, Math.round((zoom.value + ZOOM_STEP) * 100) / 100)
}

const zoomOut = () => {
    zoom.value = Math.max(ZOOM_MIN, Math.round((zoom.value - ZOOM_STEP) * 100) / 100)
}

const fit = () => {
    zoom.value = 1
}

const measure = () => {
    const element = viewportRef.value
    if (!element) return
    const rect = element.getBoundingClientRect()
    if (rect.width > 0 && rect.height > 0) {
        viewportSize.value = { w: rect.width, h: rect.height }
    }
}

const onKeydown = (event: KeyboardEvent) => {
    if (event.defaultPrevented || event.altKey || event.ctrlKey || event.metaKey) return
    const target = event.target as HTMLElement | null
    const tag = target?.tagName
    if (tag === 'INPUT' || tag === 'TEXTAREA' || target?.isContentEditable) return
    if (event.key === 'ArrowLeft' || event.key === 'PageUp') {
        event.preventDefault()
        stepSlide(-1)
    } else if (event.key === 'ArrowRight' || event.key === 'PageDown') {
        event.preventDefault()
        stepSlide(1)
    } else if (event.key === 'Home') {
        event.preventDefault()
        goToSlide(1)
    } else if (event.key === 'End') {
        event.preventDefault()
        goToSlide(total.value)
    }
}

watch([current, zoom, total], emitState, { immediate: true })
watch(total, clampCurrent)
watch(
    () => props.deck,
    () => {
        current.value = 1
        zoom.value = 1
        clampCurrent()
        measure()
    },
)

let resizeObserver: ResizeObserver | null = null

onMounted(() => {
    measure()
    if (typeof ResizeObserver !== 'undefined' && viewportRef.value) {
        resizeObserver = new ResizeObserver(() => measure())
        resizeObserver.observe(viewportRef.value)
    }
    window.addEventListener('keydown', onKeydown)
})

onBeforeUnmount(() => {
    resizeObserver?.disconnect()
    resizeObserver = null
    window.removeEventListener('keydown', onKeydown)
})

defineExpose({
    goToSlide,
    stepSlide,
    zoomIn,
    zoomOut,
    fit,
    refit: measure,
})
</script>

<template>
    <div ref="viewportRef" class="pptx-viewer pv-scroll">
        <div class="pptx-stage">
            <div
                v-if="slide"
                class="pptx-slide-frame"
                :style="{ width: `${displayWidth}px`, height: `${displayHeight}px` }"
            >
                <svg
                    class="pptx-svg"
                    :viewBox="`0 0 ${renderSlide.width} ${renderSlide.height}`"
                    preserveAspectRatio="xMidYMid meet"
                    role="img"
                    :aria-label="t('pptx.slides')"
                >
                    <defs>
                        <template
                            v-for="gradient in renderSlide.defs.gradients"
                            :key="gradient.id"
                        >
                            <linearGradient
                                v-if="gradient.kind === 'linear'"
                                :id="gradient.id"
                                :x1="gradient.x1"
                                :y1="gradient.y1"
                                :x2="gradient.x2"
                                :y2="gradient.y2"
                            >
                                <stop
                                    v-for="(stop, stopIndex) in gradient.stops"
                                    :key="stopIndex"
                                    :offset="stop.offset"
                                    :stop-color="stop.color"
                                />
                            </linearGradient>
                            <radialGradient
                                v-else
                                :id="gradient.id"
                                :cx="gradient.cx"
                                :cy="gradient.cy"
                                :r="gradient.r"
                            >
                                <stop
                                    v-for="(stop, stopIndex) in gradient.stops"
                                    :key="stopIndex"
                                    :offset="stop.offset"
                                    :stop-color="stop.color"
                                />
                            </radialGradient>
                        </template>
                        <pattern
                            v-for="pattern in renderSlide.defs.patterns"
                            :key="pattern.id"
                            :id="pattern.id"
                            patternUnits="userSpaceOnUse"
                            :width="pattern.size"
                            :height="pattern.size"
                        >
                            <rect :width="pattern.size" :height="pattern.size" :fill="pattern.bg" />
                            <path
                                v-for="(shape, shapeIndex) in pattern.shapes"
                                :key="shapeIndex"
                                :d="shape.d"
                                :fill="
                                    shape.fill
                                        ? shape.fill === 'fg'
                                            ? pattern.fg
                                            : pattern.bg
                                        : 'none'
                                "
                                :stroke="
                                    shape.stroke
                                        ? shape.stroke === 'fg'
                                            ? pattern.fg
                                            : pattern.bg
                                        : undefined
                                "
                                :stroke-width="shape.stroke ? shape.strokeWidth : undefined"
                                stroke-linecap="square"
                            />
                        </pattern>
                        <pattern
                            v-for="imagePattern in renderSlide.defs.imagePatterns"
                            :key="imagePattern.id"
                            :id="imagePattern.id"
                            patternUnits="userSpaceOnUse"
                            :x="imagePattern.x"
                            :y="imagePattern.y"
                            :width="imagePattern.tileW"
                            :height="imagePattern.tileH"
                        >
                            <g :transform="imagePattern.transform">
                                <image
                                    :href="imagePattern.href"
                                    :x="imagePattern.imageX"
                                    :y="imagePattern.imageY"
                                    :width="imagePattern.imageW"
                                    :height="imagePattern.imageH"
                                    preserveAspectRatio="none"
                                    :style="imagePattern.style"
                                />
                            </g>
                        </pattern>
                        <clipPath
                            v-for="clip in renderSlide.defs.clips"
                            :key="clip.id"
                            :id="clip.id"
                        >
                            <path v-if="clip.path" :d="clip.path" />
                            <rect
                                v-else-if="clip.rect"
                                :x="clip.rect.x"
                                :y="clip.rect.y"
                                :width="clip.rect.w"
                                :height="clip.rect.h"
                            />
                        </clipPath>
                        <marker
                            v-for="marker in renderSlide.defs.markers"
                            :key="marker.id"
                            :id="marker.id"
                            markerUnits="strokeWidth"
                            :markerWidth="marker.markerWidth"
                            :markerHeight="marker.markerHeight"
                            :refX="marker.refX"
                            refY="5"
                            orient="auto-start-reverse"
                            viewBox="0 0 10 10"
                            preserveAspectRatio="none"
                        >
                            <path
                                v-if="marker.kind === 'triangle'"
                                d="M 0 0 L 10 5 L 0 10 Z"
                                :fill="marker.color"
                            />
                            <path
                                v-else-if="marker.kind === 'stealth'"
                                d="M 0 0 L 10 5 L 0 10 L 3.5 5 Z"
                                :fill="marker.color"
                            />
                            <path
                                v-else-if="marker.kind === 'diamond'"
                                d="M 0 5 L 5 0 L 10 5 L 5 10 Z"
                                :fill="marker.color"
                            />
                            <circle
                                v-else-if="marker.kind === 'oval'"
                                cx="5"
                                cy="5"
                                r="5"
                                :fill="marker.color"
                            />
                            <path
                                v-else
                                d="M 0 0 L 10 5 L 0 10"
                                fill="none"
                                :stroke="marker.color"
                                stroke-width="1.8"
                                stroke-linecap="round"
                                stroke-linejoin="round"
                            />
                        </marker>
                        <mask
                            v-for="mask in renderSlide.defs.masks"
                            :key="mask.id"
                            :id="mask.id"
                            maskUnits="userSpaceOnUse"
                            :x="mask.x"
                            :y="mask.y"
                            :width="mask.w"
                            :height="mask.h"
                        >
                            <rect
                                :x="mask.x"
                                :y="mask.y"
                                :width="mask.w"
                                :height="mask.h"
                                :fill="mask.fill"
                            />
                        </mask>
                        <filter
                            v-for="shadowFilter in renderSlide.defs.filters"
                            :key="shadowFilter.id"
                            :id="shadowFilter.id"
                            x="-20%"
                            y="-20%"
                            width="140%"
                            height="140%"
                        >
                            <feComponentTransfer in="SourceAlpha" result="inv">
                                <feFuncA type="table" tableValues="1 0" />
                            </feComponentTransfer>
                            <feOffset
                                in="inv"
                                :dx="shadowFilter.dx"
                                :dy="shadowFilter.dy"
                                result="off"
                            />
                            <feGaussianBlur
                                in="off"
                                :stdDeviation="shadowFilter.blur"
                                result="blur"
                            />
                            <feFlood
                                :flood-color="shadowFilter.color"
                                :flood-opacity="shadowFilter.opacity"
                                result="color"
                            />
                            <feComposite in="color" in2="blur" operator="in" result="shadow" />
                            <feComposite
                                in="shadow"
                                in2="SourceAlpha"
                                operator="in"
                                result="clipped"
                            />
                            <feMerge>
                                <feMergeNode in="SourceGraphic" />
                                <feMergeNode in="clipped" />
                            </feMerge>
                        </filter>
                    </defs>

                    <rect
                        x="0"
                        y="0"
                        :width="renderSlide.width"
                        :height="renderSlide.height"
                        fill="#ffffff"
                    />
                    <rect
                        v-if="!renderSlide.backgroundImage"
                        x="0"
                        y="0"
                        :width="renderSlide.width"
                        :height="renderSlide.height"
                        :fill="renderSlide.backgroundPaint"
                    />
                    <image
                        v-else
                        :href="renderSlide.backgroundImage.href"
                        :x="renderSlide.backgroundImage.x"
                        :y="renderSlide.backgroundImage.y"
                        :width="renderSlide.backgroundImage.w"
                        :height="renderSlide.backgroundImage.h"
                        preserveAspectRatio="none"
                        :clip-path="`url(#${renderSlide.backgroundImage.clipId})`"
                        :style="renderSlide.backgroundImage.style"
                    />

                    <g v-for="node in renderSlide.nodes" :key="node.key" :transform="node.transform">
                        <template v-if="node.kind === 'shape'">
                            <g
                                v-if="node.reflection"
                                :mask="`url(#${node.reflection.maskId})`"
                                :style="node.reflection.style"
                            >
                                <g :transform="node.reflection.transform">
                                    <image
                                        v-if="node.fillImage"
                                        :href="node.fillImage.href"
                                        :x="node.fillImage.x"
                                        :y="node.fillImage.y"
                                        :width="node.fillImage.w"
                                        :height="node.fillImage.h"
                                        preserveAspectRatio="none"
                                        :clip-path="`url(#${node.fillImage.clipId})`"
                                        :style="node.fillImage.style"
                                    />
                                    <path
                                        v-if="node.path"
                                        :d="node.path"
                                        :fill="node.fillImage ? 'none' : node.fillPaint"
                                        :stroke="node.pathStroke?.color"
                                        :stroke-width="node.pathStroke?.width"
                                        :stroke-dasharray="node.pathStroke?.dasharray"
                                        :stroke-linejoin="node.pathStroke?.join ?? 'round'"
                                        :stroke-linecap="node.pathStroke?.cap ?? 'round'"
                                        :stroke-miterlimit="node.pathStroke?.miterLimit"
                                    />
                                </g>
                            </g>
                            <image
                                v-if="node.fillImage"
                                :href="node.fillImage.href"
                                :x="node.fillImage.x"
                                :y="node.fillImage.y"
                                :width="node.fillImage.w"
                                :height="node.fillImage.h"
                                preserveAspectRatio="none"
                                :clip-path="`url(#${node.fillImage.clipId})`"
                                :style="node.fillImage.style"
                            />
                            <g v-if="node.path" :style="node.shadowStyle">
                                <path
                                    :d="node.path"
                                    :fill="node.fillImage ? 'none' : node.fillPaint"
                                    :stroke="node.pathStroke?.color"
                                    :stroke-width="node.pathStroke?.width"
                                    :stroke-dasharray="node.pathStroke?.dasharray"
                                    :stroke-linejoin="node.pathStroke?.join ?? 'round'"
                                    :stroke-linecap="node.pathStroke?.cap ?? 'round'"
                                    :stroke-miterlimit="node.pathStroke?.miterLimit"
                                    :marker-start="
                                        node.pathStroke?.markerStart
                                            ? `url(#${node.pathStroke.markerStart})`
                                            : undefined
                                    "
                                    :marker-end="
                                        node.pathStroke?.markerEnd
                                            ? `url(#${node.pathStroke.markerEnd})`
                                            : undefined
                                    "
                                    :filter="
                                        node.innerShadowFilter
                                            ? `url(#${node.innerShadowFilter})`
                                            : undefined
                                    "
                                />
                            </g>
                            <line
                                v-for="(line, lineIndex) in node.borderLines"
                                :key="lineIndex"
                                :x1="line.x1"
                                :y1="line.y1"
                                :x2="line.x2"
                                :y2="line.y2"
                                :stroke="line.stroke.color"
                                :stroke-width="line.stroke.width"
                                :stroke-dasharray="line.stroke.dasharray"
                                :stroke-linecap="line.stroke.cap ?? 'butt'"
                                :stroke-linejoin="line.stroke.join"
                                :stroke-miterlimit="line.stroke.miterLimit"
                            />
                        </template>

                        <template v-else-if="node.kind === 'picture'">
                            <g
                                v-if="node.reflection && (node.image || node.imageTile)"
                                :mask="`url(#${node.reflection.maskId})`"
                                :style="node.reflection.style"
                            >
                                <g :transform="node.reflection.transform">
                                    <g v-if="node.image" :style="node.image.style">
                                        <image
                                            :href="node.image.href"
                                            :x="node.image.x"
                                            :y="node.image.y"
                                            :width="node.image.w"
                                            :height="node.image.h"
                                            preserveAspectRatio="none"
                                            :clip-path="`url(#${node.image.clipId})`"
                                        />
                                    </g>
                                    <rect
                                        v-else-if="node.imageTile"
                                        x="0"
                                        y="0"
                                        :width="node.w"
                                        :height="node.h"
                                        :fill="node.imageTile.paint"
                                    />
                                </g>
                            </g>
                            <g v-if="node.image || node.imageTile" :style="node.shadowStyle">
                                <g v-if="node.image" :style="node.image.style">
                                    <image
                                        :href="node.image.href"
                                        :x="node.image.x"
                                        :y="node.image.y"
                                        :width="node.image.w"
                                        :height="node.image.h"
                                        preserveAspectRatio="none"
                                        :clip-path="`url(#${node.image.clipId})`"
                                        :filter="
                                            node.innerShadowFilter
                                                ? `url(#${node.innerShadowFilter})`
                                                : undefined
                                        "
                                    />
                                </g>
                                <rect
                                    v-else-if="node.imageTile"
                                    x="0"
                                    y="0"
                                    :width="node.w"
                                    :height="node.h"
                                    :fill="node.imageTile.paint"
                                    :style="node.imageTile.style"
                                />
                            </g>
                            <rect
                                v-if="node.strokeBox"
                                x="0"
                                y="0"
                                :width="node.w"
                                :height="node.h"
                                fill="none"
                                :stroke="node.strokeBox.color"
                                :stroke-width="node.strokeBox.width"
                                :stroke-dasharray="node.strokeBox.dasharray"
                                :stroke-linecap="node.strokeBox.cap"
                                :stroke-linejoin="node.strokeBox.join"
                                :stroke-miterlimit="node.strokeBox.miterLimit"
                                :marker-start="
                                    node.strokeBox.markerStart
                                        ? `url(#${node.strokeBox.markerStart})`
                                        : undefined
                                "
                                :marker-end="
                                    node.strokeBox.markerEnd
                                        ? `url(#${node.strokeBox.markerEnd})`
                                        : undefined
                                "
                            />
                        </template>

                        <template v-else>
                            <rect
                                x="0"
                                y="0"
                                :width="node.w"
                                :height="node.h"
                                fill="rgba(128, 136, 148, 0.06)"
                                :stroke="node.labelStroke?.color"
                                :stroke-width="node.labelStroke?.width"
                                :stroke-dasharray="node.labelStroke?.dasharray"
                            />
                            <text
                                :x="node.w / 2"
                                :y="node.h / 2"
                                text-anchor="middle"
                                dominant-baseline="central"
                                fill="rgba(96, 106, 120, 0.9)"
                                :font-size="node.labelSize"
                                font-family="'Microsoft YaHei', 'PingFang SC', 'Segoe UI', sans-serif"
                            >
                                {{ labelText(node.label) }}
                            </text>
                        </template>

                        <foreignObject
                            v-if="node.text"
                            x="0"
                            y="0"
                            :width="node.w"
                            :height="node.h"
                            :transform="node.textTransform"
                        >
                            <div
                                xmlns="http://www.w3.org/1999/xhtml"
                                class="pptx-text-frame"
                                :style="node.text.frameStyle"
                            >
                                <div class="pptx-text" :style="node.text.containerStyle">
                                    <div
                                        v-for="(paragraph, paragraphIndex) in node.text.paragraphs"
                                        :key="paragraphIndex"
                                        class="pptx-p"
                                        :style="paragraph.style"
                                    >
                                        <span v-if="paragraph.bullet" class="pptx-bullet"
                                            :style="paragraph.bulletStyle"
                                            >{{ paragraph.bullet }}
                                        </span>
                                        <template
                                            v-for="(run, runIndex) in paragraph.runs"
                                            :key="runIndex"
                                        >
                                            <span :style="run.style">{{ run.text }}</span>
                                        </template>
                                        <br v-if="paragraph.empty" />
                                    </div>
                                </div>
                            </div>
                        </foreignObject>
                    </g>
                </svg>
            </div>
        </div>
    </div>
</template>

<style scoped lang="scss">
.pptx-viewer {
    position: relative;
    width: 100%;
    height: 100%;
    overflow: auto;
    display: flex;
    background: var(--color-bg);
}

.pptx-stage {
    margin: auto;
    padding: 24px;
    flex: none;
    display: flex;
    align-items: center;
    justify-content: center;
}

.pptx-slide-frame {
    flex: none;
    background: #ffffff;
    box-shadow: 0 2px 16px rgba(0, 0, 0, 0.18);
    overflow: hidden;
}

.pptx-svg {
    display: block;
    width: 100%;
    height: 100%;
}

.pptx-text {
    width: 100%;
    height: 100%;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    overflow-wrap: break-word;
    line-height: 1.2;
    color: #000000;
    font-family: 'Microsoft YaHei', 'PingFang SC', sans-serif;
}

.pptx-p {
    margin: 0;
    min-height: 1em;
}

.pptx-bullet {
    white-space: pre;
}
</style>
