//! OPC/ZIP 只读包访问：部件读取与安全限制、关系解析、媒体提取缓存。

use std::collections::HashMap;
use std::fs::File;
use std::io::{Cursor, Read};
use std::path::PathBuf;

use quicklook_cache::{CacheDir, cache_key, content_hash, write_atomic};
use quicklook_error::{QuickLookError, Result};
use zip::ZipArchive;

use super::PptxLimits;
use super::model::PptxImageSize;
use super::xml::parse_doc;

#[derive(Debug, Clone)]
pub(crate) struct Relationship {
    pub id: String,
    pub rel_type: String,
    pub target: String,
    pub external: bool,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Relationships {
    items: Vec<Relationship>,
}

impl Relationships {
    pub fn get(&self, id: &str) -> Option<&Relationship> {
        self.items.iter().find(|r| r.id == id)
    }

    pub fn find_by_type_suffix(&self, suffix: &str) -> Option<&Relationship> {
        self.items
            .iter()
            .find(|r| !r.external && r.rel_type.ends_with(suffix))
    }
}

fn parse_relationships(text: &str, part: &str) -> Relationships {
    let mut rels = Relationships::default();
    let Ok(doc) = parse_doc(text, part) else {
        return rels;
    };
    for node in doc
        .root_element()
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == "Relationship")
    {
        let (Some(id), Some(rel_type), Some(target)) = (
            node.attribute("Id"),
            node.attribute("Type"),
            node.attribute("Target"),
        ) else {
            continue;
        };
        let external = node
            .attribute("TargetMode")
            .is_some_and(|mode| mode.eq_ignore_ascii_case("External"));
        rels.items.push(Relationship {
            id: id.to_string(),
            rel_type: rel_type.to_string(),
            target: target.to_string(),
            external,
        });
    }
    rels
}

/// `ppt/slides/slide1.xml` → `ppt/slides/_rels/slide1.xml.rels`；根部件 → `_rels/.rels`。
fn rels_part_for(part: &str) -> String {
    let part = part.trim_start_matches('/');
    if part.is_empty() {
        return "_rels/.rels".to_string();
    }
    match part.rfind('/') {
        Some(idx) => format!("{}/_rels/{}.rels", &part[..idx], &part[idx + 1..]),
        None => format!("_rels/{part}.rels"),
    }
}

/// 按 OPC 规则把关系 Target 解析为包内部件路径；拒绝越界 `..` 与外部 URL。
pub(crate) fn resolve_target(base_part: &str, target: &str) -> Option<String> {
    let raw = target.trim();
    if raw.is_empty() {
        return None;
    }
    let lower = raw.to_ascii_lowercase();
    if raw.contains("://")
        || lower.starts_with("mailto:")
        || lower.starts_with("file:")
        || lower.starts_with("data:")
    {
        return None;
    }
    let normalized = raw.replace('\\', "/");
    let absolute = normalized.starts_with('/');
    let mut segments: Vec<&str> = Vec::new();
    if !absolute {
        let base = base_part.trim_start_matches('/');
        if let Some((dir, _)) = base.rsplit_once('/') {
            segments.extend(dir.split('/').filter(|s| !s.is_empty()));
        }
    }
    for seg in normalized.trim_start_matches('/').split('/') {
        match seg {
            "" | "." => {},
            ".." => {
                segments.pop()?;
            },
            other => segments.push(other),
        }
    }
    if segments.is_empty() {
        return None;
    }
    Some(segments.join("/"))
}

