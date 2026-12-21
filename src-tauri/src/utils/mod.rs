use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::os::windows::fs::MetadataExt;
use std::path::Path;
use std::sync::LazyLock;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct File {
    file_type: String,
    path: String,
    extension: String,
    size: u64,
    last_modified: u64,
    name: String,
}

impl File {
    // 构造 File 实例
    fn new(
        file_type: &str,
        path: String,
        extension: String,
        size: u64,
        last_modified: u64,
        name: String,
    ) -> File {
        File {
            file_type: file_type.to_string(),
            path,
            extension,
            size,
            last_modified,
            name,
        }
    }

    // 获取文件类型
    pub fn get_file_type(&self) -> &str {
        &self.file_type
    }

    // 获取文件路径
    pub fn get_path(&self) -> &str {
        &self.path
    }

    // 获取文件扩展名
    pub fn get_extension(&self) -> &str {
        &self.extension
    }

    // 获取文件大小
    pub fn get_size(&self) -> u64 {
        self.size
    }

    // 获取文件最后修改时间
    pub fn get_last_modified(&self) -> u64 {
        self.last_modified
    }

    // 获取文件名
    pub fn get_name(&self) -> &str {
        &self.name
    }
}

/// 无后缀文件名 → Shiki 语言映射
static BUILD_NAME_TO_LANG: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    HashMap::from([
        // --- 文档类 ---
        ("README", "markdown"),
        ("CHANGELOG", "markdown"),
        ("TODO", "markdown"),
        ("LICENSE", "text"),
        ("COPYING", "text"),
        ("AUTHORS", "text"),
        ("CONTRIBUTORS", "text"),
        // --- 构建工具 ---
        ("Makefile", "makefile"),
        ("Dockerfile", "docker"),
        ("Jenkinsfile", "groovy"),
        ("Rakefile", "ruby"),
        ("Gemfile", "ruby"),
        ("Capfile", "ruby"),
        ("Podfile", "ruby"),
        ("Fastfile", "ruby"),
        ("Guardfile", "ruby"),
        ("Brewfile", "ruby"),
        ("Procfile", "yaml"),
        ("Vagrantfile", "ruby"),
        ("Caskfile", "ruby"),
        ("Appfile", "ruby"),
        ("Dangerfile", "ruby"),
        ("Deliverfile", "ruby"),
        ("Snapfile", "ruby"),
        // --- 配置/环境 ---
        (".npmrc", "ini"),
        (".yarnrc", "ini"),
        (".editorconfig", "ini"),
        (".gitconfig", "ini"),
        (".env", "ini"),
        // --- Shell 环境 ---
        (".bashrc", "bash"),
        (".zshrc", "bash"),
        (".profile", "bash"),
        (".bash_profile", "bash"),
        // --- 其他特殊 ---
        ("PKGBUILD", "bash"),     // Arch Linux
        ("Justfile", "makefile"), // just 任务文件
        ("Snakefile", "python"),  // Snakemake
        ("BUILD", "python"),      // Bazel
        ("WORKSPACE", "python"),  // Bazel
    ])
});

/// 仅在文件没有后缀时调用
pub fn detect_language_no_ext(file_name: &str) -> String {
    log::debug!(
        "Detecting language for file without extension: {}",
        file_name
    );
    let map = &*BUILD_NAME_TO_LANG;
    map.get(file_name).copied().unwrap_or("txt").to_string()
}

pub fn get_file_info(
    path: &str,
    custom_code_exts: &[String],
    custom_video_exts: &[String],
) -> Option<File> {
    let file_path = Path::new(path);
    let path_str = path.to_string();

    // 如果不是文件则返回 None
    if !file_path.is_file() {
        return None;
    }
    // 获取文件名称
    let name = match file_path.file_name() {
        Some(tmp) => tmp.to_string_lossy().into_owned(),
        None => String::from(""),
    };
    // 获取文件扩展名，如果没有扩展名，默认使用 "txt"
    let extension = match file_path.extension() {
        Some(ext) => ext.to_string_lossy().to_lowercase(),
        None => detect_language_no_ext(&name),
    };
    log::debug!("File extension: {}", extension);

    let metadata = match file_path.metadata() {
        Ok(meta) => meta,
        Err(e) => {
            log::warn!("获取文件元数据失败: {}, 错误: {}", path, e);
            return None;
        },
    };

    // 先从内置映射表中查找文件类型
    let file_type_opt = FILE_TYPE_MAPPING
        .get(extension.as_str())
        .map(|s| s.to_string());

    // 如果内置映射表中没有匹配，检查用户自定义扩展名
    let file_type_opt = file_type_opt.or_else(|| {
        if custom_code_exts
            .iter()
            .any(|e| e.eq_ignore_ascii_case(&extension))
        {
            Some("Code".to_string())
        } else if custom_video_exts
            .iter()
            .any(|e| e.eq_ignore_ascii_case(&extension))
        {
            Some("Video".to_string())
        } else {
            None
        }
    });

    file_type_opt.as_ref().map(|file_type| {
        File::new(
            file_type,
            path_str,
            extension,
            metadata.file_size(),
            metadata.last_write_time(),
            name,
        )
    })
}

/// 所有受支持扩展名的唯一数据源：Rust 映射、前端设置页与 README 共用
const FORMATS_JSON: &str = include_str!("../../../formats.json");

/// 一组受支持的文件格式（`formats.json` 中的一个分组）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormatGroup {
    /// 前端 i18n 键与展示顺序（`settings.formats.<key>`）
    pub key: String,
    /// 预览路由类型，与 `WebRoute::get_route` 的分支一一对应
    #[serde(rename = "type")]
    pub file_type: String,
    /// 该类型支持的全部扩展名（小写、不带点）
    pub exts: Vec<String>,
    /// 需要后端转码后预览的扩展名（目前仅 Image 组使用）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub convert: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct FormatsFile {
    version: u32,
    groups: Vec<FormatGroup>,
}

static FORMAT_GROUPS: LazyLock<Vec<FormatGroup>> = LazyLock::new(|| {
    let parsed: FormatsFile = serde_json::from_str(FORMATS_JSON).expect("formats.json 解析失败");
    assert_eq!(parsed.version, 1, "不支持的 formats.json 版本");
    parsed.groups
});

/// 返回受支持的格式分组（供设置页展示与图片转码判断使用）
pub fn format_groups() -> Vec<FormatGroup> {
    FORMAT_GROUPS.clone()
}

// 返回一个文件扩展名到文件类型的映射（从 formats.json 构建）
static FILE_TYPE_MAPPING: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    let mut map = HashMap::new();
    for group in FORMAT_GROUPS.iter() {
        for ext in &group.exts {
            map.insert(ext.as_str(), group.file_type.as_str());
        }
    }
    map
});
