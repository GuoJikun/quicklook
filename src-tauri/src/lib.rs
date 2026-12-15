pub mod commands;
pub mod error;
pub mod helper;
pub mod i18n;
pub mod preview;
pub mod tray;
pub mod utils;

use std::path::PathBuf;

use tauri::{Listener, Manager};
use tauri_plugin_autostart::MacosLauncher;
#[cfg(not(debug_assertions))]
use tauri_plugin_autostart::ManagerExt;
#[cfg(not(debug_assertions))]
use tauri_plugin_store::StoreExt;

use commands::{
    UpgradeState, archive, archive_is_password_protected, cancel_video_conversion, check_ffmpeg,
    clear_cache, clear_image_cache, clear_pdf_cache, convert_to_png, convert_video_to_hls,
    document, get_default_program_name, get_epub_chapter, get_epub_info, get_pdf_outline,
    get_pdf_page_sizes, mica_state, open_upgrade, parse_lrc, prepare_video_for_preview,
    read_audio_info, render_pdf_page, resolve_epub_link, set_locale, set_log_level, set_mica,
    set_window_dark, show_open_with_dialog, upgrade_cancel_download, upgrade_download_and_install,
};

/// 解析随包分发的 ffmpeg / ffprobe 路径。
///
/// 打包后两个二进制与主程序同目录；开发模式下查找 `src-tauri/binaries`
/// 中带 target triple 后缀的文件（即 Tauri externalBin 的源文件）。
fn resolve_bundled_binaries() -> Option<(PathBuf, Option<PathBuf>)> {
    let exe_dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let ffmpeg = exe_dir.join("ffmpeg.exe");
    if ffmpeg.exists() {
        let ffprobe = exe_dir.join("ffprobe.exe");
        return Some((ffmpeg, ffprobe.exists().then_some(ffprobe)));
    }

    #[cfg(debug_assertions)]
    {
        let dev_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("binaries");
        let triple = "x86_64-pc-windows-msvc";
        let dev_ffmpeg = dev_dir.join(format!("ffmpeg-{triple}.exe"));
        if dev_ffmpeg.exists() {
            let dev_ffprobe = dev_dir.join(format!("ffprobe-{triple}.exe"));
            return Some((dev_ffmpeg, dev_ffprobe.exists().then_some(dev_ffprobe)));
        }
    }

    None
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // 升级下载的中止信号挂在这个状态上：取消按钮与关闭升级窗口都通过它生效
    let mut builder = tauri::Builder::default().manage(UpgradeState::default());

    // 注册插件
    builder = builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_single_instance::init(|_app, _args, _cwd| {}))
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![]),
        ))
        .plugin(
            tauri_plugin_log::Builder::default()
                .level(log::LevelFilter::Trace) // 打底放行全部级别，实际级别由运行时 set_log_level 控制
                .filter(|metadata| {
                    use std::sync::atomic::Ordering;
                    let current =
                        match crate::commands::system::CURRENT_LOG_LEVEL.load(Ordering::Relaxed) {
                            0 => log::LevelFilter::Off,
                            1 => log::LevelFilter::Error,
                            2 => log::LevelFilter::Warn,
                            3 => log::LevelFilter::Info,
                            4 => log::LevelFilter::Debug,
                            _ => log::LevelFilter::Trace,
                        };
                    metadata.level().to_level_filter() <= current
                })
                .max_file_size(1024 * 1024)
                .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepSome(6))
                .timezone_strategy(tauri_plugin_log::TimezoneStrategy::UseLocal)
                .build(),
        );

    // 初始化
    let app = builder
        .setup(|app| {
            let handle = app.handle();

            // 注入随包分发的 ffmpeg / ffprobe，缺失时自动回退 PATH 查找
            match resolve_bundled_binaries() {
                Some((ffmpeg, ffprobe)) => {
                    log::info!("使用随包分发的 ffmpeg: {:?}", ffmpeg);
                    quicklook_video::set_bundled_binaries(ffmpeg, ffprobe);
                },
                None => log::info!("未找到随包分发的 ffmpeg，回退到 PATH 查找"),
            }

            let config = helper::config::read_config(handle)?;
            app.manage(config);

            let handle_clone = handle.clone();
            let _ = app.listen("config_update", move |event| {
                let handle = handle_clone.clone();
                log::debug!("update event: {:?}", event);
                if let Ok(conf) = helper::config::read_config(&handle_clone) {
                    handle.manage(conf);
                }
            });

            #[cfg(debug_assertions)]
            {
                let _ = set_log_level(3);
            }

            #[cfg(not(debug_assertions))]
            {
                // 初始化 store
                let store = app.store("config.data")?;

                // 每次启动将 ffmpeg 检测缓存重置为 -1（未检测），由 check_ffmpeg 首次调用时重新检测
                store.set("ffmpeg", serde_json::Value::from(-1));

                // 设置日志级别，默认 Warn（4）
                let level_str = store.get("logLevel");
                let level = level_str
                    .and_then(|v| v.as_u64())
                    .map(|v| v as usize)
                    .unwrap_or(4);
                let _ = set_log_level(level);
                log::debug!("当前日志级别: {:?}", level);

                // 自动启动
                let config_autostart = store
                    .get("autostart")
                    .unwrap_or(serde_json::Value::Bool(true));
                let autostart_manager = app.autolaunch();
                let is_enabled = config_autostart.as_bool();
                log::info!("自启动状态: {:?}", is_enabled);

                if let Some(enabled) = is_enabled {
                    if enabled {
                        let _ = autostart_manager.enable();
                        log::info!("自启动设置为开启");
                    } else {
                        let _ = autostart_manager.disable();
                        log::info!("自启动设置为禁用");
                    }
                } else {
                    let _ = autostart_manager.enable();
                    log::warn!("无法检查自启动状态时，默认启用自启动");
                }
            }

            // 初始化预览文件
            let app_handle = app.handle().clone();
            preview::init_preview_file(app_handle);

            // 创建托盘
            tray::create_tray(app)?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            show_open_with_dialog,
            archive,
            archive_is_password_protected,
            document,
            get_default_program_name,
            open_upgrade,
            set_log_level,
            set_locale,
            mica_state,
            set_mica,
            set_window_dark,
            convert_to_png,
            read_audio_info,
            parse_lrc,
            check_ffmpeg,
            prepare_video_for_preview,
            convert_video_to_hls,
            cancel_video_conversion,
            clear_cache,
            clear_image_cache,
            render_pdf_page,
            get_pdf_page_sizes,
            get_pdf_outline,
            clear_pdf_cache,
            get_epub_info,
            get_epub_chapter,
            resolve_epub_link,
            upgrade_download_and_install,
            upgrade_cancel_download,
        ])
        .on_window_event(|window, event| {
            // 关掉升级窗口等同于取消下载：否则下载会在后台继续，下完还会自动安装并重启应用
            if window.label() == "upgrade"
                && matches!(
                    event,
                    tauri::WindowEvent::CloseRequested { .. } | tauri::WindowEvent::Destroyed
                )
            {
                window.state::<UpgradeState>().cancel_download();
            }
        })
        .build(tauri::generate_context!())
        .expect("error while running tauri application");

    // 阻止因窗口全部关闭而退出应用
    app.run(|_app_handle, event| {
        if let tauri::RunEvent::ExitRequested { api, code, .. } = event
            && code.is_none()
        {
            api.prevent_exit();
        }
    });
}
