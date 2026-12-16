use lofty::prelude::{AudioFile, ItemKey, TaggedFileExt};
use lofty::read_from_path;
use std::path::Path;

use quicklook_error::QuickLookError;

#[allow(unused)]
#[derive(Debug, serde::Serialize)]
pub struct MusicInfo {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration: Option<u64>,  // 秒
    pub bitrate: Option<u32>,   // kbps
    pub cover: Option<Vec<u8>>, // 图片二进制
}

#[allow(unused)]
pub fn read_music_info<P: AsRef<Path>>(path: P) -> Option<MusicInfo> {
    let tagged_file = match read_from_path(&path) {
        Ok(t) => t,
        Err(e) => {
            log::error!("audio metadata read failed: {:?}: {}", path.as_ref(), e);
            return None;
        },
    };

    // 标签
    let tag = TaggedFileExt::primary_tag(&tagged_file);

    // 音频属性
    let props = AudioFile::properties(&tagged_file);

    // 提取封面（APIC / covr 等）
    let cover = tag.and_then(|t| t.pictures().first().map(|pic| pic.data().to_vec()));
    let title = tag.and_then(|t| t.get_string(ItemKey::TrackTitle).map(|s| s.to_string()));
    let artist = tag.and_then(|t| t.get_string(ItemKey::TrackArtist).map(|s| s.to_string()));
    let album = tag.and_then(|t| t.get_string(ItemKey::AlbumTitle).map(|s| s.to_string()));
    let music_info = MusicInfo {
        title,
        artist,
        album,
        duration: Some(props.duration().as_secs()),
        bitrate: props.audio_bitrate(), // lofty 已返回 kbps，无需换算
        cover,
    };
    log::info!("audio metadata: {:?}", music_info);
    Some(music_info)
}

#[allow(unused)]
#[derive(Debug, serde::Serialize)]
pub struct LrcLine {
    pub timestamp: u64, // 毫秒
    pub text: String,
}

#[allow(unused)]
#[derive(Debug, serde::Serialize)]
pub struct Lrc {
    pub title: Option<String>,
    pub offset: Option<i64>,
    pub content: Vec<LrcLine>,
}

#[allow(unused)]
pub fn parse_lrc(path: &str) -> Result<Lrc, QuickLookError> {
    let lrc_content = match std::fs::read_to_string(path) {
        Ok(content) => content,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // 歌词文件不存在时返回空 Lrc，避免前端预览流程中断
            return Ok(Lrc {
                title: None,
                offset: None,
                content: Vec::new(),
            });
        },
        Err(e) => return Err(QuickLookError::Io(e.to_string())),
    };
    let mut lrc = Lrc {
        title: None,
        offset: None,
        content: Vec::new(),
    };

    for line in lrc_content.lines() {
        let line = line.trim();
        // 匹配标题
        if line.starts_with("[ti:") {
            let title = line
                .trim_start_matches("[ti:")
                .trim_end_matches(']')
                .trim()
                .to_string();
            lrc.title = Some(title);
            continue;
        }
        // 匹配偏移
        if line.starts_with("[offset:") {
            if let Ok(offset) = line
                .trim_start_matches("[offset:")
                .trim_end_matches(']')
                .trim()
                .parse::<i64>()
            {
                lrc.offset = Some(offset);
            }
            continue;
        }

        // 一行可以带多个时间标签，例如 `[00:01.00][01:02.50]副歌`，
        // 每个标签都对应一条歌词；歌词正文是最后一个标签之后的内容。
        let mut rest = line;
        let mut timestamps = Vec::new();
        while let Some(stripped) = rest.strip_prefix('[') {
            let Some((time_part, after)) = stripped.split_once(']') else {
                break;
            };
            let Some(timestamp) = parse_timestamp(time_part) else {
                break;
            };
            timestamps.push(timestamp);
            rest = after;
        }
        if timestamps.is_empty() {
            continue;
        }

        let lyric_text = rest.trim().to_string();
        for timestamp in timestamps {
            lrc.content
                .push(LrcLine { timestamp, text: lyric_text.clone() });
        }
    }
    lrc.content.sort_by_key(|k| k.timestamp);
    Ok(lrc)
}

/// 解析 `mm:ss` / `mm:ss.xx` 形式的时间标签，失败返回 `None`
fn parse_timestamp(time_part: &str) -> Option<u64> {
    let (min_str, sec_str) = time_part.split_once(':')?;
    let min = min_str.parse::<u64>().ok()?;
    let sec = sec_str.parse::<f64>().ok()?;
    if !sec.is_finite() || sec < 0.0 {
        return None;
    }
    Some(min * 60_000 + (sec * 1000.0) as u64)
}
