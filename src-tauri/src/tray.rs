use tauri::{
    App, AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, Wry,
    menu::{Menu, MenuBuilder, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
use tauri_plugin_store::StoreExt;
use tauri_plugin_updater::UpdaterExt;

use crate::helper::mica;
use crate::i18n::{self, Locale};

/// 托盘图标 id，重建菜单时按此取回托盘实例
const TRAY_ID: &str = "tray";

/// 打开设置窗口。与更新窗口一样自绘标题栏 —— decorations(false) 之后，标题栏明暗
/// 完全由 webview 里的 `html.dark` 决定，不必再和系统主题对齐。
pub fn open_settings_window(app: &AppHandle) -> tauri::Result<()> {
    let texts = i18n::current_locale(app).tray_texts();

    // 已存在就前置，而不是再建一个：同 label 重复 build 会失败
    if let Some(window) = app.get_webview_window("settings") {
        let _ = window.set_title(texts.settings);
        // 关闭窗口期间可能改过材质，重新套一次（幂等）。
        // 排在 show 之前：清 WebView2 底色的那一步会触发整窗重绘。
        mica::apply(&window, mica::stored_enabled(app), mica::stored_dark(app));
        let _ = window.show();
        let _ = window.set_focus();
        return Ok(());
    }

    // 尺寸沿用系统标题栏时期的 800×600，min 项只防被拖到无法阅读
    let window = WebviewWindowBuilder::new(app, "settings", WebviewUrl::App("/settings".into()))
        .center()
        .title(texts.settings)
        .inner_size(800.0, 600.0)
        .min_inner_size(640.0, 480.0)
        .decorations(false)
        // 透明窗口是 Mica 的前提，只能在创建时定；不支持的旧系统不开，
        // 免得白多一层合成
        .transparent(mica::window_transparent())
        // 先藏着建：套材质要清 WebView2 底色的那一步会触发整窗重绘，
        // 窗口可见时做会先闪一下白
        .visible(false)
        .build()?;

    // 紧随 build 套材质：窗口此时还没露脸，材质生效得越早，露出的底色越少
    mica::apply(&window, mica::stored_enabled(app), mica::stored_dark(app));
    let _ = window.show();
    let _ = window.set_focus();

    Ok(())
}

/// 打开更新窗口。标题、尺寸、窗口类名集中在这里，托盘菜单与设置页共用，
/// 免得两个入口各写一遍、日后改尺寸只改一处。
///
/// 这里**不做预检**：窗口挂载后 `upgrade.vue` 自己会发起检查，
/// 「检查中 / 已是最新 / 检查失败」都由页面呈现。托盘的预检只为在没有更新时
/// 直接弹系统提示，属于托盘独有的一段逻辑。
pub fn open_upgrade_window(app: &AppHandle) -> tauri::Result<()> {
    let texts = i18n::current_locale(app).tray_texts();

    // 已存在就前置，而不是再建一个：同 label 重复 build 会失败，
    // 表现就是「点了按钮没反应」
    if let Some(window) = app.get_webview_window("upgrade") {
        let _ = window.set_title(texts.update_window_title);
        mica::apply(&window, mica::stored_enabled(app), mica::stored_dark(app));
        let _ = window.show();
        let _ = window.set_focus();
        return Ok(());
    }

    let window = WebviewWindowBuilder::new(app, "upgrade", WebviewUrl::App("/upgrade".into()))
        .center()
        .title(texts.update_window_title)
        .inner_size(700.0, 600.0)
        .resizable(false)
        .decorations(false)
        .focused(true)
        .window_classname("quicklook-upgrade")
        .auto_resize()
        .transparent(mica::window_transparent())
        // 同上：套材质前不能露脸
        .visible(false)
        .build()?;

    mica::apply(&window, mica::stored_enabled(app), mica::stored_dark(app));
    let _ = window.show();

    Ok(())
}

async fn updater_check(app: AppHandle) -> tauri_plugin_updater::Result<()> {
    let texts = i18n::current_locale(&app).tray_texts();

    let checked = app.updater()?.check().await;
    if checked.is_err() {
        let _ = app
            .dialog()
            .message(texts.update_failed)
            .kind(MessageDialogKind::Error)
            .title(texts.update_error_title)
            .blocking_show();
        return Ok(());
    }

    let checked = checked.unwrap();

    match checked {
        Some(_) => {
            let _ = open_upgrade_window(&app);
        },
        None => {
            let _ = app
                .dialog()
                .message(texts.update_none)
                .kind(MessageDialogKind::Info)
                .title(texts.update_check_title)
                .blocking_show();
        },
    }

    Ok(())
}

/// 开机自启当前是否启用：store 优先，缺失时读取系统实际状态
fn autostart_enabled(app: &AppHandle) -> bool {
    let stored = app
        .store(i18n::CONFIG_STORE)
        .ok()
        .and_then(|store| store.get("autostart"))
        .and_then(|value| value.as_bool());

    stored
        .or_else(|| app.autolaunch().is_enabled().ok())
        .unwrap_or(false)
}

/// 按当前语言与自启状态构建托盘菜单
fn build_menu(app: &AppHandle, locale: Locale) -> tauri::Result<Menu<Wry>> {
    let texts = locale.tray_texts();
    let autostart_text = if autostart_enabled(app) {
        texts.disable_autostart
    } else {
        texts.enable_autostart
    };

    let setting = MenuItem::with_id(app, "setting", texts.settings, true, None::<&str>)?;
    let auto_start = MenuItem::with_id(app, "auto_start", autostart_text, true, None::<&str>)?;
    let upgrade = MenuItem::with_id(app, "upgrade", texts.check_update, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", texts.quit, true, None::<&str>)?;

    MenuBuilder::new(app)
        .items(&[&setting, &auto_start, &upgrade, &quit])
        .build()
}

/// 重建托盘菜单。语言切换与自启状态变化后调用。
///
/// 菜单事件处理器挂在托盘图标上（`TrayIcon::on_menu_event` 注册的是应用级监听，
/// 与具体 Menu 实例无关），因此整块替换菜单不会丢失事件响应。
pub fn refresh_tray(app: &AppHandle) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        log::warn!("未找到托盘图标 {TRAY_ID}，跳过菜单刷新");
        return;
    };

    match build_menu(app, i18n::current_locale(app)) {
        Ok(menu) => {
            if let Err(e) = tray.set_menu(Some(menu)) {
                log::warn!("刷新托盘菜单失败: {:?}", e);
            }
        },
        Err(e) => log::warn!("构建托盘菜单失败: {:?}", e),
    }
}

pub fn create_tray(app: &mut App) -> tauri::Result<()> {
    let handle = app.handle().clone();
    let locale = i18n::current_locale(&handle);
    let menu = build_menu(&handle, locale)?;

    let pkg_info = app.package_info();
    let name = pkg_info.name.clone();
    let version = pkg_info.version.clone();
    let tooltip_text = format!(
        "{} v{}.{}.{}",
        name, version.major, version.minor, version.patch
    );

    let mut tray = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip(tooltip_text)
        .menu(&menu)
        .show_menu_on_left_click(false);

    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }

    let _ = tray
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "quit" => {
                app.exit(0);
            },
            "upgrade" => {
                let handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = updater_check(handle).await;
                });
            },
            "setting" => {
                log::debug!("Setting");
                // 打开设置窗口
                if let Err(e) = open_settings_window(app) {
                    log::error!("打开设置窗口失败: {}", e);
                }
            },
            "auto_start" => {
                let autostart_manager = app.autolaunch();
                let store = match app.store(i18n::CONFIG_STORE) {
                    Ok(s) => s,
                    Err(e) => {
                        log::warn!("Failed to open config.data store: {:?}", e);
                        return;
                    },
                };
                let store_auto_start = store
                    .get("autostart")
                    .unwrap_or(serde_json::Value::Bool(true));
                let is_enabled = store_auto_start.as_bool();

                if let Some(enabled) = is_enabled {
                    if enabled {
                        let _ = autostart_manager.disable();
                        store.set("autostart", serde_json::Value::Bool(false));
                        log::info!("自启动设置为禁用");
                    } else {
                        let _ = autostart_manager.enable();
                        store.set("autostart", serde_json::Value::Bool(true));
                        log::info!("自启动设置为开启");
                    }
                    // 菜单项文案随状态变化，直接整块重建
                    refresh_tray(app);
                }
            },
            // Add more events here
            _ => {},
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
        })
        .build(app);

    Ok(())
}
