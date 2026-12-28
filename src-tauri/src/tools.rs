use crate::models::{
    AuthOptions, DownloadOptions, MediaDetails, SourceItem, SourcePage, SubtitleTrack, ToolVersions,
};
use anyhow::{anyhow, Context, Result};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    env,
    path::{Path, PathBuf},
    process::Stdio,
};
use tauri::{AppHandle, Manager};

#[derive(Clone)]
pub struct ToolPaths {
    pub yt_dlp: PathBuf,
    pub ffmpeg: PathBuf,
    pub ffprobe: PathBuf,
    pub js_runtime: Option<(String, PathBuf)>,
}

impl ToolPaths {
    pub fn discover(app: &AppHandle) -> Result<Self> {
        Ok(Self {
            yt_dlp: find_tool(app, "yt-dlp")?,
            ffmpeg: find_tool(app, "ffmpeg")?,
            ffprobe: find_tool(app, "ffprobe")?,
            // Node is bundled; a Deno found on the user's PATH must not take precedence over it.
            js_runtime: find_optional_tool(app, "node")
                .map(|path| ("node".into(), path))
                .or_else(|| find_optional_tool(app, "deno").map(|path| ("deno".into(), path))),
        })
    }
}

fn names(name: &str) -> Vec<String> {
    if cfg!(windows) {
        vec![format!("{name}.exe"), name.into()]
    } else {
        vec![name.into()]
    }
}

fn find_tool(app: &AppHandle, name: &str) -> Result<PathBuf> {
    find_optional_tool(app, name)
        .ok_or_else(|| anyhow!("Missing {name}. Add it to PATH or src-tauri/resources/bin"))
}

/// Tauri resolves its folder to the `\\?\C:\...` form on Windows, and Node.js cannot open a script
/// from such a path. Every bundled file is therefore located through this function.
pub(crate) fn resource_dir(app: &AppHandle) -> tauri::Result<PathBuf> {
    app.path().resource_dir().map(|path| plain_path(&path))
}

fn plain_path(path: &Path) -> PathBuf {
    dunce::simplified(path).to_path_buf()
}

pub(crate) fn find_optional_tool(app: &AppHandle, name: &str) -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    for candidate in names(name) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("resources/bin")
            .join(&candidate);
        if path.is_file() {
            return Some(path);
        }
    }
    if let Ok(resource) = resource_dir(app) {
        for candidate in names(name) {
            let path = resource.join("resources").join("bin").join(&candidate);
            if path.is_file() {
                return Some(path);
            }
        }
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(parent) = exe.parent() {
            for candidate in names(name) {
                let path = parent.join("resources").join("bin").join(&candidate);
                if path.is_file() {
                    return Some(path);
                }
            }
        }
    }
    if let Some(paths) = env::var_os("PATH") {
        for dir in env::split_paths(&paths) {
            for candidate in names(name) {
                let path = dir.join(&candidate);
                if path.is_file() {
                    return Some(path);
                }
            }
        }
    }
    None
}

pub fn auth_args(auth: &AuthOptions) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(file) = auth.cookie_file.as_ref().filter(|v| !v.trim().is_empty()) {
        args.extend(["--cookies".into(), file.clone()]);
    } else if let Some(browser) = auth.browser.as_ref().filter(|v| !v.trim().is_empty()) {
        let value = match auth
            .browser_profile
            .as_ref()
            .filter(|v| !v.trim().is_empty())
        {
            Some(profile) => format!("{browser}:{profile}"),
            None => browser.clone(),
        };
        args.extend(["--cookies-from-browser".into(), value]);
    }
    args
}

/// yt-dlp only enables Deno by itself. Signed-in YouTube requests need a runtime for analysis too.
pub fn js_runtime_args(paths: &ToolPaths) -> Vec<String> {
    match &paths.js_runtime {
        Some((runtime, path)) => vec![
            "--js-runtimes".into(),
            format!("{runtime}:{}", path.to_string_lossy()),
        ],
        None => Vec::new(),
    }
}

