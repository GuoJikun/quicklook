<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import {
    ArrowRotateClockwise16Regular,
    ChevronLeft16Regular,
    ChevronRight16Regular,
    List16Regular,
    ZoomIn16Regular,
    ZoomOut16Regular,
} from '@vicons/fluent'
import LayoutPreview from '@/components/layout-preview.vue'
import { useRoute } from 'vue-router'
import type { Store } from '@tauri-apps/plugin-store'
import type { FileInfo } from '@/utils/typescript'
import { invoke } from '@tauri-apps/api/core'
import { readFile } from '@tauri-apps/plugin-fs'
import { getConfigStore } from '@/utils/store'
// 命令栏控件、目录抽屉与错态的样式独立成文件，便于与 Markdown 预览对齐同一套规格
import './pdf-doc.scss'
import './pptx-doc.scss'

import Excel from '@/components/document/excel.vue'
import PdfViewer from './components/pdf-viewer.vue'
import PptxViewer from './components/pptx-viewer.vue'
import type { PdfOutlineItem, PdfState } from './components/pdf-types'
import type { PptxDeck, PptxState } from './components/pptx-types'
import { renderAsync } from 'docx-preview'

const route = useRoute()
const { t } = useI18n()

defineOptions({
    name: 'DocumentSupport',
})

interface Sheet {
    name: string
    rows: string[][]
}

enum DocType {
    Excel = 'Excel',
    Docx = 'Docx',
    Pdf = 'Pdf',
    Pptx = 'Pptx',
}

interface Docs {
    Excel?: Array<Sheet>
    Docx?: string
    Pptx?: PptxDeck
}

interface FlatTocItem {
    title: string
    page: number
    level: number
}

const STORE_TOC = 'previewPdfTocOpen'
/** 窄于此宽度时抽屉会明显压住页面，跳转后自动收起 */
const DRAWER_AUTO_CLOSE_W = 900

const loading = ref(true)
const fileInfo = ref<FileInfo>()
const content = ref<Docs[keyof Docs]>()
const type = ref<DocType>()

const docsRef = ref<HTMLElement>()
const docsStyleRef = ref<HTMLElement>()

const pdfRef = ref<InstanceType<typeof PdfViewer>>()
const pdfState = ref<PdfState>({ current: 1, total: 0, zoom: 1 })
const outline = ref<PdfOutlineItem[]>([])
const tocOpen = ref(false)
const pdfError = ref('')
/** 变更即重建画布，用于「重试」 */
const pdfKey = ref(0)
const pageDraft = ref('1')
const pageFocused = ref(false)

const pptxRef = ref<InstanceType<typeof PptxViewer>>()
const pptxDeck = ref<PptxDeck>()
const pptxState = ref<PptxState>({ current: 1, total: 0, zoom: 1 })
const slidesOpen = ref(false)
const notesOpen = ref(false)
const warningsOpen = ref(false)
const pptxPageDraft = ref('1')
const pptxPageFocused = ref(false)
const docError = ref('')

let store: Store | null = null

const isPdf = computed(() => type.value === DocType.Pdf)
const isPptx = computed(() => type.value === DocType.Pptx)
const pdfPath = computed(() => (fileInfo.value?.path as string) ?? '')
const zoomPct = computed(() => Math.round(pdfState.value.zoom * 100))
const pptxZoomPct = computed(() => Math.round(pptxState.value.zoom * 100))
const pptxSlides = computed(() => pptxDeck.value?.slides ?? [])
const pptxWarnings = computed(() => pptxDeck.value?.warnings ?? [])
const currentPptxHidden = computed(
    () => pptxSlides.value[pptxState.value.current - 1]?.hidden === true,
)
const pptxNotes = computed(() => {
    const slide = pptxSlides.value[pptxState.value.current - 1]
    return slide?.notes ?? ''
})
const pptxTitles = computed(() =>
    pptxSlides.value.map((slide, index) => {
        for (const node of slide.nodes) {
            if (!node.text) continue
            for (const paragraph of node.text.paragraphs) {
                const text = paragraph.runs
                    .map(run => run.text)
                    .join('')
                    .replace(/\s+/g, ' ')
                    .trim()
                if (text) return text.slice(0, 80)
            }
        }
        return t('pptx.slideLabel', { n: index + 1 })
    }),
)
const showToolbar = computed(() => {
    if (isPdf.value) return !pdfError.value
    if (isPptx.value) return !docError.value && pptxSlides.value.length > 0
    return false
})

