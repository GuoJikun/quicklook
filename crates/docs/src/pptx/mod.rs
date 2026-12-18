//! PPTX 只读解析模块（OOXML/ZIP → 扁平化预览模型）。
//!
//! 仅实现读取与解析，不提供写入/编辑/录制能力。

mod color;
mod geometry;
mod geometry_presets;
mod model;
mod package;
mod slide;
mod table;
mod table_builtin;
mod text;
mod theme;
mod xml;

use std::collections::HashMap;
use std::rc::Rc;

use quicklook_cache::CacheDir;
use quicklook_error::{QuickLookError, Result};

use package::Package;
use slide::SlideEnv;
use table::TableStyles;
use text::ListStyle;

pub use model::*;

/// 解析安全限制（防止压缩炸弹、超大目录/节点拖垮预览）。
#[derive(Debug, Clone)]
pub(crate) struct PptxLimits {
    pub max_entries: usize,
    pub max_entry_bytes: u64,
    pub max_total_uncompressed: u64,
    pub max_xml_bytes: u64,
    pub max_slides: usize,
    pub max_nodes: usize,
}

impl Default for PptxLimits {
    fn default() -> Self {
        Self {
            max_entries: 20_000,
            max_entry_bytes: 512 * 1024 * 1024,
            max_total_uncompressed: 1024 * 1024 * 1024,
            max_xml_bytes: 32 * 1024 * 1024,
            max_slides: 2_000,
            max_nodes: 500_000,
        }
    }
}

pub(crate) struct Parser<'a> {
    pub pkg: &'a mut Package,
    pub limits: &'a PptxLimits,
    pub warnings: Vec<String>,
    pub node_count: usize,
    pub default_text_style: ListStyle,
    pub pres_theme_part: Option<String>,
    pub table_styles: Rc<TableStyles>,
    pub env_cache: HashMap<String, Rc<SlideEnv>>,
    pub synthesized_ids: u64,
}

impl Parser<'_> {
    pub fn warn(&mut self, message: impl Into<String>) {
        if self.warnings.len() < 100 {
            self.warnings.push(message.into());
        }
    }

    pub fn next_id(&mut self) -> String {
        self.synthesized_ids = self.synthesized_ids.wrapping_add(1);
        format!("auto-{}", self.synthesized_ids)
    }

    pub fn reserve_nodes(&mut self, count: usize) -> Result<()> {
        self.node_count = self.node_count.saturating_add(count);
        if self.node_count > self.limits.max_nodes {
            return Err(QuickLookError::PptxTooLarge);
        }
        Ok(())
    }
}

/// 读取并解析 PPTX 文件为只读预览模型。
pub fn read_pptx(file_path: &str) -> Result<PptxDeck> {
    read_pptx_with_limits(file_path, &PptxLimits::default())
}

#[cfg(test)]
static TEST_CACHE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn read_pptx_with_limits(file_path: &str, limits: &PptxLimits) -> Result<PptxDeck> {
    #[cfg(test)]
    let _cache_guard = TEST_CACHE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut pkg = Package::open(file_path, limits.clone())?;
    let mut parser = Parser {
        pkg: &mut pkg,
        limits,
        warnings: Vec::new(),
        node_count: 0,
        default_text_style: ListStyle::default(),
        pres_theme_part: None,
        table_styles: Rc::new(TableStyles::default()),
        env_cache: HashMap::new(),
        synthesized_ids: 0,
    };
    slide::read_deck(&mut parser)
}

/// 清空 PPTX 解析产生的媒体缓存（由系统清理缓存命令调用）。
pub fn clear_pptx_cache() -> Result<u32> {
    #[cfg(test)]
    let _cache_guard = TEST_CACHE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    CacheDir::new("quicklook_pptx").clear()
}

#[cfg(test)]
mod tests;