/// 非 ZIP 且为 OLE 复合文档时给出更准确的分类（加密 PPTX / 旧版 .ppt）。
fn classify_ole(path: &str) -> QuickLookError {
    let mut buf = Vec::new();
    if let Ok(file) = File::open(path) {
        let _ = file.take(1024 * 1024).read_to_end(&mut buf);
    }
    let contains_utf16 = |needle: &str| {
        let encoded: Vec<u8> = needle
            .encode_utf16()
            .flat_map(|unit| unit.to_le_bytes())
            .collect();
        !encoded.is_empty() && buf.windows(encoded.len()).any(|w| w == encoded.as_slice())
    };
    if contains_utf16("EncryptedPackage") || contains_utf16("EncryptionInfo") {
        return QuickLookError::PptxEncrypted;
    }
    if contains_utf16("PowerPoint Document") {
        return QuickLookError::PptxParse(
            "检测到旧版 PPT（二进制）文件，当前读取模块仅支持 PPTX".to_string(),
        );
    }
    QuickLookError::PptxParse(
        "文件为 OLE 复合文档（可能为加密演示文稿或旧版 .ppt），暂不支持预览".to_string(),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MediaKind {
    /// WebView2 可直接渲染的位图或 SVG，保持原样。
    Browser,
    /// 浏览器不支持的矢量图（EMF/WMF），转成 SVG。
    Vector,
    /// 浏览器不支持的位图（如 TIFF），转成 WebP。
    Raster,
}

fn media_extension(part: &str) -> String {
    part.rsplit('/')
        .next()
        .and_then(|name| name.rsplit_once('.'))
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .unwrap_or_default()
}

fn sniff_media_kind(bytes: &[u8]) -> Option<MediaKind> {
    const BROWSER_MAGIC: &[&[u8]] = &[
        b"\x89PNG\r\n\x1a\n",
        b"\xFF\xD8\xFF",
        b"GIF87a",
        b"GIF89a",
        b"BM",
        b"\x00\x00\x01\x00",
    ];
    if BROWSER_MAGIC.iter().any(|magic| bytes.starts_with(magic)) {
        return Some(MediaKind::Browser);
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some(MediaKind::Browser);
    }
    if bytes.len() >= 12
        && &bytes[4..8] == b"ftyp"
        && (&bytes[8..12] == b"avif" || &bytes[8..12] == b"avis")
    {
        return Some(MediaKind::Browser);
    }
    if bytes.len() >= 44 && &bytes[40..44] == b" EMF" {
        return Some(MediaKind::Vector);
    }
    if bytes.starts_with(&[0xD7, 0xCD, 0xC6, 0x9A]) || bytes.starts_with(&[0x01, 0x00, 0x09, 0x00])
    {
        return Some(MediaKind::Vector);
    }
    let prefix = &bytes[..bytes.len().min(2048)];
    let text = String::from_utf8_lossy(prefix);
    let trimmed = text.trim_start_matches('\u{feff}').trim_start();
    if trimmed.starts_with('<') && trimmed.to_ascii_lowercase().contains("<svg") {
        return Some(MediaKind::Browser);
    }
    None
}

fn classify_media(part: &str, bytes: &[u8]) -> MediaKind {
    match media_extension(part).as_str() {
        "emf" | "wmf" => return MediaKind::Vector,
        "png" | "jpg" | "jpeg" | "jfif" | "pjpeg" | "pjp" | "gif" | "bmp" | "webp" | "svg"
        | "ico" | "avif" => return MediaKind::Browser,
        "tif" | "tiff" => return MediaKind::Raster,
        _ => {},
    }
    sniff_media_kind(bytes).unwrap_or(MediaKind::Raster)
}

const PPTX_CACHE_VERSION: &[u8] = b"pptx-source-v1";
const MEDIA_CACHE_VERSION: &[u8] = b"pptx-media-v1";

fn convert_metafile_to_svg(bytes: &[u8]) -> std::result::Result<Vec<u8>, String> {
    emf_core::converter::convert_to_svg(bytes).map_err(|e| e.to_string())
}

fn convert_raster_to_webp(bytes: &[u8]) -> std::result::Result<Vec<u8>, String> {
    let reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| format!("识别图片格式失败: {e}"))?;
    let image = reader.decode().map_err(|e| format!("解码图片失败: {e}"))?;
    let rgba = image.to_rgba8();
    let mut out = Vec::new();
    let encoder = image::codecs::webp::WebPEncoder::new_lossless(&mut out);
    rgba.write_with_encoder(encoder)
        .map_err(|e| format!("编码 WebP 失败: {e}"))?;
    Ok(out)
}

/// 解码 XML 部件字节：支持 UTF-8（含 BOM）与 UTF-16 LE/BE（BOM 或无 BOM 的 `<'` 起始）。
fn decode_xml_text(bytes: &[u8], part: &str) -> Result<String> {
    let invalid_utf8 = |e: std::string::FromUtf8Error| {
        QuickLookError::PptxParse(format!("部件编码无效 ({part}): {e}"))
    };
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8(rest.to_vec()).map_err(invalid_utf8);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return decode_utf16(rest, true, part);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return decode_utf16(rest, false, part);
    }
    if bytes.len() >= 2 && bytes[0] == b'<' && bytes[1] == 0 {
        return decode_utf16(bytes, true, part);
    }
    if bytes.len() >= 2 && bytes[0] == 0 && bytes[1] == b'<' {
        return decode_utf16(bytes, false, part);
    }
    String::from_utf8(bytes.to_vec()).map_err(invalid_utf8)
}

