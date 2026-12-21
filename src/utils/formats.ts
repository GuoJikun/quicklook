import { invoke } from '@tauri-apps/api/core'

export interface FormatGroup {
    key: string
    type: string
    exts: string[]
    convert?: string[]
}

let formatsPromise: Promise<FormatGroup[]> | null = null

/** 读取受支持的格式分组（与 Rust 侧共用 formats.json，同一窗口内缓存） */
export function getFormats(): Promise<FormatGroup[]> {
    formatsPromise ??= invoke<FormatGroup[]>('get_formats').catch((error) => {
        formatsPromise = null
        throw error
    })
    return formatsPromise
}

/** 判断图片扩展名是否需要后端转码（PSD / HEIC / JXL 等） */
export async function needsImageConversion(ext: string): Promise<boolean> {
    const groups = await getFormats()
    const image = groups.find(group => group.key === 'image')
    return image?.convert?.includes(ext) ?? false
}
