pub mod archive;
pub mod audio;
pub mod book;
pub mod document;
pub mod image;
pub mod pdf;
pub mod system;
pub mod upgrade;
pub mod video;

pub use archive::{archive, archive_is_password_protected};
pub use audio::{parse_lrc, read_audio_info};
pub use book::{get_epub_chapter, get_epub_info, resolve_epub_link};
pub use document::document;
pub use image::{clear_image_cache, convert_to_png};
pub use pdf::{clear_pdf_cache, get_pdf_outline, get_pdf_page_sizes, render_pdf_page};
pub use system::{
    clear_cache, get_default_program_name, get_formats, mica_state, open_upgrade, set_locale,
    set_log_level, set_mica, set_window_dark, show_open_with_dialog,
};
pub use upgrade::{UpgradeState, upgrade_cancel_download, upgrade_download_and_install};
pub use video::{
    cancel_video_conversion, check_ffmpeg, convert_video_to_hls, prepare_video_for_preview,
};
