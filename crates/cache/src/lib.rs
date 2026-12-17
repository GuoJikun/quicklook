use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::SystemTime;

use quicklook_error::QuickLookError;

/// BLAKE3 256 位内容摘要。
pub type ContentHash = [u8; 32];

struct HashMemo {
    len: u64,
    modified: Option<SystemTime>,
    digest: ContentHash,
}

/// 最多缓存 128 个文件的摘要，避免长时间运行后无限增长。
const MAX_HASH_MEMO: usize = 128;

static HASH_MEMO: LazyLock<Mutex<HashMap<String, HashMemo>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// 返回缓存根目录。
///
/// 默认使用系统临时目录；设置 `QUICKLOOK_CACHE_ROOT` 可覆盖（主要用于测试）。
pub fn root() -> PathBuf {
    std::env::var_os("QUICKLOOK_CACHE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
}

/// 流式计算文件内容的 BLAKE3 摘要。
///
/// 非加密 64 位哈希会存在理论碰撞，也不能保证同大小同 mtime 的内容变化可被识别；
/// 这里直接对文件字节做 256 位内容寻址。同一进程内按（路径 + 大小 + mtime）缓存摘要，
/// 避免 PDF 多页渲染等场景重复读取同一大文件。
pub fn content_hash(path: &str) -> Result<ContentHash, QuickLookError> {
    let mut file =
        File::open(path).map_err(|e| QuickLookError::Io(format!("打开文件失败 ({path}): {e}")))?;
    let metadata = file
        .metadata()
        .map_err(|e| QuickLookError::Io(format!("读取文件元数据失败 ({path}): {e}")))?;
    let len = metadata.len();
    let modified = metadata.modified().ok();

    if let Ok(memo) = HASH_MEMO.lock()
        && let Some(entry) = memo.get(path)
        && entry.len == len
        && entry.modified == modified
    {
        return Ok(entry.digest);
    }

    let mut hasher = blake3::Hasher::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| QuickLookError::Io(format!("读取文件失败 ({path}): {e}")))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest: ContentHash = *hasher.finalize().as_bytes();

    if let Ok(mut memo) = HASH_MEMO.lock() {
        if memo.len() >= MAX_HASH_MEMO
            && !memo.contains_key(path)
            && let Some(oldest) = memo.keys().next().cloned()
        {
            memo.remove(&oldest);
        }
        memo.insert(path.to_string(), HashMemo { len, modified, digest });
    }
    Ok(digest)
}

/// 将多个字段做长度前缀编码后合并为 BLAKE3 摘要，返回 64 位小写十六进制 key。
///
/// 长度前缀避免 `["ab", "c"]` 与 `["a", "bc"]` 这类拼接歧义。
pub fn cache_key(parts: &[&[u8]]) -> String {
    let mut hasher = blake3::Hasher::new();
    for part in parts {
        hasher.update(&(part.len() as u64).to_le_bytes());
        hasher.update(part);
    }
    hasher.finalize().to_hex().to_string()
}

/// 同目录临时文件 + rename 的原子写入，避免并发读取到半截缓存。
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<(), QuickLookError> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let parent = path
        .parent()
        .ok_or_else(|| QuickLookError::Io(format!("缓存路径缺少父目录: {}", path.display())))?;
    std::fs::create_dir_all(parent)?;
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("cache");
    let tmp = parent.join(format!(
        ".{file_name}.tmp-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    if let Err(e) = std::fs::write(&tmp, data) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(())
}

/// 一个命名缓存目录，封装创建、路径拼接与清理逻辑。
#[derive(Debug, Clone)]
pub struct CacheDir {
    path: PathBuf,
}

impl CacheDir {
    /// 在默认缓存根目录下创建指定名称的缓存目录描述。
    pub fn new(name: &str) -> Self {
        Self::with_root(root(), name)
    }

    /// 在指定根目录下创建缓存目录描述（测试可注入独立根目录）。
    pub fn with_root(root: impl AsRef<Path>, name: &str) -> Self {
        Self { path: root.as_ref().join(name) }
    }

    /// 缓存目录路径（不保证已存在）。
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// 拼接缓存文件路径。
    pub fn file_path(&self, file_name: impl AsRef<str>) -> PathBuf {
        self.path.join(file_name.as_ref())
    }

    /// 确保缓存目录存在。
    pub fn ensure(&self) -> Result<(), QuickLookError> {
        std::fs::create_dir_all(&self.path)?;
        Ok(())
    }

    /// 清空缓存目录下的所有条目（保留目录本身），返回删除的条目数。
    pub fn clear(&self) -> Result<u32, QuickLookError> {
        if !self.path.exists() {
            return Ok(0);
        }

        let mut removed = 0u32;
        for entry in std::fs::read_dir(&self.path)? {
            let entry = entry?;
            let path = entry.path();
            let result = if path.is_dir() {
                std::fs::remove_dir_all(&path)
            } else {
                std::fs::remove_file(&path)
            };
            match result {
                Ok(()) => removed += 1,
                Err(e) => log::warn!("清理缓存失败: {}, 错误: {}", path.display(), e),
            }
        }
        Ok(removed)
    }

    /// 只删除名称以 `prefix` 开头的子目录，返回删除的目录数。
    pub fn clear_dirs_with_prefix(&self, prefix: &str) -> Result<u32, QuickLookError> {
        if !self.path.exists() {
            return Ok(0);
        }

        let mut removed = 0u32;
        for entry in std::fs::read_dir(&self.path)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() && entry.file_name().to_string_lossy().starts_with(prefix) {
                match std::fs::remove_dir_all(&path) {
                    Ok(()) => removed += 1,
                    Err(e) => log::warn!("清理缓存目录失败: {}, 错误: {}", path.display(), e),
                }
            }
        }
        Ok(removed)
    }
}