/** 后端 outline 是树，抽屉用扁平行 + level 缩进，避免再引入 el-tree */
const flatOutline = computed<FlatTocItem[]>(() => {
    const list: FlatTocItem[] = []
    const walk = (items: PdfOutlineItem[], level: number) => {
        for (const item of items) {
            list.push({ title: item.title, page: item.page, level })
            if (item.items?.length) walk(item.items, level + 1)
        }
    }
    walk(outline.value, 1)
    return list
})

/** 当前节 = 最后一个页码不超过当前页的条目 */
const activeTocIndex = computed(() => {
    let index = -1
    flatOutline.value.forEach((item, i) => {
        if (item.page >= 1 && item.page <= pdfState.value.current) index = i
    })
    return index
})

const persist = async (key: string, value: unknown) => {
    const target = store
    if (!target) return
    try {
        await target.set(key, value)
        await target.save()
    } catch (e) {
        console.warn('persist pdf preference failed:', e)
    }
}

const onPdfState = (value: PdfState) => {
    pdfState.value = value
    if (!pageFocused.value) pageDraft.value = String(value.current || 1)
}

const onOutline = (items: PdfOutlineItem[]) => {
    outline.value = items
}

const onPdfError = (message: string) => {
    pdfError.value = message || t('preview.loadFailed')
}

const retryPdf = () => {
    pdfError.value = ''
    pdfKey.value += 1
}

const toggleToc = () => {
    tocOpen.value = !tocOpen.value
    void persist(STORE_TOC, tocOpen.value)
}

const closeToc = () => {
    if (!tocOpen.value) return
    tocOpen.value = false
    void persist(STORE_TOC, false)
}

const stepPage = (delta: number) => {
    pdfRef.value?.goToPage(pdfState.value.current + delta)
}

/** 页码框失焦/回车时提交；非法输入回落到当前页 */
const commitPage = () => {
    pageFocused.value = false
    const target = Number(pageDraft.value)
    if (Number.isFinite(target)) pdfRef.value?.goToPage(target)
    pageDraft.value = String(pdfState.value.current)
}

const jumpToOutline = (item: FlatTocItem) => {
    if (item.page < 1) return
    pdfRef.value?.goToPage(item.page)
    // 抽屉是覆盖式的，窄窗口下压住页面左缘，跳转后直接收起
    if (tocOpen.value && window.innerWidth < DRAWER_AUTO_CLOSE_W) closeToc()
}

const onPptxState = (value: PptxState) => {
    pptxState.value = value
    if (!pptxPageFocused.value) pptxPageDraft.value = String(value.current || 1)
}

const stepPptxPage = (delta: number) => {
    pptxRef.value?.stepSlide(delta)
}

const commitPptxPage = () => {
    pptxPageFocused.value = false
    const target = Number(pptxPageDraft.value)
    if (Number.isFinite(target)) pptxRef.value?.goToSlide(target)
    pptxPageDraft.value = String(pptxState.value.current)
}

const toggleSlides = () => {
    slidesOpen.value = !slidesOpen.value
}

const closeSlides = () => {
    slidesOpen.value = false
}

const toggleNotes = () => {
    notesOpen.value = !notesOpen.value
}

const closeNotes = () => {
    notesOpen.value = false
}

const jumpToPptxSlide = (index: number) => {
    pptxRef.value?.goToSlide(index + 1)
    if (slidesOpen.value && window.innerWidth < DRAWER_AUTO_CLOSE_W) closeSlides()
}

const retryDoc = () => {
    docError.value = ''
    void load()
}

const onKeydown = (event: KeyboardEvent) => {
    if (event.key !== 'Escape') return
    // 预览窗口的 Esc 会关闭窗口，抽屉打开时先拦下这一次
    if (tocOpen.value) {
        event.stopPropagation()
        closeToc()
        return
    }
    if (slidesOpen.value) {
        event.stopPropagation()
        closeSlides()
        return
    }
    if (notesOpen.value) {
        event.stopPropagation()
        closeNotes()
        return
    }
    if (warningsOpen.value) {
        event.stopPropagation()
        warningsOpen.value = false
    }
}

const getDocxContent = async (path: string) => {
    const buffer = await readFile(path)
    const docs = await renderAsync(buffer, docsRef.value as HTMLElement, docsStyleRef.value)

    return docs as string
}

const restorePreferences = async () => {
    try {
        store = await getConfigStore()
        const toc = await store.get<boolean>(STORE_TOC)
        if (typeof toc === 'boolean') tocOpen.value = toc
    } catch (e) {
        // 读取失败只影响记忆项，不应挡住预览
        console.warn('read pdf preference failed:', e)
    }
}

