import MarkdownIt from 'markdown-it'
import type { MarkdownIt as MarkdownItInstance } from 'markdown-it'
import Shiki from '@shikijs/markdown-it'
import markdownItAbbr from 'markdown-it-abbr'
import markdownItDeflist from 'markdown-it-deflist'
import { full as markdownItEmoji } from 'markdown-it-emoji'
import markdownItIns from 'markdown-it-ins'
import markdownItTaskLists from 'markdown-it-task-lists'
import markdownItAnchor from 'markdown-it-anchor'
import markdownItKatex from 'markdown-it-katex'
import markdownItTableOfContents from 'markdown-it-table-of-contents'

import containerPlugin from './plugins/container'
import { preWrapperPlugin } from './plugins/preWrapper'

const createMd = async (): Promise<MarkdownItInstance> => {
    const md = new MarkdownIt()

    const highlight = await Shiki({
        themes: {
            light: 'github-light',
            dark: 'github-dark',
        },
        defaultColor: 'light-dark()',
    })

    md.use(markdownItAbbr)
    md.use(markdownItDeflist)
    md.use(markdownItEmoji)
    md.use(markdownItIns)
    md.use(markdownItTaskLists)
    // 目录由预览侧栏与 [[toc]] 承担，这里只给标题写入 id 供锚点跳转，不插入可见锚点符号。
    md.use(markdownItAnchor, { tabIndex: false })
    containerPlugin(md)
    preWrapperPlugin(md, { codeCopyButtonTitle: '复制', hasSingleTheme: true })
    md.use(markdownItKatex)

    md.use(markdownItTableOfContents)

    md.use(highlight)
    return md
}

export default createMd
export { createMd }