fn decode_utf16(bytes: &[u8], little_endian: bool, part: &str) -> Result<String> {
    if !bytes.len().is_multiple_of(2) {
        return Err(QuickLookError::PptxParse(format!(
            "部件编码无效 ({part}): UTF-16 字节数为奇数"
        )));
    }
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            if little_endian {
                u16::from_le_bytes(*pair)
            } else {
                u16::from_be_bytes(*pair)
            }
        })
        .collect();
    String::from_utf16(&units)
        .map_err(|e| QuickLookError::PptxParse(format!("部件编码无效 ({part}): {e}")))
}

pub(crate) struct Package {
    archive: ZipArchive<File>,
    part_index: HashMap<String, String>,
    rels_cache: HashMap<String, Relationships>,
    cache_dir: PathBuf,
    total_read: u64,
    limits: PptxLimits,
    extracted: HashMap<String, String>,
    media_sizes: HashMap<String, Option<PptxImageSize>>,
}

impl Package {
    pub fn open(path: &str, limits: PptxLimits) -> Result<Self> {
        let mut head = [0u8; 8];
        {
            let mut probe = File::open(path)
                .map_err(|e| QuickLookError::Io(format!("打开演示文稿失败 ({path}): {e}")))?;
            let _ = probe.read(&mut head);
        }
        if head == [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1] {
            return Err(classify_ole(path));
        }

        let file = File::open(path)
            .map_err(|e| QuickLookError::Io(format!("打开演示文稿失败 ({path}): {e}")))?;
        let archive = ZipArchive::new(file)
            .map_err(|e| QuickLookError::PptxParse(format!("不是有效的 PPTX 压缩包: {e}")))?;
        if archive.len() > limits.max_entries {
            return Err(QuickLookError::PptxTooLarge);
        }
        let mut part_index = HashMap::with_capacity(archive.len());
        for name in archive.file_names() {
            part_index.insert(name.to_lowercase(), name.to_string());
        }
        let source_digest = content_hash(path)?;
        let source_key = cache_key(&[PPTX_CACHE_VERSION, &source_digest]);
        let cache_dir = CacheDir::new("quicklook_pptx").file_path(source_key);
        Ok(Self {
            archive,
            part_index,
            rels_cache: HashMap::new(),
            cache_dir,
            total_read: 0,
            limits,
            extracted: HashMap::new(),
            media_sizes: HashMap::new(),
        })
    }

    pub fn read_part(&mut self, part: &str) -> Result<Option<Vec<u8>>> {
        let max_bytes = self.limits.max_entry_bytes;
        self.read_part_limited(part, max_bytes)
    }

    fn read_part_limited(&mut self, part: &str, max_bytes: u64) -> Result<Option<Vec<u8>>> {
        let key = part.trim_start_matches('/').to_lowercase();
        let Some(actual) = self.part_index.get(&key).cloned() else {
            return Ok(None);
        };
        let cap = max_bytes.min(self.limits.max_entry_bytes);
        let mut entry = self
            .archive
            .by_name(&actual)
            .map_err(|e| QuickLookError::PptxParse(format!("读取部件失败 ({part}): {e}")))?;
        if entry.size() > cap {
            return Err(QuickLookError::PptxTooLarge);
        }
        let mut buf = Vec::new();
        (&mut entry)
            .take(cap.saturating_add(1))
            .read_to_end(&mut buf)
            .map_err(|e| QuickLookError::PptxParse(format!("解压部件失败 ({part}): {e}")))?;
        if buf.len() as u64 > cap {
            return Err(QuickLookError::PptxTooLarge);
        }
        self.total_read = self.total_read.saturating_add(buf.len() as u64);
        if self.total_read > self.limits.max_total_uncompressed {
            return Err(QuickLookError::PptxTooLarge);
        }
        Ok(Some(buf))
    }

