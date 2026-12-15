/**
 * 窗口材质（Windows 11 Mica）的共享状态。
 *
 * 真正的开关在 Rust 侧：DWM 的材质属性只有原生代码改得动。前端只负责两件事 ——
 * 把状态映射成 `html.mica` 类，让页面把窗口底色让给材质（见 var.css）；
 * 以及在某个窗口切换材质后，其余窗口跟着改。
 *
 * 与 theme 一样是模块级单例：每个窗口各有独立 webview，`html` 上的类只能由
 * 自己写入，因此由 main.ts 在挂载前调用 initMica()，保证首帧就是正确底色。
 */
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { ref, watch } from 'vue'
import { useTheme } from './theme'

interface MicaState {
    supported: boolean
    enabled: boolean
}

/** 系统是否支持 Mica（Windows 11 22H2+） */
const supported = ref(false)
/** 实际生效的开关：系统不支持时恒为 false */
const enabled = ref(false)

const { isDark } = useTheme()

function paint(value: boolean) {
    document.documentElement.classList.toggle('mica', value)
}

/**
 * 把当前明暗上报给 Rust。
 *
 * 材质的亮版 / 暗版由 DWM 按 `DWMWA_USE_IMMERSIVE_DARK_MODE` 决定，而主题存在
 * webview 的 localStorage 里，Rust 读不到 —— 不报的话，应用切暗色后材质仍是亮底，
 * 整块窗口发白。Rust 侧会落一份到 store，供之后新建的窗口开窗即用。
 */
function reportDark(dark: boolean) {
    void invoke('set_window_dark', { dark }).catch(error => {
        console.warn('上报窗口明暗失败', error)
    })
}

/** 挂载前调用：先拿到状态再画第一帧，避免开窗闪一下纯色底 */
export async function initMica() {
    try {
        const state = await invoke<MicaState>('mica_state')
        supported.value = state.supported
        enabled.value = state.enabled
    } catch (error) {
        console.warn('读取窗口材质状态失败', error)
    }
    paint(enabled.value)
    // 窗口创建时用的是 store 里的旧值（首次启动则按系统主题），这里用真实偏好校正
    reportDark(isDark.value)
}

/** 订阅其他窗口的切换 */
export async function listenMicaChange() {
    await listen<boolean>('mica-changed', event => {
        enabled.value = event.payload
        paint(enabled.value)
    })
}

async function setMica(value: boolean) {
    // 写入 store、改 DWM 属性、广播都由 Rust 完成；本窗口的状态经 mica-changed
    // 回流，避免同一次切换在这里和事件回调里各写一遍
    await invoke('set_mica', { enabled: value })
}

export function useMica() {
    return { supported, enabled, setMica }
}

// 主题一变就通知 Rust 换材质的亮/暗版本。模块级 watch：各窗口都执行，
// 但 Rust 侧对重复上报做了去重，只有真正变化的那一次会落盘并重套窗口。
watch(isDark, reportDark)
