<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { convertFileSrc } from '@tauri-apps/api/core'
import PptxSlideCanvas from './pptx-slide.vue'
import type { PptxDeck, PptxSlide, PptxState } from './pptx-types'

defineOptions({
    name: 'PptxViewer',
})

const props = defineProps<{
    deck: PptxDeck
}>()

const emit = defineEmits<{
    (e: 'state', value: PptxState): void
}>()

const ZOOM_MIN = 0.5
const ZOOM_MAX = 4
const ZOOM_STEP = 0.1
/** 需与样式 .pptx-stage 的 padding 保持一致 */
const STAGE_PAD = 24
/** 预加载图片缓存上限：只保留近期翻页用到的解码结果，避免大文档常驻内存 */
const MAX_PRELOAD_IMAGES = 32
/** 相邻页的预挂载延迟，让当前页先画出来再占用主线程 */
const PRELOAD_DELAY = 120

const current = ref(1)
const zoom = ref(1)
const viewportRef = ref<HTMLDivElement>()
const viewportSize = ref({ w: 960, h: 600 })

const total = computed(() => props.deck.slides.length)
const slideIndex = computed(() =>
    Math.min(Math.max(current.value - 1, 0), Math.max(total.value - 1, 0)),
)
const slides = computed(() => props.deck.slides)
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

/* ---------- 相邻页预渲染 ----------
   每页现在是独立子组件（pptx-slide.vue），外层只维护「当前页 ±1」的挂载窗口：
   - 切页时若目标页已在窗口里，只切换显示层，不重建 SVG DOM、不重新解码图片；
   - 新进入窗口的相邻页延迟到当前页画完后的空闲时段再挂载，避免抢同一帧；
   - 图片路径额外用 Image() 预热，进一步降低首次翻到该页时的加载耗时。 */
const mountedSlides = ref<number[]>([])
const preloadImages = new Map<string, HTMLImageElement>()
let preloadHandle: number | null = null
let preloadIsIdle = false

const targetSlides = (idx: number): number[] => {
    const indices = [idx]
    if (idx > 0) indices.push(idx - 1)
    if (idx + 1 < total.value) indices.push(idx + 1)
    return indices.sort((a, b) => a - b)
}

const syncMountedImmediate = (idx: number) => {
    if (total.value <= 0) {
        mountedSlides.value = []
        return
    }
    const keep = mountedSlides.value.filter(
        i => i >= 0 && i < total.value && Math.abs(i - idx) <= 1,
    )
    if (!keep.includes(idx)) keep.push(idx)
    keep.sort((a, b) => a - b)
    mountedSlides.value = keep
}

const collectSlideImages = (slide: PptxSlide): string[] => {
    const paths: string[] = []
    const add = (path?: string) => {
        if (path && !paths.includes(path)) paths.push(path)
    }
    if (slide.background?.type === 'blip') add(slide.background.src)
    for (const node of slide.nodes) {
        if (node.fill?.type === 'blip') add(node.fill.src)
        if (node.type === 'picture') add(node.src)
    }
    return paths
}

const clearPreloadImages = () => {
    for (const img of preloadImages.values()) img.removeAttribute('src')
    preloadImages.clear()
}

const preloadSlideImages = (slide: PptxSlide | undefined) => {
    if (!slide) return
    for (const path of collectSlideImages(slide)) {
        const url = fileUrl(path)
        if (!url || preloadImages.has(url)) continue
        const img = new Image()
        img.decoding = 'async'
        img.src = url
        if (typeof img.decode === 'function') void img.decode().catch(() => {})
        preloadImages.set(url, img)
        while (preloadImages.size > MAX_PRELOAD_IMAGES) {
            const oldest = preloadImages.keys().next().value
            if (oldest === undefined) break
            const stale = preloadImages.get(oldest)
            if (stale) stale.removeAttribute('src')
            preloadImages.delete(oldest)
        }
    }
}

const cancelScheduledPreload = () => {
    if (preloadHandle === null) return
    if (preloadIsIdle && typeof window.cancelIdleCallback === 'function') {
        window.cancelIdleCallback(preloadHandle)
    } else {
        window.clearTimeout(preloadHandle)
    }
    preloadHandle = null
}

