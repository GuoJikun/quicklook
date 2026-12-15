use tauri::{
    AppHandle, Error as TauriError, Manager, WebviewUrl, WebviewWindowBuilder,
    webview::PageLoadEvent,
};
use tauri_plugin_store::StoreExt;

use crate::helper::monitor;
use crate::preview::route::WebRoute;
use crate::utils::get_file_info;

#[derive(Debug, Clone, Default)]
pub struct PreviewFile {
    pub app_handle: Option<AppHandle>,
}

/// 让预览窗口跳转到指定路由，使用原生 navigate 代替 eval 注入 JS。
fn navigate_to(window: &tauri::WebviewWindow, url: &str) {
    let resolved = window
        .url()
        .ok()
        .and_then(|base| base.join(url).ok())
        .or_else(|| tauri::Url::parse(url).ok());
    match resolved {
        Some(resolved) => {
            if let Err(e) = window.navigate(resolved) {
                log::error!("预览窗口跳转失败: {:?}", e);
            }
        },
        None => {
            log::error!("解析预览路由失败: {}", url);
        },
    }
}

impl PreviewFile {
    fn calc_window_size(file_type: &str) -> (f64, f64) {
        let monitor_info = monitor::get_monitor_info();

        let scale = monitor_info.scale;
        let mut width = 1000.0;
        let mut height = 600.0;

        if monitor_info.width > 0.0 {
            if file_type == "Audio" {
                // 音频窗口设计稿为 560×360，这里同样按物理像素参与下面的缩放换算
                width = 560.0;
                height = 360.0;
            } else {
                width = monitor_info.width * 0.8;
                height = monitor_info.height * 0.8;
            }
        }

        if monitor_info.scale > 1.0 {
            width = crate::helper::get_scaled_size(width, scale);
            height = crate::helper::get_scaled_size(height, scale);
        }

        log::info!(
            "Client Rect: width is {}, height is {}, scale is {}",
            width,
            height,
            scale
        );
        (width, height)
    }

    pub fn preview_file(app: AppHandle) -> Result<(), TauriError> {
        let file_path = match crate::helper::selected_file::Selected::get_selected() {
            Ok(path) => path,
            Err(e) => {
                log::error!("获取选中文件失败: {:?}", e);
                return Ok(());
            },
        };

        // 从 store 读取用户自定义扩展名
        let store = match app.store("config.data") {
            Ok(store) => Some(store),
            Err(err) => {
                log::warn!("Failed to open config.data store: {:?}", err);
                None
            },
        };
        let custom_code_exts: Vec<String> = store
            .as_ref()
            .and_then(|s| s.get("customCodeExtensions"))
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();
        let custom_video_exts: Vec<String> = store
            .as_ref()
            .and_then(|s| s.get("customVideoExtensions"))
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();

        let file_info = match get_file_info(&file_path, &custom_code_exts, &custom_video_exts) {
            Some(info) => info,
            None => return Ok(()),
        };

        let preview_state = app.state::<crate::preview::PreviewState>();
        let mut preview_state = match preview_state.lock() {
            Ok(guard) => guard,
            Err(e) => {
                log::error!("lock preview state failed: {}", e);
                return Ok(());
            },
        };
        preview_state.input_path = file_path;

        let type_str = file_info.get_file_type().to_string();
        let (width, height) = Self::calc_window_size(&type_str);
        let route = WebRoute::get_route(&type_str, file_info);

        match app.get_webview_window("preview") {
            Some(window) => {
                // 复用窗口时先退出全屏，避免上一张图片的全屏状态被下一个预览继承
                let _ = window.set_fullscreen(false);
                navigate_to(&window, &route.to_url());
                let _ = window.set_size(tauri::LogicalSize::new(width, height));
                let _ = window.center();
                // 窗口隐藏期间可能改过材质设置，重新套一次（幂等）
                crate::helper::mica::apply(
                    &window,
                    crate::helper::mica::stored_enabled(&app),
                    crate::helper::mica::stored_dark(&app),
                );
                let _ = window.show();
                let _ = window.set_focus();
            },
            None => {
                let result =
                    WebviewWindowBuilder::new(&app, "preview", WebviewUrl::App("/preview".into()))
                        .title("Preview")
                        .center()
                        .devtools(cfg!(debug_assertions))
                        .decorations(false)
                        .skip_taskbar(false)
                        .auto_resize()
                        .inner_size(width, height)
                        .min_inner_size(300.0, 200.0)
                        // 透明是 Mica 的前提，只能在创建时决定
                        .transparent(crate::helper::mica::window_transparent())
                        // 套材质前不能露脸（清 WebView2 底色会触发整窗重绘）
                        .visible(false)
                        .on_page_load(move |window, payload| {
                            let cur_path = payload.url().path();
                            if cur_path == "/preview" && payload.event() == PageLoadEvent::Finished
                            {
                                navigate_to(&window, &route.to_url());

                                let _ = window.show();
                                let _ = window.set_focus();
                            }
                        })
                        .focused(true)
                        .visible_on_all_workspaces(true)
                        .build();
                if let Ok(preview) = result {
                    // 赶在 on_page_load 的 show 之前套上材质，否则开窗第一帧是纯色底
                    crate::helper::mica::apply(
                        &preview,
                        crate::helper::mica::stored_enabled(&app),
                        crate::helper::mica::stored_dark(&app),
                    );
                    let _ = preview.show();
                }
            },
        }

        Ok(())
    }
}

impl Drop for PreviewFile {
    fn drop(&mut self) {
        log::debug!("Dropping PreviewFile instance");
        super::hook::remove_keyboard_hook();
    }
}
