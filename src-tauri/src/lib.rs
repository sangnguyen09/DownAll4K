mod bilibili;
mod child_process;
mod db;
mod engine;
mod models;
mod public_error;
mod security;
mod tool_update;
mod tools;
mod update;

use crate::{
    db::{default_db_path, Database},
    engine::AppState,
    models::*,
};
use once_cell::sync::Lazy;
use regex::Regex;
use std::{
    collections::HashSet,
    fs::OpenOptions,
    path::PathBuf,
    process::Stdio,
    sync::{Arc, Mutex},
};
use tauri::{Manager, State};
use tokio::io::{AsyncBufReadExt, BufReader};
use uuid::Uuid;

type SharedState = Arc<AppState>;
type CommandResult<T> = Result<T, String>;
fn error(value: impl std::fmt::Display) -> String {
    value.to_string()
}

fn public_operation_error(context: &str, reason: impl std::fmt::Display, fallback: &str) -> String {
    let reason = reason.to_string();
    eprintln!("[{context}] {}", public_error::redact_diagnostic(&reason));
    public_error::public_code(&reason, fallback)
}

fn normalize_capture_url(value: &str) -> String {
    let trimmed = value.trim();
    let extracted = Regex::new(r#"https?://[^\s]+"#)
        .ok()
        .and_then(|pattern| pattern.find(trimmed))
        .map(|matched| matched.as_str())
        .unwrap_or(trimmed)
        .trim_end_matches([
            '.', ',', ';', ':', '!', '?', ')', ']', '}', '>', '，', '。', '；', '：', '！', '？',
            '）', '】', '》', '\'', '"',
        ]);
    if extracted.starts_with("http://") || extracted.starts_with("https://") {
        return extracted.to_string();
    }
    let lowercase = extracted.to_ascii_lowercase();
    let supported = [
        "douyin.com/",
        "www.douyin.com/",
        "v.douyin.com/",
        "v.iesdouyin.com/",
        "iesdouyin.com/",
        "live.douyin.com/",
        "webcast.amemv.com/",
    ];
    if supported.iter().any(|host| lowercase.starts_with(host)) {
        format!("https://{extracted}")
    } else {
        extracted.to_string()
    }
}

fn normalize_capture_urls(value: &str) -> Vec<String> {
    let pattern = Regex::new(r#"https?://[^\s]+"#).ok();
    let mut urls: Vec<String> = pattern
        .as_ref()
        .map(|pattern| {
            pattern
                .find_iter(value)
                .map(|matched| normalize_capture_url(matched.as_str()))
                .collect()
        })
        .unwrap_or_default();
    if urls.is_empty() {
        urls = value
            .lines()
            .map(normalize_capture_url)
            .filter(|url| !url.trim().is_empty())
            .collect();
    }
    urls.dedup();
    urls
}

fn requested_douyin_aweme_id(url: &str) -> Option<String> {
    let modal_pattern = Regex::new(r"(?:[?&])modal_id=(\d+)(?:[&#]|$)").ok()?;
    if let Some(captures) = modal_pattern.captures(url) {
        return captures.get(1).map(|value| value.as_str().to_string());
    }
    Regex::new(r"/(?:video|note|gallery|slides)/(\d+)(?:[/?#]|$)")
        .ok()?
        .captures(url)
        .and_then(|captures| captures.get(1))
        .map(|value| value.as_str().to_string())
}

fn canonical_douyin_capture_url(url: &str) -> String {
    requested_douyin_aweme_id(url)
        .map(|aweme_id| format!("https://www.douyin.com/video/{aweme_id}"))
        .unwrap_or_else(|| url.to_string())
}

fn valid_browser_profile_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 80
        && value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
}

fn browser_profile_paths(
    app: &tauri::AppHandle,
    profile_id: &str,
) -> CommandResult<(PathBuf, security::CookieStorePaths)> {
    if !valid_browser_profile_id(profile_id) {
        return Err("Invalid browser profile".into());
    }
    let app_data = app.path().app_data_dir().map_err(error)?;
    let profile = app_data.join("browser-profiles").join(profile_id);
    let cookie_plaintext = profile.join("browser-cookies.txt");
    let encrypted = profile.join("browser-cookies.txt.enc");
    Ok((
        profile,
        security::CookieStorePaths {
            plaintext: cookie_plaintext,
            encrypted,
        },
    ))
}

pub(crate) async fn resolve_browser_profile_auth(
    app: &tauri::AppHandle,
    auth: &mut AuthOptions,
) -> CommandResult<Option<security::CookieSnapshot>> {
    let Some(profile_id) = auth
        .profile_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    else {
        return Ok(None);
    };
    let (profile, cookie_paths) = browser_profile_paths(app, profile_id)?;
    OpenProfile::ensure_closed(&profile)?;
    let lease = security::CookieLease::open(cookie_paths).await?;
    repair_netscape_cookie_file(lease.plaintext_path())?;
    if lease.plaintext_path().is_file() {
        let snapshot = lease.snapshot()?;
        auth.cookie_file = Some(snapshot.path().to_string_lossy().to_string());
        eprintln!("[Browser profile] using stored cookies from profile '{profile_id}'");
        drop(lease);
        return Ok(Some(snapshot));
    }
    Ok(None)
}

static OPEN_PROFILES: Lazy<Mutex<HashSet<PathBuf>>> = Lazy::new(|| Mutex::new(HashSet::new()));

/// Marks a profile while its sign-in window is open. Its cookies are only complete, and its
/// folder only free, after the user closes the browser, so other work reports that instead of waiting.
struct OpenProfile(PathBuf);

impl OpenProfile {
    fn claim(profile: &PathBuf) -> CommandResult<Self> {
        if OPEN_PROFILES.lock().unwrap().insert(profile.clone()) {
            Ok(Self(profile.clone()))
        } else {
            Err(public_error::BROWSER_OPEN.into())
        }
    }

    fn ensure_closed(profile: &PathBuf) -> CommandResult<()> {
        if OPEN_PROFILES.lock().unwrap().contains(profile) {
            return Err(public_error::BROWSER_OPEN.into());
        }
        Ok(())
    }
}

impl Drop for OpenProfile {
    fn drop(&mut self) {
        OPEN_PROFILES.lock().unwrap().remove(&self.0);
    }
}

fn browser_profile_name(profile: &PathBuf, fallback: &str) -> String {
    std::fs::read_to_string(profile.join("profile-name.txt"))
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

fn browser_profile_item(app: &tauri::AppHandle, profile_id: &str) -> CommandResult<BrowserProfile> {
    let (profile, cookie_store) = browser_profile_paths(app, profile_id)?;
    let updated_at = std::fs::metadata(&profile)
        .ok()
        .and_then(|metadata| metadata.modified().ok())
        .map(chrono::DateTime::<chrono::Utc>::from)
        .map(|value| value.to_rfc3339());
    Ok(BrowserProfile {
        id: profile_id.to_string(),
        name: if profile_id == "default" {
            "Default".into()
        } else {
            browser_profile_name(&profile, profile_id)
        },
        has_cookies: cookie_store.has_cookies(),
        updated_at,
    })
}

fn repair_netscape_cookie_file(path: &PathBuf) -> CommandResult<bool> {
    let content = match std::fs::read_to_string(path) {
        Ok(content) => content,
        Err(reason) if reason.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(reason) => return Err(error(reason)),
    };
    let mut changed = false;
    let repaired = content
        .lines()
        .map(|line| {
            if line.starts_with('#') || line.trim().is_empty() {
                return line.to_string();
            }
            let mut fields: Vec<&str> = line.split('\t').collect();
            if fields.len() >= 7 && fields[4].parse::<i64>().is_ok_and(|expires| expires < 0) {
                fields[4] = "0";
                changed = true;
                fields.join("\t")
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    if changed {
        std::fs::write(path, format!("{repaired}\n")).map_err(error)?;
    }
    Ok(changed)
}

#[tauri::command]
async fn list_browser_profiles(app: tauri::AppHandle) -> CommandResult<Vec<BrowserProfile>> {
    let app_data = app.path().app_data_dir().map_err(error)?;
    let root = app_data.join("browser-profiles");
    std::fs::create_dir_all(&root).map_err(error)?;
    let mut profiles = vec![browser_profile_item(&app, "default")?];
    for entry in std::fs::read_dir(root).map_err(error)? {
        let entry = entry.map_err(error)?;
        if !entry.file_type().map_err(error)?.is_dir() {
            continue;
        }
        let id = entry.file_name().to_string_lossy().to_string();
        if valid_browser_profile_id(&id) && id != "default" {
            profiles.push(browser_profile_item(&app, &id)?);
        }
    }
    profiles.sort_by(|left, right| left.name.to_lowercase().cmp(&right.name.to_lowercase()));
    Ok(profiles)
}

#[tauri::command]
async fn create_browser_profile(
    name: String,
    app: tauri::AppHandle,
) -> CommandResult<BrowserProfile> {
    let name = name.trim();
    if name.is_empty() || name.len() > 64 {
        return Err("Enter a browser profile name up to 64 characters".into());
    }
    let slug: String = name
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .chars()
        .take(48)
        .collect();
    let profile_id = format!(
        "{}-{}",
        if slug.is_empty() { "profile" } else { &slug },
        &Uuid::new_v4().simple().to_string()[..8]
    );
    let (profile, _) = browser_profile_paths(&app, &profile_id)?;
    std::fs::create_dir_all(&profile).map_err(error)?;
    std::fs::write(profile.join("profile-name.txt"), name).map_err(error)?;
    browser_profile_item(&app, &profile_id)
}

#[tauri::command]
async fn delete_browser_profile(profile_id: String, app: tauri::AppHandle) -> CommandResult<()> {
    if profile_id == "default" {
        return Err("The default browser profile cannot be deleted".into());
    }
    let (profile, _) = browser_profile_paths(&app, &profile_id)?;
    OpenProfile::ensure_closed(&profile)?;
    if profile.is_dir() {
        std::fs::remove_dir_all(profile).map_err(error)?;
    }
    Ok(())
}

#[tauri::command]
async fn open_browser_profile(profile_id: String, app: tauri::AppHandle) -> CommandResult<()> {
    let (profile, cookie_paths) = browser_profile_paths(&app, &profile_id)?;
    let open_profile = OpenProfile::claim(&profile)?;
    let cookie_lease = security::CookieLease::open(cookie_paths).await?;
    std::fs::create_dir_all(&profile).map_err(error)?;
    let mut child = helper_command(&app)?
        .arg("--login-only")
        .arg("--profile")
        .arg(&profile)
        .arg("--cookie-store")
        .arg(cookie_lease.plaintext_path())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(error)?;
    // The helper prints one line once the browser window is open, or exits when it cannot open one.
    let mut opened = String::new();
    if let Some(stdout) = child.stdout.take() {
        BufReader::new(stdout)
            .read_line(&mut opened)
            .await
            .map_err(error)?;
    }
    if opened.trim() != "DA4K_BROWSER_OPEN" {
        let output = child.wait_with_output().await.map_err(error)?;
        let diagnostic = String::from_utf8_lossy(&output.stderr);
        eprintln!(
            "[Browser profile] {}",
            public_error::redact_diagnostic(&diagnostic)
        );
        return Err(public_error::browser_start_code(&diagnostic).into());
    }
    tauri::async_runtime::spawn(async move {
        let _open_profile = open_profile;
        let _cookie_lease = cookie_lease;
        let diagnostic = match child.wait_with_output().await {
            Ok(output) => String::from_utf8_lossy(&output.stderr).into_owned(),
            Err(error) => format!("browser process failed: {error}"),
        };
        eprintln!(
            "[Browser profile] {}",
            public_error::redact_diagnostic(&diagnostic)
        );
    });
    Ok(())
}

#[tauri::command]
async fn inspect_source(
    mut request: SourceRequest,
    app: tauri::AppHandle,
    state: State<'_, SharedState>,
) -> CommandResult<SourcePage> {
    let _cookie_lease = resolve_browser_profile_auth(&app, &mut request.auth)
        .await
        .map_err(|reason| {
            public_operation_error(
                "Media analysis",
                reason,
                public_error::MEDIA_ANALYSIS_FAILED,
            )
        })?;
    let paths = state
        .tools()
        .ok_or_else(|| public_error::MEDIA_ANALYSIS_FAILED.to_string())?;
    tools::inspect_source(
        &paths,
        &request.url,
        request.page.unwrap_or(1),
        request.page_size.unwrap_or(200).clamp(1, 200),
        &request.auth,
    )
    .await
    .map_err(|reason| {
        public_operation_error(
            "Media analysis",
            reason,
            public_error::MEDIA_ANALYSIS_FAILED,
        )
    })
}
#[tauri::command]
async fn load_source_page(
    request: SourceRequest,
    app: tauri::AppHandle,
    state: State<'_, SharedState>,
) -> CommandResult<SourcePage> {
    inspect_source(request, app, state).await
}
#[tauri::command]
async fn inspect_media(
    url: String,
    mut auth: AuthOptions,
    app: tauri::AppHandle,
    state: State<'_, SharedState>,
) -> CommandResult<MediaDetails> {
    let _cookie_lease = resolve_browser_profile_auth(&app, &mut auth)
        .await
        .map_err(|reason| {
            public_operation_error(
                "Media inspection",
                reason,
                public_error::MEDIA_ANALYSIS_FAILED,
            )
        })?;
    let paths = state
        .tools()
        .ok_or_else(|| public_error::MEDIA_ANALYSIS_FAILED.to_string())?;
    tools::inspect_media(&paths, &url, &auth)
        .await
        .map_err(|reason| {
            public_operation_error(
                "Media inspection",
                reason,
                public_error::MEDIA_ANALYSIS_FAILED,
            )
        })
}
#[tauri::command]
async fn enqueue_jobs(
    requests: Vec<EnqueueRequest>,
    app: tauri::AppHandle,
    state: State<'_, SharedState>,
) -> CommandResult<Vec<Job>> {
    engine::enqueue(app, state.inner().clone(), requests)
        .await
        .map_err(error)
}
#[tauri::command]
fn list_jobs(state: State<'_, SharedState>) -> CommandResult<Vec<Job>> {
    state.db.list_jobs().map_err(error)
}
#[tauri::command]
fn list_job_logs(
    job_id: String,
    limit: Option<usize>,
    state: State<'_, SharedState>,
) -> CommandResult<Vec<JobLog>> {
    state
        .db
        .list_job_logs(&job_id, limit.unwrap_or(300))
        .map_err(error)
}
#[tauri::command]
fn pause_job(id: String, state: State<'_, SharedState>) -> CommandResult<()> {
    state.control(&id, "pause");
    Ok(())
}
#[tauri::command]
fn cancel_job(id: String, state: State<'_, SharedState>) -> CommandResult<()> {
    state.control(&id, "cancel");
    Ok(())
}
#[tauri::command]
async fn resume_job(
    id: String,
    app: tauri::AppHandle,
    state: State<'_, SharedState>,
) -> CommandResult<()> {
    let job = state
        .db
        .find_job(&id)
        .map_err(error)?
        .ok_or_else(|| "Job not found".to_string())?;
    engine::resume(app, state.inner().clone(), job);
    Ok(())
}
#[tauri::command]
async fn retry_job(
    id: String,
    app: tauri::AppHandle,
    state: State<'_, SharedState>,
) -> CommandResult<()> {
    resume_job(id, app, state).await
}
#[tauri::command]
fn list_history(
    filter: Option<String>,
    state: State<'_, SharedState>,
) -> CommandResult<Vec<HistoryItem>> {
    state.db.list_history(filter.as_deref()).map_err(error)
}
#[tauri::command]
fn remove_history(id: i64, state: State<'_, SharedState>) -> CommandResult<()> {
    state.db.remove_history(id).map_err(error)
}
#[tauri::command]
fn reveal_output(path: String) -> CommandResult<()> {
    let target = PathBuf::from(path);
    if !target.exists() {
        return Err("Output no longer exists".into());
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .args(["/select,", &target.to_string_lossy()])
            .spawn()
            .map_err(error)?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .args(["-R", &target.to_string_lossy()])
            .spawn()
            .map_err(error)?;
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(target.parent().unwrap_or(&target))
            .spawn()
            .map_err(error)?;
    }
    Ok(())
}
#[tauri::command]
async fn get_settings(state: State<'_, SharedState>) -> CommandResult<Settings> {
    Ok(state.settings.read().await.clone())
}
#[tauri::command]
async fn update_settings(
    mut settings: Settings,
    state: State<'_, SharedState>,
) -> CommandResult<Settings> {
    settings.concurrency = settings.concurrency.clamp(1, 8);
    state.db.save_settings(&settings).map_err(error)?;
    state.replace_settings(settings.clone()).await;
    Ok(settings)
}

#[tauri::command]
async fn list_download_presets(
    state: State<'_, SharedState>,
) -> CommandResult<Vec<DownloadPreset>> {
    state.db.list_presets().map_err(error)
}

#[tauri::command]
async fn create_download_preset(
    name: String,
    options: DownloadOptions,
    state: State<'_, SharedState>,
) -> CommandResult<DownloadPreset> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Preset name is required".into());
    }
    state.db.create_preset(name, &options).map_err(error)
}

#[tauri::command]
async fn update_download_preset(
    id: i64,
    name: String,
    options: DownloadOptions,
    state: State<'_, SharedState>,
) -> CommandResult<DownloadPreset> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Preset name is required".into());
    }
    state.db.update_preset(id, name, &options).map_err(error)
}

#[tauri::command]
async fn delete_download_preset(id: i64, state: State<'_, SharedState>) -> CommandResult<()> {
    state.db.delete_preset(id).map_err(error)
}
/// The capture helper runs on the bundled Node.js and drives the user's own Chrome or Edge.
fn helper_command(app: &tauri::AppHandle) -> CommandResult<tokio::process::Command> {
    let node = tools::find_optional_tool(app, "node").ok_or("Node.js is missing")?;
    #[cfg(debug_assertions)]
    let directory = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../helper"));
    #[cfg(not(debug_assertions))]
    let directory = tools::resource_dir(app)
        .map_err(error)?
        .join("resources/helper");
    let script = directory.join("capture-media.mjs");
    if !script.is_file() {
        return Err("Browser capture helper is missing".into());
    }
    let mut command = child_process::tokio_command(node);
    command.arg(script);
    Ok(command)
}

#[tauri::command]
async fn capture_browser_media(
    url: String,
    quality: Option<String>,
    profile_id: Option<String>,
    app: tauri::AppHandle,
) -> CommandResult<Vec<CapturedMedia>> {
    capture_media(url, quality, profile_id, &app)
        .await
        .map_err(|reason| {
            public_operation_error(
                "Browser media capture",
                reason,
                public_error::MEDIA_CAPTURE_FAILED,
            )
        })
}

async fn capture_media(
    url: String,
    quality: Option<String>,
    profile_id: Option<String>,
    app: &tauri::AppHandle,
) -> CommandResult<Vec<CapturedMedia>> {
    let urls: Vec<String> = normalize_capture_urls(&url)
        .iter()
        .map(|url| canonical_douyin_capture_url(url))
        .collect();
    if urls.is_empty()
        || urls
            .iter()
            .any(|url| !(url.starts_with("http://") || url.starts_with("https://")))
    {
        return Err("Enter a valid http(s) URL".into());
    }
    let profile_id = profile_id.unwrap_or_else(|| "default".into());
    let (profile, cookie_paths) = browser_profile_paths(app, &profile_id)?;
    OpenProfile::ensure_closed(&profile)?;
    let cookie_lease = security::CookieLease::open(cookie_paths).await?;
    std::fs::create_dir_all(&profile).map_err(error)?;
    let output = helper_command(app)?
        .arg("--urls-json")
        .arg(serde_json::to_string(&urls).map_err(error)?)
        .arg("--profile")
        .arg(&profile)
        .arg("--cookie-store")
        .arg(cookie_lease.plaintext_path())
        .arg("--quality")
        .arg(quality.unwrap_or_else(|| "best".into()))
        .kill_on_drop(true)
        .output()
        .await
        .map_err(error)?;
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if !stderr.is_empty() {
        eprintln!(
            "[Browser capture] {}",
            public_error::redact_diagnostic(&stderr)
        );
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    match stdout
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix("DA4K_CAPTURE:"))
    {
        Some(json) => serde_json::from_str(json).map_err(error),
        None if stderr.is_empty() => Err("Media helper did not return results".into()),
        None => Err(stderr),
    }
}

#[tauri::command]
async fn test_cookie_source(
    auth: AuthOptions,
    state: State<'_, SharedState>,
) -> CommandResult<bool> {
    let paths = state
        .tools()
        .ok_or_else(|| "yt-dlp is not installed".to_string())?;
    let mut args = vec!["--simulate".to_string(), "--no-warnings".into()];
    args.extend(tools::js_runtime_args(&paths));
    args.extend(tools::auth_args(&auth));
    args.push("https://www.youtube.com/watch?v=jNQXAC9IVRw".into());
    Ok(child_process::tokio_command(&paths.yt_dlp)
        .args(args)
        .status()
        .await
        .map_err(error)?
        .success())
}
#[tauri::command]
async fn get_tool_versions(state: State<'_, SharedState>) -> CommandResult<ToolVersions> {
    Ok(tools::versions(state.tools().as_ref()).await)
}
fn prepare_download_directory(directory: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(directory)?;
    let probe = directory.join(format!(
        ".downall4k-write-test-{}-{}",
        std::process::id(),
        Uuid::new_v4().simple()
    ));
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)?;
    std::fs::remove_file(probe)
}