const schedulePreload = () => {
    cancelScheduledPreload()
    const run = () => {
        preloadHandle = null
        if (total.value <= 0) return
        mountedSlides.value = targetSlides(slideIndex.value)
    }
    if (typeof window.requestIdleCallback === 'function') {
        preloadIsIdle = true
        preloadHandle = window.requestIdleCallback(run, { timeout: PRELOAD_DELAY + 180 })
    } else {
        preloadIsIdle = false
        preloadHandle = window.setTimeout(run, PRELOAD_DELAY)
    }
}

const refreshMounted = () => {
    const idx = slideIndex.value
    syncMountedImmediate(idx)
    if (total.value > 0) {
        for (const i of targetSlides(idx)) {
            if (i !== idx) preloadSlideImages(slides.value[i])
        }
    }
    schedulePreload()
}

/** 挂载窗口中的有效页快照，供模板 v-for 使用 */
const renderedSlides = computed(() => {
    const list: { idx: number; slide: PptxSlide }[] = []
    for (const idx of mountedSlides.value) {
        if (idx < 0 || idx >= total.value) continue
        const slide = slides.value[idx]
        if (slide) list.push({ idx, slide })
    }
    return list
})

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
    if (rect.width <= 0 || rect.height <= 0) return
    const w = Math.round(rect.width)
    const h = Math.round(rect.height)
    // 忽略亚像素级的尺寸抖动：滚动条出现/消失会让 ResizeObserver 反复回调，
    // 每次都重算 displayWidth/Height 会让所有页面层跟着重新布局与光栅化
    if (Math.abs(w - viewportSize.value.w) < 1 && Math.abs(h - viewportSize.value.h) < 1) return
    viewportSize.value = { w, h }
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
watch([slideIndex, total], refreshMounted, { immediate: true })
watch(
    () => props.deck,
    () => {
        current.value = 1
        zoom.value = 1
        clampCurrent()
        measure()
        clearPreloadImages()
        refreshMounted()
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
    cancelScheduledPreload()
    clearPreloadImages()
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
        <div v-if="renderedSlides.length" class="pptx-stage">
            <div
                class="pptx-slide-stack"
                :style="{ width: `${displayWidth}px`, height: `${displayHeight}px` }"
            >
                <div
                    v-for="item in renderedSlides"
                    :key="item.idx"
                    class="pptx-slide-layer"
                    :class="{ 'is-active': item.idx === slideIndex }"
                    :aria-hidden="item.idx === slideIndex ? undefined : 'true'"
                >
                    <PptxSlideCanvas
                        :slide="item.slide"
                        :slide-index="item.idx"
                        :slide-width="slideWidth"
                        :slide-height="slideHeight"
                        :display-width="displayWidth"
                        :display-height="displayHeight"
                    />
                </div>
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
    /* 幻灯片四周的舞台底交给窗口底（开启 Mica 时为材质）；幻灯片本身不透明 */
    background: var(--color-window-bg);
}

.pptx-stage {
    margin: auto;
    padding: 24px;
    flex: none;
    display: flex;
    align-items: center;
    justify-content: center;
}

.pptx-slide-stack {
    position: relative;
    flex: none;
}

/* 非当前页保持挂载但不参与绘制；visibility 隐藏不会跳过布局阶段，
   提前把相邻页的几何、图片与 DOM 准备好，切页时只需要切换这一层。
   不要用 opacity: 0 隐藏：它会多建一个透明合成层，动画时白付合成开销。 */
.pptx-slide-layer {
    position: absolute;
    inset: 0;
    visibility: hidden;
    pointer-events: none;
    contain: layout paint style;

    &.is-active {
        z-index: 1;
        visibility: visible;
        pointer-events: auto;
        /* 把当前页提升为独立合成层并缓存栅格结果：
           工具栏按钮 hover 等 UI 动画在同一帧触发时，
           不会被迫把整张包含 foreignObject / filter 的 SVG 重新绘制一遍 */
        transform: translateZ(0);
        will-change: transform;
    }
}
</style>
