use crate::error::QuickLookError;
use crate::helper::{mica, win};
use crate::i18n::{self, Locale};
use log::LevelFilter;
use quicklook_docs::pdf as pdf_helper;
use quicklook_docs::pptx as pptx_helper;
use quicklook_image::clear_image_cache;
use quicklook_video::clear_ffmpeg_cache;
use std::sync::atomic::{AtomicU8, Ordering};
use tauri::{AppHandle, Emitter, Manager, command};
use tauri_plugin_store::StoreExt;
use windows::Win32::Foundation::HWND;

/// 当前生效的日志级别（LevelFilter 的枚举值）。
/// 供 tauri_plugin_log 的 filter 在运行时读取，覆盖 webview 日志绕过 `log::set_max_level` 的情况。
pub static CURRENT_LOG_LEVEL: AtomicU8 = AtomicU8::new(LevelFilter::Warn as u8);

/// 将全局日志级别数字（与前端 LogLevel 枚举一致）映射为 LevelFilter
fn level_filter_of(level: usize) -> LevelFilter {
    match level {
        1 => LevelFilter::Trace,
        2 => LevelFilter::Debug,
        3 => LevelFilter::Info,
        4 => LevelFilter::Warn,
        5 => LevelFilter::Error,
        _ => LevelFilter::Off,
    }
}

/// 返回受支持的格式分组（与 Rust 侧文件分类共用 `formats.json` 唯一数据源）
#[command]
pub fn get_formats() -> Vec<crate::utils::FormatGroup> {
    crate::utils::format_groups()
}

#[command]
pub fn set_log_level(level: usize) -> Result<(), QuickLookError> {
    // 与前端 @tauri-apps/plugin-log 的 LogLevel 枚举保持一致：Trace=1 ... Error=5
    let level_filter = level_filter_of(level);
    CURRENT_LOG_LEVEL.store(level_filter as u8, Ordering::SeqCst);
    log::set_max_level(level_filter);
    Ok(())
}

/// 「打开方式」是模态系统对话框，同步命令会把主线程一直堵到用户关闭它，
/// 期间整个应用的窗口事件都无法处理。因此取 HWND 与弹窗整体放进 blocking 线程：
/// 模态只禁用 owner 窗口，主线程消息循环照常运转。
/// `win::show_open_with_dialog` 内部自行 CoInitializeEx，对调用线程没有要求。
#[command]
pub async fn show_open_with_dialog(app: AppHandle, path: String) {
    let result = tauri::async_runtime::spawn_blocking(move || {
        if let Some(preview_window) = app.get_webview_window("preview") {
            let hwnd = preview_window.hwnd().unwrap_or(HWND::default());
            let _ = win::show_open_with_dialog(&path, hwnd);
        }
    })
    .await;
    if let Err(e) = result {
        log::error!("打开方式对话框任务执行失败: {}", e);
    }
}

/// 切换界面语言：更新托盘菜单与窗口标题，并广播给所有窗口。
///
/// 语言本身由前端写入 `config.data`，这里再写一次是为了保证托盘在下次启动时
/// 读到与界面一致的值（前端 store 写入失败时不至于两边不一致）。
#[command]
pub fn set_locale(app: AppHandle, locale: String) -> Result<(), QuickLookError> {
    let locale = Locale::from_tag(Some(&locale));

    if let Err(e) = i18n::save_locale(&app, locale) {
        log::warn!("保存语言失败: {e}");
    }

    let texts = locale.tray_texts();
    crate::tray::refresh_tray(&app);

    if let Some(window) = app.get_webview_window("settings") {
        let _ = window.set_title(texts.settings);
    }
    if let Some(window) = app.get_webview_window("upgrade") {
        let _ = window.set_title(texts.update_window_title);
    }

    app.emit("locale-changed", locale.tag())
        .map_err(|e| QuickLookError::Other(format!("广播语言变更失败: {e}")))?;

    log::debug!("界面语言已切换为 {}", locale.tag());
    Ok(())
}

#[command]
pub async fn get_default_program_name(path: String) -> Result<String, QuickLookError> {
    tauri::async_runtime::spawn_blocking(move || win::get_default_program_name(&path))
        .await
        .map_err(|e| QuickLookError::WindowsApi(format!("获取默认程序任务执行失败: {}", e)))?
}

/* ---------------- 窗口材质（Mica） ---------------- */

