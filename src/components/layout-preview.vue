<script setup lang="ts">
import Header from './header.vue'
import type { FileInfo } from '@/utils/typescript'

interface Props {
    file?: FileInfo
    loading?: boolean
    /** 沉浸模式：隐藏标题行与命令栏，仅保留内容区，用于图片全屏等场景 */
    immersive?: boolean
    /** 加载失败等场景下命令栏已无可用操作，整条隐藏而不是留一条空栏 */
    hideToolbar?: boolean
}

const props = defineProps<Props>()
</script>

<template>
    <div class="preview">
        <Header v-if="!props.immersive" :file="props.file" />

        <!-- 命令栏：仅当视图提供了工具栏内容时才占位，无操作的类型不留空条 -->
        <div v-if="!props.immersive && !props.hideToolbar && $slots.toolbar" class="preview-toolbar">
            <slot name="toolbar"></slot>
        </div>

        <div class="preview-body" v-loading="props.loading">
            <slot></slot>
        </div>
    </div>
</template>

<style scoped lang="scss">
/* 三层结构：标题行 32 → 命令栏 44 → 内容 1fr（两层高度都取 --layout-*-h）。
   三层都不额外铺实色底：窗口底色（开启 Mica 时即材质本身）贯穿整窗透上来。
   需要承载内容的元素（文档纸张、PPT 画布、字体样张卡片、模型舞台）各自保留
   不透明表面；只做容器/排版的页面直接浮在材质上，与设置页、更新窗口一致。
   视觉衔接靠留白与控件本身的圆角。 */
.preview {
    width: 100vw;
    height: 100vh;
    overflow: hidden;
    position: relative;
    display: flex;
    flex-direction: column;
    background-color: var(--color-window-bg);

    &-toolbar {
        position: relative;
        z-index: 2;
        flex: none;
        height: var(--layout-toolbar-h);
        display: flex;
        align-items: center;
        gap: 2px;
        padding: 0 10px;
        /* 命令栏高度固定，任何一处折行都会顶破容器并溢出到内容区 */
        overflow: hidden;
        white-space: nowrap;
        /* 独立合成层：命令栏按钮的 hover/active 过渡只重绘按钮区域，
           不牵连下方内容区（尤其是 PPTX 这类很重的 SVG 页面） */
        transform: translateZ(0);
    }

    /* 标题行同理，与内容区双层隔离 */
    :deep(.layout-header) {
        position: relative;
        z-index: 2;
        transform: translateZ(0);
    }

    &-body {
        flex: 1;
        min-height: 0;
        position: relative;
        z-index: 0;
        isolation: isolate;
        display: flex;
        justify-content: center;
        align-items: center;
        overflow: hidden;
        /* 内容区也交给窗口底：开启 Mica 时材质贯穿整窗，关闭时仍是不透明的 --color-bg */
        background-color: var(--color-window-bg);

        /* loading 蒙版跟随主题，避免暗色下闪一片浅灰 */
        :deep(.el-loading-mask) {
            background-color: color-mix(in srgb, var(--color-bg) 72%, transparent);
        }
    }
}
</style>