const load = async () => {
    loading.value = true
    docError.value = ''
    pptxDeck.value = undefined
    slidesOpen.value = false
    notesOpen.value = false
    warningsOpen.value = false
    fileInfo.value = route?.query as unknown as FileInfo

    // PDF 直接走 PdfViewer 组件
    if (fileInfo.value.extension === 'pdf') {
        type.value = DocType.Pdf
        pdfError.value = ''
        pdfState.value = { current: 1, total: 0, zoom: 1 }
        outline.value = []
        pageDraft.value = '1'
        loading.value = false
        return
    }

    type.value = undefined
    try {
        const val = fileInfo.value.path as string
        const docs: Docs = await invoke('document', { path: val, mode: fileInfo.value.extension })
        if (docs.Excel) {
            type.value = DocType.Excel
            content.value = docs.Excel as Array<Sheet>
        } else if (docs.Docx) {
            type.value = DocType.Docx
            content.value = await getDocxContent(docs.Docx as string)
        } else if (docs.Pptx) {
            type.value = DocType.Pptx
            pptxDeck.value = docs.Pptx
            content.value = ''
            pptxState.value = { current: 1, total: docs.Pptx.slides.length, zoom: 1 }
            pptxPageDraft.value = '1'
        }
    } catch (e) {
        docError.value = e instanceof Error ? e.message : String(e)
    } finally {
        loading.value = false
    }
}

onMounted(async () => {
    window.addEventListener('keydown', onKeydown, true)
    void restorePreferences()
    await load()
})

onBeforeUnmount(() => {
    window.removeEventListener('keydown', onKeydown, true)
})

// 抽屉开合改变画布可用宽度：外层已按 flex 重排，这里让画布重算一次适应宽度
watch(tocOpen, () => {
    void nextTick().then(() => pdfRef.value?.refit())
})

watch([slidesOpen, notesOpen], () => {
    void nextTick().then(() => pptxRef.value?.refit())
})

// 同一窗口内换文件时路由 query 变化，组件不会重建
watch(
    () => route.query.path,
    path => {
        if (typeof path === 'string' && path !== fileInfo.value?.path) void load()
    },
)
</script>