    pub fn read_text(&mut self, part: &str) -> Result<Option<String>> {
        let max_xml = self.limits.max_xml_bytes;
        let Some(bytes) = self.read_part_limited(part, max_xml)? else {
            return Ok(None);
        };
        if bytes.len() as u64 > max_xml {
            return Err(QuickLookError::PptxTooLarge);
        }
        Ok(Some(decode_xml_text(&bytes, part)?))
    }

    pub fn rels(&mut self, part: &str) -> Relationships {
        let rels_part = rels_part_for(part);
        if let Some(cached) = self.rels_cache.get(&rels_part) {
            return cached.clone();
        }
        let rels = match self.read_text(&rels_part) {
            Ok(Some(text)) => parse_relationships(&text, &rels_part),
            Ok(None) => Relationships::default(),
            Err(e) => {
                log::warn!("[pptx] 读取关系失败 ({rels_part}): {e}");
                Relationships::default()
            },
        };
        self.rels_cache.insert(rels_part, rels.clone());
        rels
    }

    pub fn resolve_rel(&self, base_part: &str, rel: &Relationship) -> Option<String> {
        if rel.external {
            return None;
        }
        resolve_target(base_part, &rel.target)
    }

    /// 提取媒体部件到 `%TEMP%/quicklook_pptx/<source_digest>/`，返回缓存绝对路径。
    /// 浏览器不支持的矢量图（EMF/WMF）转 SVG，不支持的位图（TIFF 等）转 WebP。
    /// 缓存文件按媒体内容的 BLAKE3 摘要命名，避免同名/同路径媒体冲突并支持内容去重。
    pub fn extract_media(&mut self, part: &str) -> Result<String> {
        let key = part.trim_start_matches('/').to_string();
        if let Some(path) = self.extracted.get(&key) {
            return Ok(path.clone());
        }
        let Some(bytes) = self.read_part(&key)? else {
            return Err(QuickLookError::PptxParse(format!("缺少媒体部件: {key}")));
        };
        let kind = classify_media(&key, &bytes);
        let ext = match kind {
            MediaKind::Browser => {
                let ext = media_extension(&key);
                if ext.is_empty() {
                    "bin".to_string()
                } else {
                    ext
                }
            },
            MediaKind::Vector => "svg".to_string(),
            MediaKind::Raster => "webp".to_string(),
        };
        let kind_tag: &[u8] = match kind {
            MediaKind::Browser => b"browser",
            MediaKind::Vector => b"vector",
            MediaKind::Raster => b"raster",
        };
        let digest = cache_key(&[MEDIA_CACHE_VERSION, kind_tag, ext.as_bytes(), &bytes]);
        let file_name = format!("{digest}.{ext}");
        std::fs::create_dir_all(&self.cache_dir)
            .map_err(|e| QuickLookError::Io(format!("创建演示文稿缓存目录失败: {e}")))?;
        let path = self.cache_dir.join(&file_name);
        if !path.starts_with(&self.cache_dir) {
            return Err(QuickLookError::PptxParse("媒体路径越界".to_string()));
        }
        let out = path.to_string_lossy().to_string();
        if path.exists() {
            let size = match kind {
                MediaKind::Browser => image_dimensions_from_bytes(&bytes),
                MediaKind::Vector | MediaKind::Raster => probe_image_dimensions(&out),
            };
            self.extracted.insert(key.clone(), out.clone());
            self.media_sizes.insert(key, size);
            return Ok(out);
        }
        let converted = match kind {
            MediaKind::Browser => None,
            MediaKind::Vector => Some(convert_metafile_to_svg(&bytes).map_err(|e| {
                QuickLookError::PptxParse(format!("矢量图转 SVG 失败 ({key}): {e}"))
            })?),
            MediaKind::Raster => Some(convert_raster_to_webp(&bytes).map_err(|e| {
                QuickLookError::PptxParse(format!("位图转 WebP 失败 ({key}): {e}"))
            })?),
        };
        let data = converted.as_deref().unwrap_or(bytes.as_slice());
        let size = image_dimensions_from_bytes(data);
        write_atomic(&path, data)
            .map_err(|e| QuickLookError::Io(format!("保存媒体缓存失败: {e}")))?;
        self.extracted.insert(key.clone(), out.clone());
        self.media_sizes.insert(key, size);
        Ok(out)
    }

