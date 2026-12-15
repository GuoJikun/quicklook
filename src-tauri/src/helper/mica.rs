//! Windows 11 Mica 材质（DWM 系统背景）。
//!
//! Mica 不是 CSS 能画出来的底色，而是 DWM 在窗口**背后**合成的材质。它有三个前提：
//!
//! 1. 窗口本身必须是透明的 —— 由 tao 的 `transparent` 完成：它打开 blur-behind，
//!    并把 WebView2 的默认底色设成 alpha=0，页面才有机会「漏」出背后的合成结果；
//! 2. 通过 `DWMWA_SYSTEMBACKDROP_TYPE` 告诉 DWM 用哪种材质；
//! 3. 通过 `DWMWA_USE_IMMERSIVE_DARK_MODE` 指定材质用亮版还是暗版。
//!
//! 第 3 条最容易被漏掉：材质默认跟随**系统**主题。应用自己切暗色（或本就不跟随系统）时，
//! 按钮与卡片都暗了，底色却还是亮的，整块窗口像蒙了层白纱。明暗还必须排在材质之前设，
//! 否则 DWM 先按系统主题合成一帧，随后再改会看到明显的闪变。
//!
//! 第 1 步只能在创建窗口时决定（窗口样式不能事后改），所以构建窗口时统一按
//! `window_transparent()` 开透明；运行期能改的是材质类型与明暗 —— 关闭材质时页面
//! 自己会画不透明底色（见 `html.mica`），观感与普通窗口一致。
//!
//! **不要调用 `DwmExtendFrameIntoClientArea`。** 那是 Windows 10 时代把标题栏玻璃
//! 延伸到客户区的技巧，和系统背景（systembackdrop）不是一回事：把 `MARGINS` 全设成
//! -1 会把整个客户区登记成窗口 frame，DWM 于是改用系统窗口底色去填它 —— 亮色主题下
//! 是一片纯白，暗色主题下仍是同一片白（frame 区域不吃 backdrop，只吃系统色）。
//! 表现出来就是「亮色下材质像是对的，一开暗色整块发白」。Win11 的材质只需要
//! 「窗口透明 + 两个 DWM 属性」，官方 `window-vibrancy` 的 `apply_mica` 也只做这两步。

use std::sync::OnceLock;

use tauri::{AppHandle, Manager, Runtime, WebviewWindow};
use tauri_plugin_store::StoreExt;
use windows::{
    Win32::{
        Foundation::HWND,
        Graphics::Dwm::{
            DWMSBT_MAINWINDOW, DWMSBT_NONE, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE,
            DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE,
            DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DWMWINDOWATTRIBUTE,
            DwmSetWindowAttribute,
        },
        System::Registry::{
            HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
            RegGetValueW,
        },
    },
    core::{BOOL, PCWSTR},
};

/// `config.data` 中保存开关的键
pub const STORE_KEY: &str = "useMica";

/// `config.data` 中保存「材质当前应为暗色」的键。
///
/// 应用主题可以独立于系统主题（跟随系统 / 强制亮 / 强制暗），而 Rust 侧读不到
/// webview 里的主题存储，只能由前端在初始化与切换主题时上报，落在这里给
/// 之后新建的窗口用 —— 否则每次开窗都得等前端挂载完才纠正，会先闪一下亮材质。
const DARK_KEY: &str = "windowDark";

/// `DWMSBT_MAINWINDOW` 从 Windows 11 22H2（build 22621）开始支持。
/// 更早的系统不认这个属性，调用会直接返回错误，所以先挡住。
const MIN_BUILD: u32 = 22621;

/// 当前系统是否支持 Mica。注册表只在首次调用时读一次。
pub fn is_supported() -> bool {
    static SUPPORTED: OnceLock<bool> = OnceLock::new();
    *SUPPORTED.get_or_init(|| windows_build().is_some_and(|build| build >= MIN_BUILD))
}

