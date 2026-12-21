#!/usr/bin/env node
/**
 * 根据根目录 formats.json 生成 README「支持预览的格式」表格。
 *
 * 用法：
 *   node scripts/update-readme-formats.mjs           # 写回 README.md
 *   node scripts/update-readme-formats.mjs --check   # 仅校验，不一致时退出码 1
 */
import { readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..')
const FORMATS_PATH = join(ROOT, 'formats.json')
const README_PATH = join(ROOT, 'README.md')

/** formats.json 分组 key → README 表格中的显示名 */
const LABELS = {
    markdown: 'Markdown',
    image: '图片',
    video: '视频',
    audio: '音频',
    doc: '文档',
    code: '代码',
    font: '字体',
    archive: '压缩包',
    book: '电子书',
    model: '3D 模型',
}

const START = '<!-- formats:start -->'
const END = '<!-- formats:end -->'

const formats = JSON.parse(readFileSync(FORMATS_PATH, 'utf-8'))
const readme = readFileSync(README_PATH, 'utf-8')
const eol = readme.includes('\r\n') ? '\r\n' : '\n'

const rows = formats.groups.map((group) => {
    const label = LABELS[group.key]
    if (!label) {
        throw new Error(`formats.json 分组 "${group.key}" 缺少 README 显示名`)
    }
    const exts = group.exts.map(ext => `\`${ext}\``).join(' ')
    return `| ${label} | ${group.exts.length} | ${exts} |`
})

const block = [
    START,
    '| 类型 | 数量 | 扩展名 |',
    '| --- | ---: | --- |',
    ...rows,
    END,
].join(eol)

const startIndex = readme.indexOf(START)
const endIndex = readme.indexOf(END)
if (startIndex === -1 || endIndex === -1 || endIndex < startIndex) {
    throw new Error(`README.md 缺少 ${START} / ${END} 标记`)
}

const nextReadme = readme.slice(0, startIndex) + block + readme.slice(endIndex + END.length)

if (process.argv.includes('--check')) {
    if (nextReadme !== readme) {
        console.error('README.md 的格式表与 formats.json 不一致，请运行 `pnpm formats:update`')
        process.exit(1)
    }
    console.log('README.md 格式表与 formats.json 一致')
} else if (nextReadme === readme) {
    console.log('README.md 格式表已是最新')
} else {
    writeFileSync(README_PATH, nextReadme, 'utf-8')
    console.log('已更新 README.md 格式表')
}