    /// 返回已提取媒体的固有像素尺寸（基于原始/转换后的媒体字节缓存）。
    pub fn extracted_media_size(&self, part: &str) -> Option<PptxImageSize> {
        let key = part.trim_start_matches('/').to_string();
        self.media_sizes.get(&key).copied().flatten()
    }
}

/// 读取已提取媒体文件的固有像素尺寸（PNG/JPEG/GIF/BMP/WebP/SVG）。
pub(crate) fn probe_image_dimensions(path: &str) -> Option<PptxImageSize> {
    let bytes = std::fs::read(path).ok()?;
    image_dimensions_from_bytes(&bytes)
}

fn image_dimensions_from_bytes(bytes: &[u8]) -> Option<PptxImageSize> {
    let size = if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        png_size(bytes)
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        gif_size(bytes)
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        jpeg_size(bytes)
    } else if bytes.starts_with(b"BM") {
        bmp_size(bytes)
    } else if bytes.len() >= 16 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        webp_size(bytes)
    } else if looks_like_svg(bytes) {
        svg_size(bytes)
    } else {
        None
    }?;
    (size.w_px > 0.0 && size.h_px > 0.0).then_some(size)
}

fn png_size(bytes: &[u8]) -> Option<PptxImageSize> {
    if bytes.len() < 24 {
        return None;
    }
    let w = u32::from_be_bytes(bytes[16..20].try_into().ok()?) as f64;
    let h = u32::from_be_bytes(bytes[20..24].try_into().ok()?) as f64;
    Some(PptxImageSize { w_px: w, h_px: h })
}

fn gif_size(bytes: &[u8]) -> Option<PptxImageSize> {
    if bytes.len() < 10 {
        return None;
    }
    let w = f64::from(u16::from_le_bytes([bytes[6], bytes[7]]));
    let h = f64::from(u16::from_le_bytes([bytes[8], bytes[9]]));
    Some(PptxImageSize { w_px: w, h_px: h })
}

fn jpeg_size(bytes: &[u8]) -> Option<PptxImageSize> {
    let mut i = 2usize;
    let len = bytes.len();
    while i + 1 < len {
        if bytes[i] != 0xFF {
            i += 1;
            continue;
        }
        let mut marker = bytes[i + 1];
        i += 2;
        while marker == 0xFF && i < len {
            marker = bytes[i];
            i += 1;
        }
        if matches!(marker, 0x00 | 0x01 | 0xD0..=0xD9) {
            continue;
        }
        if i + 2 > len {
            return None;
        }
        let seg_len = usize::from(u16::from_be_bytes([bytes[i], bytes[i + 1]]));
        if seg_len < 2 {
            return None;
        }
        let is_sof = matches!(
            marker,
            0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF
        );
        if is_sof {
            if i + 7 > len {
                return None;
            }
            let h = f64::from(u16::from_be_bytes([bytes[i + 3], bytes[i + 4]]));
            let w = f64::from(u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]));
            return Some(PptxImageSize { w_px: w, h_px: h });
        }
        i = i.checked_add(seg_len)?;
    }
    None
}

fn bmp_size(bytes: &[u8]) -> Option<PptxImageSize> {
    if bytes.len() < 26 {
        return None;
    }
    let header = u32::from_le_bytes(bytes[14..18].try_into().ok()?);
    let (w, h) = if header == 12 {
        (
            i32::from(u16::from_le_bytes([bytes[18], bytes[19]])),
            i32::from(u16::from_le_bytes([bytes[20], bytes[21]])),
        )
    } else {
        (
            i32::from_le_bytes(bytes[18..22].try_into().ok()?),
            i32::from_le_bytes(bytes[22..26].try_into().ok()?),
        )
    };
    Some(PptxImageSize {
        w_px: f64::from(w.unsigned_abs()),
        h_px: f64::from(h.unsigned_abs()),
    })
}