/// 系统的深浅色设置（设置 → 个性化 → 颜色）。
///
/// 只用来给新建窗口一个初值：应用主题可能与系统不同，前端挂载后会立刻用真实偏好
/// 校正；但先按系统来，「跟随系统」这个默认档的第一帧就是对的。
pub fn system_dark() -> bool {
    read_dword(
        HKEY_CURRENT_USER,
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize",
        "AppsUseLightTheme",
    ) == Some(0)
}

/// 创建窗口时是否开透明窗口。
///
/// 只有支持 Mica 的系统才需要透明：旧系统上透明窗口换不来任何材质，
/// 只会白白多一层合成，出问题还难排查。
pub fn window_transparent() -> bool {
    is_supported()
}

/// 用户开关（未写入过时默认开启：Mica 是本应用的窗口默认材质）
pub fn stored_enabled<R: Runtime>(app: &AppHandle<R>) -> bool {
    if !is_supported() {
        return false;
    }
    app.store(crate::i18n::CONFIG_STORE)
        .ok()
        .and_then(|store| store.get(STORE_KEY))
        .and_then(|value| value.as_bool())
        .unwrap_or(true)
}

/// 材质该用暗版还是亮版。
///
/// 优先用前端上报过的值；首次启动还没上报时退回系统主题 —— 这样开窗的第一帧
/// 就不会与「跟随系统」这个默认档冲突。
pub fn stored_dark<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.store(crate::i18n::CONFIG_STORE)
        .ok()
        .and_then(|store| store.get(DARK_KEY))
        .and_then(|value| value.as_bool())
        .unwrap_or_else(system_dark)
}

/// 前端上报当前明暗：写入 store 后立刻重套所有窗口。
///
/// 切换主题时每个窗口都会上报一次（各自 webview 都收到 storage 事件）。
/// 「值没变就跳过」只对**落盘**成立，对**套用**不成立：tao 在 `WM_THEMECHANGED`
/// 里会按**系统**主题重设 `DWMWA_USE_IMMERSIVE_DARK_MODE`，把应用自己的选择盖掉。
/// 一旦盖掉，前端下次上报的值恰好与 store 里相同 —— 若此时直接返回，材质就永远
/// 停在系统主题那一版上（系统亮、应用暗时表现为整块窗口发白），重启也救不回来。
/// 所以这里无论如何都重套一遍，DWM 设成相同的值不会引起可见变化。
pub fn save_dark<R: Runtime>(app: &AppHandle<R>, dark: bool) -> Result<(), String> {
    let store = app
        .store(crate::i18n::CONFIG_STORE)
        .map_err(|e| format!("打开配置失败: {e}"))?;

    if store.get(DARK_KEY).and_then(|value| value.as_bool()) != Some(dark) {
        store.set(DARK_KEY, serde_json::Value::Bool(dark));
        store.save().map_err(|e| format!("保存窗口明暗失败: {e}"))?;
    }

    apply_to_all(app, stored_enabled(app), dark);
    Ok(())
}

/// 按当前设置把材质套到单个窗口上。失败只记日志：材质是装饰，
/// 不该让它把开窗流程拖崩。
///
/// **必须在窗口显示之前调用。** 清 WebView2 底色会触发一次整窗重绘
/// （tao 的 `set_background_color` 里是 `InvalidateRect` + `UpdateWindow`），
/// 窗口已经露脸时做就会看到闪白。
pub fn apply<R: Runtime>(window: &WebviewWindow<R>, enabled: bool, dark: bool) {
    if !is_supported() {
        return;
    }
    let hwnd = match window.hwnd() {
        Ok(hwnd) => hwnd,
        Err(e) => {
            log::warn!("获取窗口句柄失败，跳过 Mica（{}）: {e}", window.label());
            return;
        },
    };
    if let Err(e) = apply_to_hwnd(hwnd, enabled, dark) {
        log::warn!("应用 Mica 失败（{}）: {e}", window.label());
    }

    // 窗口透明只管住了外层合成，WebView2 自己还会在客户区铺一层**不透明的白**
    // （`DefaultBackgroundColor`）。不清掉它，DWM 画在窗口背后的材质永远被这层白
    // 压在下面 —— 表现就是「卡片确实是半透明的，可底下是纯白」。
    // 透明窗口时 wry 创建 webview 会顺带设一次，但那是创建期的事；这里显式再设，
    // 让开关材质、重建窗口两条路都有确定的底色。
    let _ = window.set_background_color(if enabled {
        Some(tauri::window::Color(0, 0, 0, 0))
    } else {
        // 关掉材质时恢复不透明：窗口本身仍是 transparent 建的，
        // 万一页面哪里没铺满，也不至于透出桌面。
        None
    });
}