fn defaults(downloads: &std::path::Path) -> Settings {
    Settings {
        language: "vi".into(),
        concurrency: 3,
        duplicate_policy: "skip".into(),
        default_output_dir: downloads.join("DownAll4K").to_string_lossy().to_string(),
        auto_update_tools: true,
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let app_data = app.path().app_data_dir()?;
            std::fs::create_dir_all(&app_data)?;
            let db = Arc::new(Database::open(&default_db_path(&app_data))?);
            let downloads = app.path().download_dir()?;
            let mut settings = db.load_settings()?.unwrap_or_else(|| defaults(&downloads));
            if prepare_download_directory(std::path::Path::new(&settings.default_output_dir))
                .is_err()
            {
                settings.default_output_dir = defaults(&downloads).default_output_dir;
                prepare_download_directory(std::path::Path::new(&settings.default_output_dir))?;
            }
            db.save_settings(&settings)?;
            let tools = tools::ToolPaths::discover(&app.handle()).ok();
            app.manage(Arc::new(AppState::new(db, tools, settings)));
            tauri::async_runtime::spawn(tool_update::keep_current(app.handle().clone()));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            inspect_source,
            load_source_page,
            inspect_media,
            enqueue_jobs,
            list_jobs,
            list_job_logs,
            pause_job,
            resume_job,
            cancel_job,
            retry_job,
            list_history,
            remove_history,
            reveal_output,
            get_settings,
            update_settings,
            list_download_presets,
            create_download_preset,
            update_download_preset,
            delete_download_preset,
            list_browser_profiles,
            create_browser_profile,
            delete_browser_profile,
            open_browser_profile,
            test_cookie_source,
            capture_browser_media,
            get_tool_versions,
            tool_update::update_yt_dlp,
            update::get_app_runtime_info,
            update::check_app_update,
            update::install_app_update
        ])
        .run(tauri::generate_context!())
        .expect("error while running DownAll4K");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downloads_default_to_the_users_downloads_folder() {
        let downloads = std::path::Path::new("/home/user/Downloads");
        assert_eq!(
            PathBuf::from(defaults(downloads).default_output_dir),
            downloads.join("DownAll4K")
        );
    }

    #[test]
    fn settings_from_older_versions_keep_their_values() {
        let saved = r#"{"language":"en","concurrency":5,"duplicatePolicy":"allow","defaultOutputDir":"D:/Videos"}"#;
        let settings: Settings = serde_json::from_str(saved).unwrap();
        assert_eq!((settings.concurrency, settings.auto_update_tools), (5, true));
    }

    #[test]
    fn normalizes_douyin_share_text_and_short_links() {
        assert_eq!(
            normalize_capture_url("5.88 复制打开抖音 https://v.douyin.com/AbCdEf/ 看视频！"),
            "https://v.douyin.com/AbCdEf/"
        );
        assert_eq!(
            normalize_capture_url("v.douyin.com/AbCdEf/"),
            "https://v.douyin.com/AbCdEf/"
        );
        assert_eq!(
            normalize_capture_url("https://www.douyin.com/video/1234567890。"),
            "https://www.douyin.com/video/1234567890"
        );
    }

    #[test]
    fn modal_id_has_priority_over_vid() {
        let url = "https://www.douyin.com/user/example?from_tab_name=main&modal_id=7661718994977557800&vid=7652733538512555300";
        assert_eq!(
            requested_douyin_aweme_id(url).as_deref(),
            Some("7661718994977557800")
        );
        assert_eq!(
            canonical_douyin_capture_url(url),
            "https://www.douyin.com/video/7661718994977557800"
        );
    }

    #[test]
    fn user_vid_parameter_does_not_replace_channel_url() {
        let url = "https://www.douyin.com/user/MS4wLjABAAAAExample?from_tab_name=main&vid=7652733538512555300";
        assert_eq!(requested_douyin_aweme_id(url), None);
        assert_eq!(canonical_douyin_capture_url(url), url);
    }

    #[test]
    fn normalizes_multiple_capture_urls() {
        let urls = normalize_capture_urls(
            "https://www.douyin.com/video/111\nhttps://www.douyin.com/video/222",
        );
        assert_eq!(urls.len(), 2);
        assert_eq!(urls[0], "https://www.douyin.com/video/111");
        assert_eq!(urls[1], "https://www.douyin.com/video/222");
    }

    #[test]
    fn a_profile_is_busy_until_its_browser_closes() {
        let profile = PathBuf::from("profiles/busy-test");
        let open = OpenProfile::claim(&profile).unwrap();
        assert_eq!(
            OpenProfile::ensure_closed(&profile).unwrap_err(),
            public_error::BROWSER_OPEN
        );
        assert!(OpenProfile::claim(&profile).is_err());
        drop(open);
        assert!(OpenProfile::ensure_closed(&profile).is_ok());
    }

    #[test]
    fn validates_browser_profile_ids() {
        assert!(valid_browser_profile_id("douyin-main_01"));
        assert!(!valid_browser_profile_id("../douyin"));
        assert!(!valid_browser_profile_id("douyin/profile"));
    }

    #[test]
    fn repairs_negative_netscape_cookie_expiry() {
        let path = std::env::temp_dir().join(format!("downall4k-cookie-{}.txt", Uuid::new_v4()));
        std::fs::write(
            &path,
            "# Netscape HTTP Cookie File\n.douyin.com\tTRUE\t/\tFALSE\t-1\tttwid\tvalue\n",
        )
        .unwrap();
        assert!(repair_netscape_cookie_file(&path).unwrap());
        let repaired = std::fs::read_to_string(&path).unwrap();
        assert!(repaired.contains("\t0\tttwid\tvalue"));
        let _ = std::fs::remove_file(path);
    }
}