fn webp_size(bytes: &[u8]) -> Option<PptxImageSize> {
    if bytes.len() < 16 {
        return None;
    }
    match &bytes[12..16] {
        b"VP8 " => {
            if bytes.len() < 30 || bytes[23..26] != [0x9D, 0x01, 0x2A] {
                return None;
            }
            let w = f64::from(u16::from_le_bytes([bytes[26], bytes[27]]) & 0x3FFF);
            let h = f64::from(u16::from_le_bytes([bytes[28], bytes[29]]) & 0x3FFF);
            Some(PptxImageSize { w_px: w, h_px: h })
        },
        b"VP8L" => {
            if bytes.len() < 25 || bytes[20] != 0x2F {
                return None;
            }
            let bits = u32::from_le_bytes(bytes[21..25].try_into().ok()?);
            let w = f64::from((bits & 0x3FFF) + 1);
            let h = f64::from(((bits >> 14) & 0x3FFF) + 1);
            Some(PptxImageSize { w_px: w, h_px: h })
        },
        b"VP8X" => {
            if bytes.len() < 30 {
                return None;
            }
            let w = f64::from(u32::from_le_bytes([bytes[24], bytes[25], bytes[26], 0]) + 1);
            let h = f64::from(u32::from_le_bytes([bytes[27], bytes[28], bytes[29], 0]) + 1);
            Some(PptxImageSize { w_px: w, h_px: h })
        },
        _ => None,
    }
}

fn looks_like_svg(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(512)];
    let text = String::from_utf8_lossy(head);
    text.contains("<svg")
}