/// 给应用内所有已开窗口重套一遍材质（切开关或切明暗时调用）
pub fn apply_to_all<R: Runtime>(app: &AppHandle<R>, enabled: bool, dark: bool) {
    for window in app.webview_windows().values() {
        apply(window, enabled, dark);
    }
}

fn apply_to_hwnd(hwnd: HWND, enabled: bool, dark: bool) -> windows::core::Result<()> {
    let backdrop = if enabled {
        DWMSBT_MAINWINDOW
    } else {
        DWMSBT_NONE
    };

    unsafe {
        // 明暗排在材质之前：DWM 按这个标志选择材质的亮版 / 暗版。
        // 关闭材质时也照样设 —— 窗口边框与阴影的明暗仍然跟着主题走。
        let _ = set_attribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &BOOL::from(dark));
        // 先落到「无材质」再设目标值。DWM 只在属性能值变化时重新合成材质：
        // 切主题时 immersive dark 变了、backdrop 的目标值却还是同一个
        // `DWMSBT_MAINWINDOW`，直接设会被当成空操作，材质就停在旧亮度上
        // （暗色主题里最明显 —— 界面全暗了，底还是亮的）。
        // 两次调用在同一个消息循环内，中间不会出帧，所以看不到闪烁。
        let _ = set_attribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, &DWMSBT_NONE);
        set_attribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, &backdrop)?;
        // decorations(false) 之后没有系统标题栏，圆角要显式声明，否则是直角
        let _ = set_attribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND);
        // 圆角窗口自带 1px 描边，压在材质上会留下一条硬边
        let _ = set_attribute(hwnd, DWMWA_BORDER_COLOR, &DWMWA_COLOR_NONE);
    }

    Ok(())
}

unsafe fn set_attribute<T>(
    hwnd: HWND,
    attribute: DWMWINDOWATTRIBUTE,
    value: &T,
) -> windows::core::Result<()> {
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            attribute,
            value as *const T as *const core::ffi::c_void,
            std::mem::size_of::<T>() as u32,
        )
    }
}

/* ---------------- 注册表读取 ---------------- */

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 读注册表里的系统内部版本号（`CurrentBuildNumber` 是十进制字符串）
fn windows_build() -> Option<u32> {
    let raw = read_string(
        HKEY_LOCAL_MACHINE,
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        "CurrentBuildNumber",
    )?;
    raw.trim().parse().ok()
}

fn read_string(hkey: HKEY, subkey: &str, value: &str) -> Option<String> {
    let subkey = wide(subkey);
    let value = wide(value);

    let mut buf = [0u16; 64];
    let mut size = std::mem::size_of_val(&buf) as u32;
    let status = unsafe {
        RegGetValueW(
            hkey,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if status.is_err() {
        return None;
    }
    // size 是字节数（含结尾的 NUL）
    let text = String::from_utf16_lossy(&buf[..size as usize / 2]);
    Some(text.trim_end_matches('\0').to_string())
}

fn read_dword(hkey: HKEY, subkey: &str, value: &str) -> Option<u32> {
    let subkey = wide(subkey);
    let value = wide(value);

    let mut data = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            hkey,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut data as *mut u32).cast()),
            Some(&mut size),
        )
    };
    status.is_ok().then_some(data)
}
