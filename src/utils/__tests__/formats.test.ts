import { beforeEach, describe, expect, it, vi } from 'vitest'

const mockedInvoke = vi.fn<(...args: unknown[]) => Promise<unknown>>()

vi.mock('@tauri-apps/api/core', () => ({
    invoke: (...args: unknown[]) => mockedInvoke(...args),
}))

const groups = [
    { key: 'image', type: 'Image', exts: ['png', 'psd'], convert: ['psd'] },
    { key: 'doc', type: 'Doc', exts: ['pdf'] },
]

/** 重置模块以清空模块级缓存，确保每个用例从干净的 formatsPromise 开始 */
async function loadFormats() {
    vi.resetModules()
    return import('../formats')
}

describe('formats', () => {
    beforeEach(() => {
        mockedInvoke.mockReset()
    })

    it('getFormats 只请求一次并缓存结果', async () => {
        mockedInvoke.mockResolvedValueOnce(groups)
        const { getFormats } = await loadFormats()

        await expect(getFormats()).resolves.toEqual(groups)
        await expect(getFormats()).resolves.toEqual(groups)
        expect(mockedInvoke).toHaveBeenCalledTimes(1)
        expect(mockedInvoke).toHaveBeenCalledWith('get_formats')
    })

    it('请求失败后不缓存失败结果，下次会重试', async () => {
        mockedInvoke.mockRejectedValueOnce(new Error('boom')).mockResolvedValueOnce(groups)
        const { getFormats } = await loadFormats()

        await expect(getFormats()).rejects.toThrow('boom')
        await expect(getFormats()).resolves.toEqual(groups)
        expect(mockedInvoke).toHaveBeenCalledTimes(2)
    })

    it('needsImageConversion 仅对 image 组的 convert 列表返回 true', async () => {
        mockedInvoke.mockResolvedValue(groups)
        const { needsImageConversion } = await loadFormats()

        await expect(needsImageConversion('psd')).resolves.toBe(true)
        await expect(needsImageConversion('png')).resolves.toBe(false)
        await expect(needsImageConversion('pdf')).resolves.toBe(false)
    })
})