fn svg_size(bytes: &[u8]) -> Option<PptxImageSize> {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]);
    let lower = head.to_ascii_lowercase();
    let start = lower.find("<svg")?;
    let end = lower[start..].find('>').map(|i| start + i)?;
    let tag = &head[start..end];
    let lower_tag = tag.to_ascii_lowercase();
    let attr = |name: &str| -> Option<String> {
        let mut search_from = 0usize;
        loop {
            let idx = lower_tag[search_from..].find(name)? + search_from;
            let after = &tag[idx + name.len()..];
            let trimmed = after.trim_start();
            if let Some(rest) = trimmed.strip_prefix("=\"") {
                let value_end = rest.find('"')?;
                return Some(rest[..value_end].to_string());
            }
            if let Some(rest) = trimmed.strip_prefix("='") {
                let value_end = rest.find('\'')?;
                return Some(rest[..value_end].to_string());
            }
            search_from = idx + name.len();
        }
    };
    if let Some(view_box) = attr("viewbox") {
        let nums: Vec<f64> = view_box
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter_map(|s| s.trim().parse::<f64>().ok())
            .collect();
        if nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0 {
            return Some(PptxImageSize { w_px: nums[2], h_px: nums[3] });
        }
    }
    let parse_len = |value: String| -> Option<f64> {
        let v = value
            .trim()
            .trim_end_matches(|c: char| c.is_alphabetic() || c == '%');
        v.parse::<f64>().ok().filter(|n| *n > 0.0)
    };
    let w = attr("width").and_then(parse_len)?;
    let h = attr("height").and_then(parse_len)?;
    Some(PptxImageSize { w_px: w, h_px: h })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_relative_and_parent_targets() {
        assert_eq!(
            resolve_target("ppt/slides/slide1.xml", "../slideLayouts/slideLayout1.xml").as_deref(),
            Some("ppt/slideLayouts/slideLayout1.xml")
        );
        assert_eq!(
            resolve_target("ppt/presentation.xml", "slides/slide1.xml").as_deref(),
            Some("ppt/slides/slide1.xml")
        );
        assert_eq!(
            resolve_target("ppt/slides/slide1.xml", "/ppt/media/image1.png").as_deref(),
            Some("ppt/media/image1.png")
        );
    }

    #[test]
    fn rejects_escaping_and_external_targets() {
        assert!(resolve_target("ppt/slides/slide1.xml", "../../../etc/passwd").is_none());
        assert!(resolve_target("ppt/slides/slide1.xml", "https://example.com/a.png").is_none());
        assert!(resolve_target("ppt/slides/slide1.xml", "").is_none());
    }

    #[test]
    fn media_classification_picks_svg_for_vector_and_webp_for_raster() {
        assert_eq!(classify_media("ppt/media/a.emf", b"x"), MediaKind::Vector);
        assert_eq!(classify_media("ppt/media/a.wmf", b"x"), MediaKind::Vector);
        assert_eq!(classify_media("ppt/media/a.tiff", b"x"), MediaKind::Raster);
        assert_eq!(
            classify_media("ppt/media/a.png", b"\x89PNG\r\n\x1a\n"),
            MediaKind::Browser
        );
        assert_eq!(
            classify_media("ppt/media/a.svg", b"<svg/>"),
            MediaKind::Browser
        );
        let mut emf = vec![0u8; 48];
        emf[40..44].copy_from_slice(b" EMF");
        assert_eq!(classify_media("ppt/media/asset", &emf), MediaKind::Vector);
    }

    fn minimal_emf() -> Vec<u8> {
        let mut out = Vec::new();
        let push_u16 = |out: &mut Vec<u8>, v: u16| out.extend_from_slice(&v.to_le_bytes());
        let push_i32 = |out: &mut Vec<u8>, v: i32| out.extend_from_slice(&v.to_le_bytes());
        let push_u32 = |out: &mut Vec<u8>, v: u32| out.extend_from_slice(&v.to_le_bytes());
        push_u32(&mut out, 1); // EMR_HEADER
        push_u32(&mut out, 88);
        for v in [0, 0, 100, 100] {
            push_i32(&mut out, v);
        }
        for v in [0, 0, 10_000, 10_000] {
            push_i32(&mut out, v);
        }
        push_u32(&mut out, 0x464D_4520); // " EMF"
        push_u32(&mut out, 0x0001_0000);
        push_u32(&mut out, 108); // nBytes
        push_u32(&mut out, 2); // nRecords
        push_u16(&mut out, 1);
        push_u16(&mut out, 0);
        push_u32(&mut out, 0); // nDescription
        push_u32(&mut out, 0); // offDescription
        push_u32(&mut out, 0); // nPalEntries
        push_i32(&mut out, 1280);
        push_i32(&mut out, 720);
        push_i32(&mut out, 338);
        push_i32(&mut out, 190);
        assert_eq!(out.len(), 88);
        push_u32(&mut out, 14); // EMR_EOF
        push_u32(&mut out, 20);
        push_u32(&mut out, 0);
        push_u32(&mut out, 0);
        push_u32(&mut out, 20);
        assert_eq!(out.len(), 108);
        out
    }

    #[test]
    fn converts_emf_to_svg() {
        let svg = convert_metafile_to_svg(&minimal_emf()).expect("emf should convert to svg");
        let text = String::from_utf8_lossy(&svg);
        assert!(text.contains("<svg"), "{text}");
    }

    #[test]
    fn converts_tiff_to_webp() {
        use image::ImageEncoder;
        let image = image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 0, 0, 255]));
        let mut cursor = std::io::Cursor::new(Vec::new());
        image::codecs::tiff::TiffEncoder::new(&mut cursor)
            .write_image(image.as_raw(), 2, 2, image::ExtendedColorType::Rgba8)
            .unwrap();
        let tiff = cursor.into_inner();
        let webp = convert_raster_to_webp(&tiff).expect("tiff should convert to webp");
        assert!(webp.starts_with(b"RIFF") && &webp[8..12] == b"WEBP");
        let decoded = image::load_from_memory_with_format(&webp, image::ImageFormat::WebP).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (2, 2));
    }

    #[test]
    fn decodes_utf8_and_utf16_xml_parts() {
        assert_eq!(decode_xml_text(b"\xEF\xBB\xBF<a/>", "p").unwrap(), "<a/>");
        let text = "<a:主题/>";
        let mut le = vec![0xFF, 0xFE];
        for u in text.encode_utf16() {
            le.extend_from_slice(&u.to_le_bytes());
        }
        assert_eq!(decode_xml_text(&le, "p").unwrap(), text);
        let mut be = vec![0xFE, 0xFF];
        for u in text.encode_utf16() {
            be.extend_from_slice(&u.to_be_bytes());
        }
        assert_eq!(decode_xml_text(&be, "p").unwrap(), text);

        let mut le_no_bom = Vec::new();
        for u in "<a/>".encode_utf16() {
            le_no_bom.extend_from_slice(&u.to_le_bytes());
        }
        assert_eq!(decode_xml_text(&le_no_bom, "p").unwrap(), "<a/>");
        let mut be_no_bom = Vec::new();
        for u in "<a/>".encode_utf16() {
            be_no_bom.extend_from_slice(&u.to_be_bytes());
        }
        assert_eq!(decode_xml_text(&be_no_bom, "p").unwrap(), "<a/>");

        assert!(decode_xml_text(&[0xFF, 0xFE, 0x41], "p").is_err());
        assert!(decode_xml_text(&[0xFF, 0x00], "p").is_err());
    }

    #[test]
    fn rels_path_layout() {
        assert_eq!(
            rels_part_for("ppt/slides/slide1.xml"),
            "ppt/slides/_rels/slide1.xml.rels"
        );
        assert_eq!(rels_part_for(""), "_rels/.rels");
    }

    fn assert_size(size: Option<PptxImageSize>, w: f64, h: f64) {
        let size = size.expect("dimensions");
        assert_eq!((size.w_px, size.h_px), (w, h));
    }

    #[test]
    fn probes_common_image_dimensions() {
        let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        png.extend_from_slice(&[0; 8]);
        png.extend_from_slice(&640u32.to_be_bytes());
        png.extend_from_slice(&480u32.to_be_bytes());
        assert_size(image_dimensions_from_bytes(&png), 640.0, 480.0);

        let mut gif = b"GIF89a".to_vec();
        gif.extend_from_slice(&320u16.to_le_bytes());
        gif.extend_from_slice(&200u16.to_le_bytes());
        gif.extend_from_slice(&[0; 4]);
        assert_size(image_dimensions_from_bytes(&gif), 320.0, 200.0);

        let jpeg = [
            0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x11, 0x08, 0x00, 0x20, 0x00, 0x30, 0x03, 0x01, 0x22,
            0x00, 0x02, 0x11, 0x01, 0x03, 0x11, 0x01,
        ];
        assert_size(image_dimensions_from_bytes(&jpeg), 48.0, 32.0);

        let mut bmp = b"BM".to_vec();
        bmp.extend_from_slice(&[0; 12]);
        bmp.extend_from_slice(&40u32.to_le_bytes());
        bmp.extend_from_slice(&800i32.to_le_bytes());
        bmp.extend_from_slice(&(-600i32).to_le_bytes());
        assert_size(image_dimensions_from_bytes(&bmp), 800.0, 600.0);

        let mut webp = b"RIFF".to_vec();
        webp.extend_from_slice(&[0; 4]);
        webp.extend_from_slice(b"WEBP");
        webp.extend_from_slice(b"VP8L");
        webp.extend_from_slice(&[0; 4]);
        webp.push(0x2F);
        let bits: u32 = (9u32 - 1) | ((5u32 - 1) << 14);
        webp.extend_from_slice(&bits.to_le_bytes());
        webp.extend_from_slice(&[0; 4]);
        assert_size(image_dimensions_from_bytes(&webp), 9.0, 5.0);

        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 90"></svg>"#;
        assert_size(image_dimensions_from_bytes(svg), 120.0, 90.0);
        assert!(image_dimensions_from_bytes(b"not an image").is_none());
    }

    #[test]
    fn read_text_rejects_oversized_xml_before_decompression() {
        use std::io::Write;

        use zip::write::SimpleFileOptions;

        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file("ppt/presentation.xml", SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&vec![b'x'; 2048]).unwrap();
        let bytes = writer.finish().unwrap().into_inner();
        let path = std::env::temp_dir().join(format!(
            "quicklook-pptx-xml-cap-{}-{}.zip",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::write(&path, bytes).unwrap();

        let limits = PptxLimits {
            max_xml_bytes: 1024,
            max_entry_bytes: 4096,
            ..PptxLimits::default()
        };
        let mut pkg = Package::open(&path.to_string_lossy(), limits).unwrap();
        let err = pkg.read_text("ppt/presentation.xml").unwrap_err();
        assert!(matches!(err, QuickLookError::PptxTooLarge));
        assert_eq!(
            pkg.total_read, 0,
            "oversized XML should be rejected before decompression"
        );

        let _ = std::fs::remove_file(&path);
    }
}