<template>
    <LayoutPreview :file="fileInfo" :loading="loading" :hide-toolbar="!showToolbar">
        <template #toolbar>
            <template v-if="isPdf">
                <!-- 顺序与 Markdown 预览对齐：左区依次为「目录 │ 视图方式 │ 缩放」，右区只放页码状态 -->
                <button
                    class="pv-tb-btn is-text"
                    type="button"
                    :aria-pressed="tocOpen"
                    :title="t('pdf.toc')"
                    @click="toggleToc"
                >
                    <el-icon><List16Regular /></el-icon>
                    {{ t('pdf.toc') }}
                </button>

                <i class="pv-tb-sep"></i>

                <button class="pv-tb-btn is-text" type="button" @click="pdfRef?.fitWidth()">
                    {{ t('pdf.fitWidth') }}
                </button>
                <button class="pv-tb-btn" type="button" :title="t('pdf.rotate')" @click="pdfRef?.rotate()">
                    <ArrowRotateClockwise16Regular />
                </button>

                <i class="pv-tb-sep"></i>

                <button
                    class="pv-tb-btn"
                    type="button"
                    :title="t('pdf.zoomOut')"
                    :disabled="zoomPct <= 10"
                    @click="pdfRef?.zoomOut()"
                >
                    <ZoomOut16Regular />
                </button>
                <span class="pv-tb-num">{{ zoomPct }}%</span>
                <button
                    class="pv-tb-btn"
                    type="button"
                    :title="t('pdf.zoomIn')"
                    :disabled="zoomPct >= 500"
                    @click="pdfRef?.zoomIn()"
                >
                    <ZoomIn16Regular />
                </button>

                <div class="pv-tb-grow"></div>

                <button
                    class="pv-tb-btn"
                    type="button"
                    :title="t('pdf.prevPage')"
                    :disabled="pdfState.current <= 1"
                    @click="stepPage(-1)"
                >
                    <ChevronLeft16Regular />
                </button>
                <span class="pdf-tb-page">
                    <input
                        v-model="pageDraft"
                        class="pdf-tb-page-input"
                        inputmode="numeric"
                        :aria-label="t('pdf.goToPage')"
                        @focus="pageFocused = true"
                        @blur="commitPage"
                        @keydown.enter.prevent="commitPage"
                    />
                </span>
                <span class="pv-tb-info pdf-tb-total">/ {{ pdfState.total || '—' }}</span>
                <button
                    class="pv-tb-btn"
                    type="button"
                    :title="t('pdf.nextPage')"
                    :disabled="pdfState.total > 0 && pdfState.current >= pdfState.total"
                    @click="stepPage(1)"
                >
                    <ChevronRight16Regular />
                </button>
            </template>

            <template v-else-if="isPptx">
                <button
                    class="pv-tb-btn is-text"
                    type="button"
                    :aria-pressed="slidesOpen"
                    :title="t('pptx.slides')"
                    @click="toggleSlides"
                >
                    <el-icon><List16Regular /></el-icon>
                    {{ t('pptx.slides') }}
                </button>
                <button
                    class="pv-tb-btn is-text"
                    type="button"
                    :aria-pressed="notesOpen"
                    :title="t('pptx.notes')"
                    @click="toggleNotes"
                >
                    {{ t('pptx.notes') }}
                </button>

                <button
                    v-if="pptxWarnings.length"
                    class="pv-tb-btn is-text"
                    type="button"
                    :aria-pressed="warningsOpen"
                    :title="t('pptx.warnings')"
                    @click="warningsOpen = !warningsOpen"
                >
                    {{ t('pptx.warnings') }}
                    <span class="pptx-tb-count">{{ pptxWarnings.length }}</span>
                </button>

                <i class="pv-tb-sep"></i>

                <button
                    class="pv-tb-btn is-text"
                    type="button"
                    :title="t('pptx.fit')"
                    @click="pptxRef?.fit()"
                >
                    {{ t('pptx.fit') }}
                </button>

                <i class="pv-tb-sep"></i>

                <button
                    class="pv-tb-btn"
                    type="button"
                    :title="t('pptx.zoomOut')"
                    :disabled="pptxZoomPct <= 50"
                    @click="pptxRef?.zoomOut()"
                >
                    <ZoomOut16Regular />
                </button>
                <span class="pv-tb-num">{{ pptxZoomPct }}%</span>
                <button
                    class="pv-tb-btn"
                    type="button"
                    :title="t('pptx.zoomIn')"
                    :disabled="pptxZoomPct >= 400"
                    @click="pptxRef?.zoomIn()"
                >
                    <ZoomIn16Regular />
                </button>

                <div class="pv-tb-grow"></div>

                <button
                    class="pv-tb-btn"
                    type="button"
                    :title="t('pptx.prevSlide')"
                    :disabled="pptxState.current <= 1"
                    @click="stepPptxPage(-1)"
                >
                    <ChevronLeft16Regular />
                </button>
                <span class="pptx-tb-page">
                    <input
                        v-model="pptxPageDraft"
                        class="pptx-tb-page-input"
                        inputmode="numeric"
                        :aria-label="t('pptx.goToSlide')"
                        @focus="pptxPageFocused = true"
                        @blur="commitPptxPage"
                        @keydown.enter.prevent="commitPptxPage"
                    />
                </span>
                <span class="pv-tb-info pptx-tb-total">/ {{ pptxState.total || '—' }}</span>
                <span v-if="currentPptxHidden" class="pptx-tb-flag" :title="t('pptx.hiddenSlide')">
                    {{ t('pptx.hiddenSlide') }}
                </span>
                <button
                    class="pv-tb-btn"
                    type="button"
                    :title="t('pptx.nextSlide')"
                    :disabled="pptxState.total > 0 && pptxState.current >= pptxState.total"
                    @click="stepPptxPage(1)"
                >
                    <ChevronRight16Regular />
                </button>
            </template>
        </template>

        <div class="text-support" :class="{ 'is-pdf': isPdf, 'is-pptx': isPptx }">
            <div
                class="text-support-inner"
                :class="{ 'is-pdf': isPdf, 'is-pptx': isPptx }"
                v-loading="!isPdf && loading"
            >
                <template v-if="isPdf">
                    <div v-if="pdfError" class="pdf-state">
                        <p class="pdf-state-title">{{ t('preview.loadFailed') }}</p>
                        <p class="pdf-state-detail">{{ pdfError }}</p>
                        <button class="pdf-state-btn" type="button" @click="retryPdf">{{ t('preview.retry') }}</button>
                    </div>
                    <template v-else>
                        <nav v-if="tocOpen" class="pdf-toc pv-scroll">
                            <p v-if="flatOutline.length === 0" class="pdf-toc-empty">{{ t('pdf.tocEmpty') }}</p>
                            <template v-else>
                                <a
                                    v-for="(item, index) in flatOutline"
                                    :key="`${index}-${item.page}`"
                                    class="pdf-toc-item"
                                    :class="[`is-lv${Math.min(item.level, 3)}`, { 'is-active': index === activeTocIndex }]"
                                    href="#"
                                    :title="item.title"
                                    @click.prevent="jumpToOutline(item)"
                                >
                                    {{ item.title }}
                                </a>
                            </template>
                        </nav>

                        <PdfViewer
                            ref="pdfRef"
                            :key="pdfKey"
                            :path="pdfPath"
                            class="text-support-pdf"
                            @state="onPdfState"
                            @outline="onOutline"
                            @error="onPdfError"
                        />
                    </template>
                </template>

                <div v-else-if="docError" class="pptx-state">
                    <p class="pptx-state-title">{{ t('preview.loadFailed') }}</p>
                    <p class="pptx-state-detail">{{ docError }}</p>
                    <button class="pptx-state-btn" type="button" @click="retryDoc">
                        {{ t('preview.retry') }}
                    </button>
                </div>
                <template v-else-if="isPptx">
                    <div v-if="pptxSlides.length === 0" class="pptx-state">
                        <p class="pptx-state-detail">{{ t('pptx.noSlides') }}</p>
                    </div>
                    <div v-else class="pptx-layout">
                        <nav v-if="slidesOpen" class="pptx-toc pv-scroll">
                            <a
                                v-for="(title, index) in pptxTitles"
                                :key="index"
                                class="pptx-toc-item"
                                :class="{
                                    'is-active': index + 1 === pptxState.current,
                                    'is-hidden': pptxSlides[index]?.hidden,
                                }"
                                href="#"
                                :title="title"
                                @click.prevent="jumpToPptxSlide(index)"
                            >
                                <span class="pptx-toc-num">{{ index + 1 }}</span>
                                <span class="pptx-toc-text">{{ title }}</span>
                                <span
                                    v-if="pptxSlides[index]?.hidden"
                                    class="pptx-toc-tag"
                                >
                                    {{ t('pptx.hiddenSlide') }}
                                </span>
                            </a>
                        </nav>

                        <PptxViewer
                            v-if="pptxDeck"
                            ref="pptxRef"
                            :deck="pptxDeck"
                            class="pptx-canvas"
                            @state="onPptxState"
                        />
                        <aside v-if="notesOpen" class="pptx-notes pv-scroll">
                            <p v-if="!pptxNotes" class="pptx-notes-empty">
                                {{ t('pptx.noNotes') }}
                            </p>
                            <div v-else class="pptx-notes-text">{{ pptxNotes }}</div>
                        </aside>
                        <section
                            v-if="warningsOpen && pptxWarnings.length"
                            class="pptx-warnings"
                            :aria-label="t('pptx.warnings')"
                        >
                            <header class="pptx-warnings-head">
                                <span>{{
                                    t('pptx.warningsTitle', { count: pptxWarnings.length })
                                }}</span>
                                <button
                                    class="pptx-warnings-close"
                                    type="button"
                                    :aria-label="t('header.close')"
                                    :title="t('header.close')"
                                    @click="warningsOpen = false"
                                >
                                    ×
                                </button>
                            </header>
                            <ul class="pptx-warnings-list pv-scroll">
                                <li v-for="(warning, warnIndex) in pptxWarnings" :key="warnIndex">
                                    {{ warning }}
                                </li>
                            </ul>
                        </section>
                    </div>
                </template>
                <Excel v-else-if="type === DocType.Excel" :data="content as Array<Sheet>" />
                <div v-else-if="type === DocType.Docx">
                    <div ref="docsRef"></div>
                    <div class="docx-style" ref="docsStyleRef"></div>
                </div>
                <div v-else-if="!loading">{{ t('preview.notSupportedShort') }}</div>
            </div>
        </div>
    </LayoutPreview>
</template>

<style scoped lang="scss">
.text-support {
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;

    &-inner {
        position: relative;
        width: 100%;
        height: 100%;
        overflow: auto;
        padding: 0;
        font-size: var(--font-sm);
        font-family: 'Microsoft YaHei', 'PingFang SC', 'Helvetica Neue', 'Helvetica', 'Arial', sans-serif;
    }

    /* PDF / PPTX 自带滚动容器，外层不能再滚，否则出现双滚动条；
       抽屉与画布并排，抽屉开合即改变画布宽度，适应宽度随之重算 */
    &-inner.is-pdf,
    &-inner.is-pptx {
        display: flex;
        overflow: hidden;
    }

    &-pdf {
        flex: 1;
        min-width: 0;
        height: 100%;
    }
}
</style>
