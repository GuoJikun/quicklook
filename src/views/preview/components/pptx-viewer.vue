<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { convertFileSrc } from '@tauri-apps/api/core'
import type {
    PptxDeck,
    PptxFill,
    PptxNode,
    PptxParagraph,
    PptxRun,
    PptxState,
    PptxStroke,
    PptxTextBody,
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
    x1: number
    y1: number
    x2: number
    y2: number
    stops: { offset: string; color: string }[]
}

interface PatternDef {
    id: string
    fg: string
    bg: string
    size: number
    strokeWidth: number
}

interface ClipDef {
    id: string
    path?: string
    rect?: { x: number; y: number; w: number; h: number }
}

interface RenderDefs {
    gradients: GradientDef[]
    patterns: PatternDef[]
    clips: ClipDef[]
}

interface RenderImage {
    href: string
    x: number
    y: number
    w: number
    h: number
    clipId: string
}

interface RenderStroke {
    color: string
    width: number
    dasharray?: string
}

interface RenderRun {
    text: string
    style: Record<string, string>
}

interface RenderParagraph {
    style: Record<string, string>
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
    image?: RenderImage
    strokeBox?: RenderStroke
    text?: RenderText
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
                x1: 0.5 - dx,
                y1: 0.5 - dy,
                x2: 0.5 + dx,
                y2: 0.5 + dy,
                stops: stops.map(stop => ({
                    offset: `${clamp01(stop.pos) * 100}%`,
                    color: stop.color || '#000000',
                })),
            })
            return `url(#${id})`
        }
        case 'pattern': {
            const id = `pl-pat-${key}`
            defs.patterns.push({
                id,
                fg: fill.fg_color || '#000000',
                bg: fill.bg_color || '#ffffff',
                size: patternSize,
                strokeWidth: Math.max(patternSize * 0.1, 1),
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

const buildStroke = (stroke: PptxStroke): RenderStroke => {
    const width = Math.max(1, stroke.width_emu || 9525)
    const dash = stroke.dash?.trim()
    let dasharray: string | undefined
    if (dash && dash !== 'solid' && dash !== 'none') {
        const factors = DASH_FACTORS[dash] ?? [4, 3]
        dasharray = factors.map(factor => (factor * width).toFixed(0)).join(' ')
    }
    return { color: stroke.color || '#000000', width, dasharray }
}

const quoteFont = (name: string) => `'${name.replace(/\\/g, '\\\\').replace(/'/g, "\\'")}'`

const fontStack = (run: PptxRun): string => {
    const fonts: string[] = []
    const add = (name?: string) => {
        const trimmed = (name ?? '').trim()
        if (trimmed && !fonts.includes(trimmed)) fonts.push(trimmed)
    }
    add(run.font_family)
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
    const paragraphs = (body.paragraphs ?? []).map(paragraph => {
        const style: Record<string, string> = {
            textAlign: alignToCss(paragraph.align),
            marginTop: `${ptToCssPx(paragraph.space_before_pt ?? 0)}px`,
            marginBottom: `${ptToCssPx(paragraph.space_after_pt ?? 0)}px`,
            marginLeft: `${emuToCssPx(paragraph.mar_l ?? 0)}px`,
            marginRight: '0px',
            textIndent: `${emuToCssPx(paragraph.indent ?? 0)}px`,
            lineHeight:
                typeof paragraph.line_spacing === 'number' && paragraph.line_spacing > 0
                    ? String(paragraph.line_spacing)
                    : '1.15',
        }
        const runs = (paragraph.runs ?? []).map(run => ({
            text: run.text ?? '',
            style: buildRunStyle(run),
        }))
        const empty = runs.every(run => !run.text) && !paragraph.bullet
        return { style, bullet: paragraph.bullet, runs, empty }
    })
    return { frameStyle, containerStyle, paragraphs }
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
                defs.clips.push({ id: clipId, path: path ?? rectPath(w, h) })
                fillImage = { href, x: 0, y: 0, w, h, clipId }
            }
        } else {
            fillPaint = buildFillPaint(node.fill, key, defs, patternSize)
        }
    }

    const stroke = node.stroke ? buildStroke(node.stroke) : undefined
    let image: RenderImage | undefined
    let label: string | undefined
    let labelSize: number | undefined
    let labelStroke: RenderStroke | undefined

    if (kind === 'picture') {
        const href = fileUrl(node.src)
        if (href) {
            const clipId = `${key}-picclip`
            defs.clips.push({ id: clipId, rect: { x: 0, y: 0, w, h } })
            const crop = node.crop ?? { l: 0, t: 0, r: 0, b: 0 }
            const fracW = Math.max(0.01, 1 - clamp01(crop.l) - clamp01(crop.r))
            const fracH = Math.max(0.01, 1 - clamp01(crop.t) - clamp01(crop.b))
            const imageW = w / fracW
            const imageH = h / fracH
            image = {
                href,
                x: -clamp01(crop.l) * imageW,
                y: -clamp01(crop.t) * imageH,
                w: imageW,
                h: imageH,
                clipId,
            }
        } else {
            kind = 'unsupported'
            label = node.label || 'image'
        }
    }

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
        image,
        strokeBox: kind === 'picture' ? stroke : undefined,
        text: node.text ? buildText(node.text, w, h) : undefined,
        label,
        labelSize,
        labelStroke,
        w,
        h,
    }
}

const renderSlide = computed(() => {
    const defs: RenderDefs = { gradients: [], patterns: [], clips: [] }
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
                defs.clips.push({ id: clipId, rect: { x: 0, y: 0, w: width, h: height } })
                backgroundImage = { href, x: 0, y: 0, w: width, h: height, clipId }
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
                        <linearGradient
                            v-for="gradient in renderSlide.defs.gradients"
                            :key="gradient.id"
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
                                :d="`M 0 ${pattern.size} L ${pattern.size} 0`"
                                :stroke="pattern.fg"
                                :stroke-width="pattern.strokeWidth"
                            />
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
                        x="0"
                        y="0"
                        :width="renderSlide.width"
                        :height="renderSlide.height"
                        preserveAspectRatio="none"
                        :clip-path="`url(#${renderSlide.backgroundImage.clipId})`"
                    />

                    <g v-for="node in renderSlide.nodes" :key="node.key" :transform="node.transform">
                        <template v-if="node.kind === 'shape'">
                            <image
                                v-if="node.fillImage"
                                :href="node.fillImage.href"
                                :x="node.fillImage.x"
                                :y="node.fillImage.y"
                                :width="node.fillImage.w"
                                :height="node.fillImage.h"
                                preserveAspectRatio="none"
                                :clip-path="`url(#${node.fillImage.clipId})`"
                            />
                            <path
                                v-if="node.path"
                                :d="node.path"
                                :fill="node.fillImage ? 'none' : node.fillPaint"
                                :stroke="node.stroke?.color"
                                :stroke-width="node.stroke?.width"
                                :stroke-dasharray="node.stroke?.dasharray"
                                stroke-linejoin="round"
                                stroke-linecap="round"
                            />
                        </template>

                        <template v-else-if="node.kind === 'picture'">
                            <image
                                v-if="node.image"
                                :href="node.image.href"
                                :x="node.image.x"
                                :y="node.image.y"
                                :width="node.image.w"
                                :height="node.image.h"
                                preserveAspectRatio="none"
                                :clip-path="`url(#${node.image.clipId})`"
                            />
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
    line-height: 1.15;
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
