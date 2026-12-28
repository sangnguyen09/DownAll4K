use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AuthOptions {
    pub browser: Option<String>,
    pub browser_profile: Option<String>,
    pub cookie_file: Option<String>,
    pub profile_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceRequest {
    pub url: String,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
    #[serde(default)]
    pub auth: AuthOptions,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceItem {
    pub id: String,
    pub url: String,
    pub title: String,
    pub uploader: Option<String>,
    pub uploader_id: Option<String>,
    pub channel_id: Option<String>,
    pub thumbnail: Option<String>,
    pub duration: Option<f64>,
    pub upload_date: Option<String>,
    pub extractor: Option<String>,
    pub view_count: Option<u64>,
    pub playlist_index: Option<u64>,
    pub live_status: Option<String>,
    pub availability: Option<String>,
    pub description: Option<String>,
    #[serde(default)]
    pub fallback_urls: Vec<String>,
    pub user_agent: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourcePage {
    pub title: String,
    pub source_type: String,
    pub page: u32,
    pub page_size: u32,
    pub has_more: bool,
    pub items: Vec<SourceItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubtitleTrack {
    pub language: String,
    pub name: Option<String>,
    pub automatic: bool,
    pub extensions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaDetails {
    pub item: SourceItem,
    pub description: Option<String>,
    pub webpage_url: String,
    pub formats: Vec<String>,
    pub subtitles: Vec<SubtitleTrack>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SplitOptions {
    pub enabled: bool,
    pub min_seconds: u64,
    pub max_seconds: u64,
    pub overlap_seconds: u64,
    pub suffix: String,
}

impl Default for SplitOptions {
    fn default() -> Self {
        Self {
            enabled: false,
            min_seconds: 600,
            max_seconds: 1140,
            overlap_seconds: 3,
            suffix: "P".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadOptions {
    pub output_dir: String,
    pub quality: String,
    pub advanced_format: Option<String>,
    pub audio_only: bool,
    pub audio_bitrate: Option<u32>,
    #[serde(default)]
    pub download_subtitles: bool,
    pub subtitle_languages: Vec<String>,
    pub subtitle_format: String,
    pub embed_subtitles: bool,
    #[serde(default)]
    pub download_thumbnail: bool,
    pub naming_template: String,
    pub sequence: Option<u32>,
    pub translate_to: Option<String>,
    pub trim_start: u64,
    pub trim_end: u64,
    pub normalize: bool,
    #[serde(default = "default_render_device")]
    pub render_device: String,
    pub crf: u8,
    pub remove_original: bool,
    #[serde(default)]
    pub split: SplitOptions,
    #[serde(default)]
    pub auth: AuthOptions,
    #[serde(default)]
    pub source_fallback_urls: Vec<String>,
    #[serde(default)]
    pub source_user_agent: Option<String>,
}

fn default_render_device() -> String {
    "auto".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadPreset {
    pub id: i64,
    pub name: String,
    pub options: DownloadOptions,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnqueueRequest {
    pub url: String,
    pub source_id: Option<String>,
    pub title: Option<String>,
    pub uploader: Option<String>,
    pub extractor: Option<String>,
    pub options: DownloadOptions,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: String,
    pub url: String,
    pub source_id: Option<String>,
    pub title: String,
    pub status: String,
    pub stage: String,
    pub progress: f64,
    pub speed: Option<String>,
    pub eta: Option<String>,
    pub output_path: Option<String>,
    pub error: Option<String>,
    pub options: DownloadOptions,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItem {
    pub id: i64,
    pub extractor: Option<String>,
    pub media_id: Option<String>,
    pub canonical_url: String,
    pub title: String,
    pub uploader: Option<String>,
    pub output_path: String,
    pub completed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub language: String,
    pub concurrency: usize,
    pub duplicate_policy: String,
    pub default_output_dir: String,
    /// Settings saved by 0.1.1 and earlier do not have this field.
    #[serde(default = "enabled")]
    pub auto_update_tools: bool,
}

fn enabled() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressEvent {
    pub job_id: String,
    pub progress: f64,
    pub speed: Option<String>,
    pub eta: Option<String>,
    pub downloaded_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobStateEvent {
    pub job_id: String,
    pub status: String,
    pub stage: String,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobLog {
    pub id: i64,
    pub job_id: String,
    pub level: String,
    pub message: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolVersions {
    pub yt_dlp: Option<String>,
    pub ffmpeg: Option<String>,
    pub ffprobe: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserProfile {
    pub id: String,
    pub name: String,
    pub has_cookies: bool,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapturedMedia {
    pub url: String,
    pub content_type: String,
    pub status: u16,
    pub content_length: Option<u64>,
    pub id: Option<String>,
    pub title: Option<String>,
    pub uploader: Option<String>,
    pub uploader_id: Option<String>,
    pub thumbnail: Option<String>,
    pub duration: Option<f64>,
    pub upload_date: Option<String>,
    pub extractor: Option<String>,
    pub view_count: Option<u64>,
    pub playlist_index: Option<u64>,
    pub description: Option<String>,
    pub webpage_url: Option<String>,
    #[serde(default)]
    pub fallback_urls: Vec<String>,
    pub user_agent: Option<String>,
}