/// 窗口材质状态：系统是否支持 + 用户是否开启。
///
/// 前端拿它决定设置页开关是否可用、以及首帧要不要把窗口底色让给材质。
#[derive(Debug, serde::Serialize)]
pub struct MicaState {
    pub supported: bool,
    pub enabled: bool,
}

#[command]
pub fn mica_state(app: AppHandle) -> MicaState {
    MicaState {
        supported: mica::is_supported(),
        enabled: mica::stored_enabled(&app),
    }
}

/// 开关 Mica：写入 store → 套到所有已开窗口 → 广播给各 webview 切 CSS 底色。
///
/// 三步的顺序不能换：`mica-changed` 只负责页面内的底色，窗口的 DWM 属性只有
/// Rust 侧改得动，两者必须在同一次调用里一起生效，否则会看到「材质开了但页面
/// 还是实心底」的中间态。
#[command]
pub fn set_mica(app: AppHandle, enabled: bool) -> Result<(), QuickLookError> {
    let store = app
        .store(i18n::CONFIG_STORE)
        .map_err(|e| QuickLookError::Other(format!("打开配置失败: {e}")))?;
    store.set(mica::STORE_KEY, serde_json::Value::Bool(enabled));
    store
        .save()
        .map_err(|e| QuickLookError::Other(format!("保存窗口材质设置失败: {e}")))?;

    // 系统不支持时无论如何都不该有材质，前端即便传 true 也按关闭处理
    let enabled = enabled && mica::is_supported();
    mica::apply_to_all(&app, enabled, mica::stored_dark(&app));

    app.emit("mica-changed", enabled)
        .map_err(|e| QuickLookError::Other(format!("广播窗口材质变更失败: {e}")))?;

    log::info!("窗口材质已{}", if enabled { "开启" } else { "关闭" });
    Ok(())
}

/// 前端切换明暗后上报当前主题。
///
/// 材质的亮版/暗版由 DWM 按 `DWMWA_USE_IMMERSIVE_DARK_MODE` 决定，而应用主题
/// 存在 webview 的本地存储里，Rust 读不到，所以只能由前端告知。这里同时落一份
/// 到 store：之后新建的窗口才能一开窗就是正确的明暗，不必等前端挂载完再纠正。
#[command]
pub fn set_window_dark(app: AppHandle, dark: bool) -> Result<(), QuickLookError> {
    mica::save_dark(&app, dark).map_err(QuickLookError::Other)
}

/// 从设置页打开更新窗口。
///
/// 窗口挂载后自己发起检查，所以这里只负责开窗：检查中、已是最新、检查失败
/// 都在窗口内呈现，不像托盘那样另弹系统对话框。窗口的标题与尺寸由
/// `tray::open_upgrade_window` 统一给出，两个入口不会长得不一样。
///
/// **必须是 `async fn`**：同步命令在主线程上执行，而创建窗口要等主线程把
/// HWND 与 webview 初始化完 —— 主线程等自己，直接死锁：窗口外壳画出来、
/// 内容永远加载不出来，整个应用连关闭都点不动。异步命令跑在 runtime 线程上，
/// 由 Tauri 内部转投主线程，才不会自锁。托盘那条路径本来就在
/// `async_runtime::spawn` 里，所以同一个函数从托盘调用一直是正常的。
#[command]
pub async fn open_upgrade(app: AppHandle) -> Result<(), QuickLookError> {
    log::info!("从设置页打开更新窗口");
    crate::tray::open_upgrade_window(&app)
        .map_err(|e| QuickLookError::with_source("打开更新窗口失败", e))
}

/// 汇总清理所有 quicklook 产生的缓存，包含 ffmpeg HLS 转码缓存、图片转码缓存和 PDF 渲染缓存。
/// 返回被删除的目录/文件总数量。
#[command]
pub async fn clear_cache() -> Result<u32, QuickLookError> {
    tauri::async_runtime::spawn_blocking(|| {
        let mut total = 0u32;
        total += clear_ffmpeg_cache()?;
        total += clear_image_cache()?;
        total += pdf_helper::clear_pdf_cache()?;
        total += pptx_helper::clear_pptx_cache()?;
        log::info!("缓存清理完成，共删除 {} 个目录/文件", total);
        Ok(total)
    })
    .await
    .map_err(|e| QuickLookError::Other(format!("缓存清理任务执行失败: {}", e)))?
}