async fn json_output(tool: &Path, args: &[String]) -> Result<Value> {
    let output = crate::child_process::tokio_command(tool)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .await
        .context("run yt-dlp")?;
    if !output.status.success() {
        return Err(anyhow!(String::from_utf8_lossy(&output.stderr)
            .trim()
            .to_string()));
    }
    serde_json::from_slice(&output.stdout).context("parse yt-dlp JSON")
}

fn thumbnail_url(value: &Value, id: &str) -> Option<String> {
    let url = value
        .get("thumbnail")
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| {
            value
                .get("thumbnails")
                .and_then(Value::as_array)
                .and_then(|thumbnails| {
                    thumbnails
                        .iter()
                        .filter_map(|thumbnail| {
                            let url = thumbnail.get("url")?.as_str()?;
                            let width = thumbnail.get("width").and_then(Value::as_u64).unwrap_or(0);
                            let height =
                                thumbnail.get("height").and_then(Value::as_u64).unwrap_or(0);
                            Some((width.saturating_mul(height), url))
                        })
                        .max_by_key(|(area, _)| *area)
                        .map(|(_, url)| url.to_string())
                })
        })
        .or_else(|| {
            let extractor = value
                .get("extractor_key")
                .or_else(|| value.get("ie_key"))
                .or_else(|| value.get("extractor"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_ascii_lowercase();
            (!id.is_empty() && extractor.contains("youtube"))
                .then(|| format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"))
        });
    url.map(|url| normalize_thumbnail_url(&url))
}

fn normalize_thumbnail_url(url: &str) -> String {
    if url.starts_with("//") {
        return format!("https:{url}");
    }
    if let Some(rest) = url.strip_prefix("http://") {
        let host = rest
            .split('/')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if host == "hdslb.com" || host.ends_with(".hdslb.com") {
            return format!("https://{rest}");
        }
    }
    url.to_string()
}

fn source_item(value: &Value) -> SourceItem {
    let id = value
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let url = value
        .get("webpage_url")
        .or_else(|| value.get("url"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let thumbnail = thumbnail_url(value, &id);
    SourceItem {
        id,
        title: value
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("Untitled")
            .to_string(),
        url,
        uploader: value
            .get("uploader")
            .or_else(|| value.get("channel"))
            .and_then(Value::as_str)
            .map(str::to_string),
        uploader_id: value
            .get("uploader_id")
            .and_then(Value::as_str)
            .map(str::to_string),
        channel_id: value
            .get("channel_id")
            .and_then(Value::as_str)
            .map(str::to_string),
        thumbnail,
        duration: value.get("duration").and_then(Value::as_f64),
        upload_date: value
            .get("upload_date")
            .and_then(Value::as_str)
            .map(str::to_string),
        extractor: value
            .get("extractor_key")
            .or_else(|| value.get("extractor"))
            .and_then(Value::as_str)
            .map(str::to_string),
        view_count: value.get("view_count").and_then(Value::as_u64),
        playlist_index: value.get("playlist_index").and_then(Value::as_u64),
        live_status: value
            .get("live_status")
            .and_then(Value::as_str)
            .map(str::to_string),
        availability: value
            .get("availability")
            .and_then(Value::as_str)
            .map(str::to_string),
        description: value
            .get("description")
            .and_then(Value::as_str)
            .map(str::to_string),
        fallback_urls: Vec::new(),
        user_agent: None,
    }
}

fn normalize_source_url(url: &str) -> String {
    let trimmed = url.trim();
    if let Some(url) = normalize_bilibili_id(trimmed) {
        return url;
    }

    let mut normalized = trimmed.to_string();
    let lowercase = trimmed.to_ascii_lowercase();
    if !lowercase.contains("://")
        && ["bilibili.com", "b23.tv", "bili2233.cn"]
            .iter()
            .any(|domain| has_url_domain(trimmed, domain))
    {
        normalized = format!("https://{trimmed}");
    }

    if let Some(url) = normalize_bilibili_space_root(&normalized) {
        return url;
    }

    normalize_youtube_channel_root(&normalized)
}

fn normalize_bilibili_id(value: &str) -> Option<String> {
    let lowercase = value.to_ascii_lowercase();
    let (prefix, id) = if lowercase.starts_with("bv") {
        (
            "BV",
            value.get(2..).filter(|id| {
                !id.is_empty()
                    && id
                        .chars()
                        .all(|character| character.is_ascii_alphanumeric())
            })?,
        )
    } else if lowercase.starts_with("av") {
        (
            "av",
            value.get(2..).filter(|id| {
                !id.is_empty() && id.chars().all(|character| character.is_ascii_digit())
            })?,
        )
    } else {
        for prefix in ["ep", "ss", "md", "am", "au"] {
            if let Some(id) = lowercase.strip_prefix(prefix).filter(|id| {
                !id.is_empty() && id.chars().all(|character| character.is_ascii_digit())
            }) {
                return Some(match prefix {
                    "ep" | "ss" => {
                        format!("https://www.bilibili.com/bangumi/play/{prefix}{id}")
                    }
                    "md" => format!("https://www.bilibili.com/bangumi/media/md{id}"),
                    _ => format!("https://www.bilibili.com/audio/{prefix}{id}"),
                });
            }
        }
        return None;
    };
    Some(format!("https://www.bilibili.com/video/{prefix}{id}"))
}

fn normalize_bilibili_space_root(url: &str) -> Option<String> {
    let (base, suffix) = split_url_suffix(url);
    if !has_url_domain(base, "space.bilibili.com") {
        return None;
    }
    let lowercase = base.to_ascii_lowercase();
    let host_end = lowercase.find("space.bilibili.com/")? + "space.bilibili.com".len();
    let path = base[host_end..].trim_matches('/');
    if !path.is_empty() && path.chars().all(|character| character.is_ascii_digit()) {
        Some(format!("{}/video{suffix}", base.trim_end_matches('/')))
    } else {
        None
    }
}

fn normalize_youtube_channel_root(url: &str) -> String {
    let (base, suffix) = split_url_suffix(url);
    let lowercase = base.to_ascii_lowercase();
    let Some(host_end) = lowercase
        .find("youtube.com/")
        .map(|index| index + "youtube.com".len())
    else {
        return url.to_string();
    };
    let path = base[host_end..].trim_end_matches('/');
    let segments: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    let is_channel_root = matches!(segments.as_slice(), [handle] if handle.starts_with('@'))
        || matches!(segments.as_slice(), [kind, _] if matches!(*kind, "channel" | "c" | "user"));
    if is_channel_root {
        format!("{}/videos{}", base.trim_end_matches('/'), suffix)
    } else {
        url.to_string()
    }
}

fn split_url_suffix(url: &str) -> (&str, &str) {
    url.find(['?', '#'])
        .map(|index| (&url[..index], &url[index..]))
        .unwrap_or((url, ""))
}

pub(crate) fn is_bilibili_source(url: &str) -> bool {
    let normalized = normalize_source_url(url);
    ["bilibili.com", "b23.tv", "bili2233.cn"]
        .iter()
        .any(|domain| has_url_domain(&normalized, domain))
}

fn has_url_domain(url: &str, domain: &str) -> bool {
    let without_scheme = url
        .split_once("://")
        .map(|(_, value)| value)
        .unwrap_or(url)
        .trim_start_matches('/');
    let authority = without_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default();
    let host = authority
        .rsplit('@')
        .next()
        .unwrap_or_default()
        .split(':')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    host == domain || host.ends_with(&format!(".{domain}"))
}

pub async fn inspect_source(
    paths: &ToolPaths,
    url: &str,
    page: u32,
    page_size: u32,
    auth: &AuthOptions,
) -> Result<SourcePage> {
    let start = (page.saturating_sub(1) * page_size) + 1;
    let end = start + page_size;
    let normalized_url = normalize_source_url(url);
    let mut args = vec![
        "--dump-single-json".into(),
        "--playlist-start".into(),
        start.to_string(),
        "--playlist-end".into(),
        end.to_string(),
        "--no-warnings".into(),
    ];
    if !is_bilibili_source(&normalized_url) {
        args.splice(
            1..1,
            ["--flat-playlist".to_string(), "--lazy-playlist".to_string()],
        );
    }
    args.extend(js_runtime_args(paths));
    args.extend(auth_args(auth));
    args.push(normalized_url);
    let value = json_output(&paths.yt_dlp, &args).await?;
    let entries = value.get("entries").and_then(Value::as_array);
    let mut items = entries
        .map(|rows| rows.iter().map(source_item).collect())
        .unwrap_or_else(|| vec![source_item(&value)]);
    let has_more = items.len() as u32 > page_size;
    items.truncate(page_size as usize);
    let source_type = if entries.is_some() {
        "collection"
    } else {
        "video"
    }
    .to_string();
    Ok(SourcePage {
        title: value
            .get("title")
            .or_else(|| value.get("channel"))
            .and_then(Value::as_str)
            .unwrap_or("Media source")
            .to_string(),
        source_type,
        page,
        page_size,
        has_more,
        items,
    })
}

pub async fn inspect_media(
    paths: &ToolPaths,
    url: &str,
    auth: &AuthOptions,
) -> Result<MediaDetails> {
    let mut args = vec![
        "--dump-single-json".into(),
        "--no-playlist".into(),
        "--no-warnings".into(),
    ];
    args.extend(js_runtime_args(paths));
    args.extend(auth_args(auth));
    args.push(url.into());
    let value = json_output(&paths.yt_dlp, &args).await?;
    let item = source_item(&value);
    let formats = value
        .get("formats")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(|f| {
                    let id = f.get("format_id")?.as_str()?;
                    let resolution = f.get("resolution").and_then(Value::as_str).unwrap_or("");
                    let ext = f.get("ext").and_then(Value::as_str).unwrap_or("");
                    Some(format!("{id} Â· {resolution} Â· {ext}"))
                })
                .collect()
        })
        .unwrap_or_default();
    let mut subtitles = Vec::new();
    for (automatic, key) in [(false, "subtitles"), (true, "automatic_captions")] {
        if let Some(map) = value.get(key).and_then(Value::as_object) {
            for (language, tracks) in map {
                let extensions: BTreeSet<String> = tracks
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|t| t.get("ext").and_then(Value::as_str).map(str::to_string))
                    .collect();
                subtitles.push(SubtitleTrack {
                    language: language.clone(),
                    name: tracks
                        .as_array()
                        .and_then(|a| a.first())
                        .and_then(|v| v.get("name"))
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    automatic,
                    extensions: extensions.into_iter().collect(),
                });
            }
        }
    }
    Ok(MediaDetails {
        webpage_url: value
            .get("webpage_url")
            .and_then(Value::as_str)
            .unwrap_or(url)
            .to_string(),
        description: value
            .get("description")
            .and_then(Value::as_str)
            .map(str::to_string),
        item,
        formats,
        subtitles,
    })
}

pub fn quality_selector(options: &DownloadOptions) -> String {
    if let Some(value) = options
        .advanced_format
        .as_ref()
        .filter(|v| !v.trim().is_empty())
    {
        return value.clone();
    }
    if options.audio_only {
        return "bestaudio/best".into();
    }
    "bestvideo+bestaudio/best".into()
}

/// Limits a quality preset by the shortest side, so 720x1280 counts as 720p just like 1280x720.
/// Sorting also keeps sources that have no matching size, or do not report one, downloadable.
pub fn quality_sort(options: &DownloadOptions) -> Option<String> {
    let has_advanced_format = options
        .advanced_format
        .as_ref()
        .is_some_and(|value| !value.trim().is_empty());
    if options.audio_only || has_advanced_format {
        return None;
    }
    options
        .quality
        .strip_suffix('p')
        .filter(|size| !size.is_empty() && size.chars().all(|digit| digit.is_ascii_digit()))
        .map(|size| format!("res:{size}"))
}

pub(crate) async fn version(path: &Path) -> Option<String> {
    reported_version(path, "--version").await
}

/// FFmpeg and FFprobe only know `-version`, and answer with a whole sentence.
async fn reported_version(path: &Path, argument: &str) -> Option<String> {
    let output = crate::child_process::tokio_command(path)
        .arg(argument)
        .output()
        .await
        .ok()?;
    version_in(&String::from_utf8_lossy(&output.stdout))
}

fn version_in(answer: &str) -> Option<String> {
    let line = answer.lines().next()?;
    let version = line.split_once(" version ").map_or(line, |(_, rest)| rest);
    version.split_whitespace().next().map(str::to_string)
}

pub async fn versions(paths: Option<&ToolPaths>) -> ToolVersions {
    match paths {
        Some(p) => ToolVersions {
            yt_dlp: version(&p.yt_dlp).await,
            ffmpeg: reported_version(&p.ffmpeg, "-version").await,
            ffprobe: reported_version(&p.ffprobe, "-version").await,
        },
        None => ToolVersions {
            yt_dlp: None,
            ffmpeg: None,
            ffprobe: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_versions_from_each_tool() {
        let ffmpeg =
            "ffmpeg version 6.1.1-essentials_build Copyright (c) 2000-2023\nbuilt with gcc";
        assert_eq!(
            version_in(ffmpeg).as_deref(),
            Some("6.1.1-essentials_build")
        );
        assert_eq!(version_in("2026.12.12\r\n").as_deref(), Some("2026.12.12"));
        assert_eq!(version_in(""), None);
    }

    /// An installed app starts the helper from a resolved path, with the Node.js it ships.
    #[test]
    fn bundled_node_runs_the_helper_from_a_resolved_path() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let node = names("node")
            .into_iter()
            .map(|name| root.join("resources/bin").join(name))
            .find(|path| path.is_file())
            .expect("run `npm run tools` first");
        let script = root
            .join("../helper/capture-media.mjs")
            .canonicalize()
            .unwrap();
        let output = std::process::Command::new(node)
            .arg(plain_path(&script))
            .arg("--self-test")
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&output.stdout).trim(),
            "DA4K_SELF_TEST:OK",
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn options(quality: &str, audio_only: bool) -> DownloadOptions {
        DownloadOptions {
            output_dir: ".".into(),
            quality: quality.into(),
            advanced_format: None,
            audio_only,
            audio_bitrate: Some(192),
            download_subtitles: false,
            subtitle_languages: vec![],
            subtitle_format: "srt".into(),
            embed_subtitles: false,
            download_thumbnail: false,
            naming_template: "{title}".into(),
            sequence: None,
            translate_to: None,
            trim_start: 0,
            trim_end: 0,
            normalize: false,
            render_device: "auto".into(),
            crf: 22,
            remove_original: false,
            split: Default::default(),
            auth: Default::default(),
            source_fallback_urls: Vec::new(),
            source_user_agent: None,
        }
    }
    #[test]
    fn selects_quality_presets() {
        assert_eq!(
            quality_selector(&options("1080p", false)),
            "bestvideo+bestaudio/best"
        );
        assert_eq!(quality_selector(&options("best", true)), "bestaudio/best");
        assert_eq!(
            quality_sort(&options("1080p", false)).as_deref(),
            Some("res:1080")
        );
        assert_eq!(quality_sort(&options("best", false)), None);
        assert_eq!(quality_sort(&options("720p", true)), None);
    }
    #[test]
    fn passes_the_bundled_js_runtime_to_yt_dlp() {
        let mut paths = ToolPaths {
            yt_dlp: "yt-dlp".into(),
            ffmpeg: "ffmpeg".into(),
            ffprobe: "ffprobe".into(),
            js_runtime: Some(("node".into(), "bin/node.exe".into())),
        };
        assert_eq!(
            js_runtime_args(&paths),
            vec!["--js-runtimes", "node:bin/node.exe"]
        );
        paths.js_runtime = None;
        assert!(js_runtime_args(&paths).is_empty());
    }
    #[test]
    fn advanced_format_overrides_the_quality_preset() {
        let mut value = options("720p", false);
        value.advanced_format = Some("18".into());
        assert_eq!(quality_selector(&value), "18");
        assert_eq!(quality_sort(&value), None);
    }
    #[test]
    fn cookie_file_takes_precedence() {
        let auth = AuthOptions {
            browser: Some("chrome".into()),
            browser_profile: None,
            cookie_file: Some("cookies.txt".into()),
            profile_id: None,
        };
        assert_eq!(auth_args(&auth), vec!["--cookies", "cookies.txt"]);
    }

    #[test]
    fn channel_roots_use_the_videos_tab() {
        assert_eq!(
            normalize_source_url("https://www.youtube.com/@example"),
            "https://www.youtube.com/@example/videos"
        );
        assert_eq!(
            normalize_source_url("https://youtube.com/channel/UC123/?view=0"),
            "https://youtube.com/channel/UC123/videos?view=0"
        );
        assert_eq!(
            normalize_source_url("https://youtube.com/user/example"),
            "https://youtube.com/user/example/videos"
        );
    }

    #[test]
    fn explicit_youtube_targets_are_unchanged() {
        for url in [
            "https://youtube.com/@example/videos",
            "https://youtube.com/@example/shorts",
            "https://youtube.com/watch?v=abc",
            "https://youtube.com/playlist?list=abc",
            "https://youtu.be/abc",
        ] {
            assert_eq!(normalize_source_url(url), url);
        }
    }

    #[test]
    fn normalizes_bilibili_ids_and_space_roots() {
        assert_eq!(
            normalize_source_url("BV1Ap421X73n"),
            "https://www.bilibili.com/video/BV1Ap421X73n"
        );
        assert_eq!(
            normalize_source_url("bv1Ap421X73n"),
            "https://www.bilibili.com/video/BV1Ap421X73n"
        );
        assert_eq!(
            normalize_source_url("AV170001"),
            "https://www.bilibili.com/video/av170001"
        );
        assert_eq!(
            normalize_source_url("ep12345"),
            "https://www.bilibili.com/bangumi/play/ep12345"
        );
        assert_eq!(
            normalize_source_url("md28223067"),
            "https://www.bilibili.com/bangumi/media/md28223067"
        );
        assert_eq!(
            normalize_source_url("space.bilibili.com/390974860?from=search"),
            "https://space.bilibili.com/390974860/video?from=search"
        );
    }

    #[test]
    fn preserves_explicit_bilibili_targets_and_page_numbers() {
        for url in [
            "https://www.bilibili.com/video/BV1dujdzrEA4?p=2",
            "https://space.bilibili.com/390974860/video",
            "https://www.bilibili.com/bangumi/play/ss12345",
            "https://b23.tv/example",
            "https://bili2233.cn/example",
        ] {
            assert_eq!(normalize_source_url(url), url);
            assert!(is_bilibili_source(url));
        }
    }

    #[test]
    fn does_not_treat_query_parameter_ids_as_bilibili_sources() {
        for url in [
            "https://example.com/watch?next=BV1Ap421X73n",
            "https://example.com/bilibili.com/video/BV1Ap421X73n",
        ] {
            assert_eq!(normalize_source_url(url), url);
            assert!(!is_bilibili_source(url));
        }
    }

    #[test]
    fn selects_largest_thumbnail_from_flat_playlist_metadata() {
        let value = serde_json::json!({
            "id": "video-id",
            "thumbnails": [
                {"url": "small.jpg", "width": 168, "height": 94},
                {"url": "large.jpg", "width": 336, "height": 188}
            ]
        });
        assert_eq!(
            thumbnail_url(&value, "video-id").as_deref(),
            Some("large.jpg")
        );
    }

    #[test]
    fn creates_youtube_thumbnail_when_metadata_has_none() {
        let value = serde_json::json!({"id": "abc123", "ie_key": "Youtube"});
        assert_eq!(
            thumbnail_url(&value, "abc123").as_deref(),
            Some("https://i.ytimg.com/vi/abc123/hqdefault.jpg")
        );
    }

    #[test]
    fn normalizes_bilibili_thumbnail_urls() {
        assert_eq!(
            normalize_thumbnail_url("//i0.hdslb.com/bfs/archive/cover.jpg"),
            "https://i0.hdslb.com/bfs/archive/cover.jpg"
        );
        assert_eq!(
            normalize_thumbnail_url("http://i1.hdslb.com/bfs/archive/cover.jpg"),
            "https://i1.hdslb.com/bfs/archive/cover.jpg"
        );
        assert_eq!(
            normalize_thumbnail_url("http://example.com/cover.jpg"),
            "http://example.com/cover.jpg"
        );
    }
}
