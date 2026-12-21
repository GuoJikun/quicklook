use std::collections::HashSet;

use app_lib::preview::route::WebRoute;
use app_lib::utils::{detect_language_no_ext, format_groups, get_file_info};

/// 在临时目录下创建指定文件名的测试文件，返回其绝对路径。
fn touch(name: &str) -> String {
    let dir = std::env::temp_dir().join(format!("quicklook-utils-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(name);
    std::fs::write(&file, b"x").unwrap();
    file.to_string_lossy().into_owned()
}

fn type_of(path: &str) -> Option<String> {
    get_file_info(path, &[], &[]).map(|f| f.get_file_type().to_string())
}

#[test]
fn every_formats_json_extension_maps_to_group_type() {
    let groups = format_groups();
    assert!(!groups.is_empty());

    for group in groups {
        for ext in &group.exts {
            let path = touch(&format!("sample.{ext}"));
            assert_eq!(
                type_of(&path).as_deref(),
                Some(group.file_type.as_str()),
                "扩展名 {ext} 应归类为 {}",
                group.file_type
            );
        }
    }
}

#[test]
fn formats_json_extensions_are_unique_and_normalized() {
    let mut seen = HashSet::new();

    for group in format_groups() {
        assert!(!group.key.is_empty());
        assert!(!group.file_type.is_empty());
        assert!(!group.exts.is_empty(), "分组 {} 没有扩展名", group.key);

        for ext in &group.exts {
            assert_eq!(*ext, ext.to_lowercase(), "扩展名 {ext} 应为小写");
            assert!(!ext.starts_with('.'), "扩展名 {ext} 不应带点");
            assert!(
                seen.insert(ext.clone()),
                "扩展名 {ext} 在 formats.json 中重复"
            );
        }
    }
}

#[test]
fn formats_json_convert_list_is_subset_of_exts() {
    for group in format_groups() {
        for ext in &group.convert {
            assert!(
                group.exts.contains(ext),
                "分组 {} 的 convert 扩展名 {ext} 不在 exts 中",
                group.key
            );
        }
    }
}

#[test]
fn formats_json_groups_have_preview_routes() {
    for group in format_groups() {
        let ext = &group.exts[0];
        let path = touch(&format!("route.{ext}"));
        let info = get_file_info(&path, &[], &[]).unwrap();
        let file_type = info.get_file_type().to_string();
        let route = WebRoute::get_route(&file_type, info);
        assert_ne!(
            route.path, "/preview/not-support",
            "分组 {} 的类型 {} 没有对应路由",
            group.key, group.file_type
        );
    }
}

#[test]
fn doc_extensions_have_render_paths() {
    // document.rs 的 mode 分发 + document.vue 对 pdf 的特判
    let handled = [
        "csv", "xlsx", "xls", "xlsm", "xlsb", "xla", "xlam", "ods", "docx", "pptx", "pdf",
    ];
    let doc_group = format_groups()
        .into_iter()
        .find(|group| group.key == "doc")
        .expect("formats.json 缺少 doc 分组");

    for ext in &doc_group.exts {
        assert!(
            handled.contains(&ext.as_str()),
            "doc 扩展名 {ext} 没有对应的解析/渲染分支"
        );
    }
}

#[test]
fn extension_is_normalized_to_lowercase() {
    let path = touch("Upper.PNG");
    let info = get_file_info(&path, &[], &[]).unwrap();
    assert_eq!(info.get_extension(), "png");
    assert_eq!(info.get_file_type(), "Image");
}

#[test]
fn custom_code_extension_maps_to_code() {
    let path = touch("script.myext");
    assert!(get_file_info(&path, &[], &[]).is_none());

    let custom = vec!["myext".to_string()];
    let info = get_file_info(&path, &custom, &[]).unwrap();
    assert_eq!(info.get_file_type(), "Code");
}

#[test]
fn custom_video_extension_maps_to_video() {
    let path = touch("clip.myvid");
    let custom = vec!["MYVID".to_string()];
    let info = get_file_info(&path, &[], &custom).unwrap();
    assert_eq!(info.get_file_type(), "Video");
}

#[test]
fn builtin_mapping_takes_precedence_over_custom() {
    // png 属内置 Image，不应被自定义扩展名覆盖为 Code
    let path = touch("pic.png");
    let custom = vec!["png".to_string()];
    let info = get_file_info(&path, &custom, &[]).unwrap();
    assert_eq!(info.get_file_type(), "Image");
}

#[test]
fn unknown_extension_returns_none() {
    let path = touch("data.unknownext");
    assert!(get_file_info(&path, &[], &[]).is_none());
}

#[test]
fn missing_file_returns_none() {
    let missing = std::env::temp_dir()
        .join("quicklook-utils-test-missing.md")
        .to_string_lossy()
        .into_owned();
    assert!(get_file_info(&missing, &[], &[]).is_none());
}

#[test]
fn directory_returns_none() {
    let dir = std::env::temp_dir().join(format!("quicklook-utils-test-dir-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();

    assert!(get_file_info(dir.to_str().unwrap(), &[], &[]).is_none());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn name_without_extension_uses_language_detection() {
    // README 无后缀 → detect_language_no_ext → "markdown" → Markdown
    let path = touch("README");
    let info = get_file_info(&path, &[], &[]).unwrap();
    assert_eq!(info.get_extension(), "markdown");
    assert_eq!(info.get_file_type(), "Markdown");
}

#[test]
fn detect_language_no_ext_known_names() {
    assert_eq!(detect_language_no_ext("README"), "markdown");
    assert_eq!(detect_language_no_ext("Makefile"), "makefile");
    assert_eq!(detect_language_no_ext("Dockerfile"), "docker");
    assert_eq!(detect_language_no_ext(".bashrc"), "bash");
    assert_eq!(detect_language_no_ext(".env"), "ini");
}

#[test]
fn detect_language_no_ext_falls_back_to_txt() {
    assert_eq!(detect_language_no_ext("随便什么"), "txt");
    assert_eq!(detect_language_no_ext(""), "txt");
}
