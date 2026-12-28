use crate::{
    bilibili,
    db::Database,
    models::*,
    tools::{self, ToolPaths},
};
use anyhow::{anyhow, Context, Result};
use chrono::Utc;
use regex::Regex;
use serde_json::Value;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, Mutex},
};
use tauri::{AppHandle, Emitter};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    sync::{RwLock, Semaphore},
    time::{sleep, Duration},
};
use uuid::Uuid;

pub struct AppState {
    pub db: Arc<Database>,
    tools: std::sync::RwLock<Option<ToolPaths>>,
    pub settings: RwLock<Settings>,
    semaphore: RwLock<Arc<Semaphore>>,
    controls: Mutex<HashMap<String, String>>,
}

impl AppState {
    pub fn new(db: Arc<Database>, tools: Option<ToolPaths>, settings: Settings) -> Self {
        let concurrency = settings.concurrency;
        Self {
            db,
            tools: std::sync::RwLock::new(tools),
            settings: RwLock::new(settings),
            semaphore: RwLock::new(Arc::new(Semaphore::new(concurrency))),
            controls: Mutex::new(HashMap::new()),
        }
    }
    pub fn tools(&self) -> Option<ToolPaths> {
        self.tools.read().unwrap().clone()
    }
    /// Applies to work that starts from now on.
    pub fn use_yt_dlp(&self, path: PathBuf) {
        if let Some(tools) = self.tools.write().unwrap().as_mut() {
            tools.yt_dlp = path;
        }
    }
    pub async fn replace_settings(&self, settings: Settings) {
        *self.semaphore.write().await = Arc::new(Semaphore::new(settings.concurrency));
        *self.settings.write().await = settings;
    }
    pub fn control(&self, id: &str, action: &str) {
        self.controls
            .lock()
            .unwrap()
            .insert(id.into(), action.into());
    }
    fn take_control(&self, id: &str) -> Option<String> {
        self.controls.lock().unwrap().remove(id)
    }
}

fn emit_state(app: &AppHandle, job: &Job, message: Option<String>) {
    let _ = app.emit(
        "job://state",
        JobStateEvent {
            job_id: job.id.clone(),
            status: job.status.clone(),
            stage: job.stage.clone(),
            message,
        },
    );
}

fn emit_log(
    app: &AppHandle,
    state: &AppState,
    job_id: &str,
    level: &str,
    message: impl AsRef<str>,
) {
    let sanitized = crate::public_error::sanitize_job_log(level, message.as_ref());
    let message = sanitized.trim();
    if message.is_empty() {
        return;
    }
    if let Ok(log) = state.db.add_job_log(job_id, level, message) {
        let _ = app.emit("job://log", log);
    }
}

fn persist(
    state: &AppState,
    job: &mut Job,
    status: &str,
    stage: &str,
    error: Option<String>,
) -> Result<()> {
    job.status = status.into();
    job.stage = stage.into();
    job.error = error;
    job.updated_at = Utc::now().to_rfc3339();
    state.db.upsert_job(job)
}

pub async fn enqueue(
    app: AppHandle,
    state: Arc<AppState>,
    requests: Vec<EnqueueRequest>,
) -> Result<Vec<Job>> {
    let mut jobs = Vec::new();
    for request in requests {
        let now = Utc::now().to_rfc3339();
        let title = request
            .title
            .clone()
            .unwrap_or_else(|| "Pending metadata".into());
        let job = Job {
            id: Uuid::new_v4().to_string(),
            url: request.url,
            source_id: request.source_id,
            title,
            status: "queued".into(),
            stage: "queued".into(),
            progress: 0.0,
            speed: None,
            eta: None,
            output_path: None,
            error: None,
            options: request.options,
            created_at: now.clone(),
            updated_at: now,
        };
        state.db.upsert_job(&job)?;
        emit_log(&app, &state, &job.id, "info", "Job added to queue");
        let _ = app.emit("job://created", &job);
        jobs.push(job.clone());
        let app_clone = app.clone();
        let state_clone = state.clone();
        tauri::async_runtime::spawn(async move {
            let job_id = job.id.clone();
            if let Err(error) = run_job(app_clone.clone(), state_clone.clone(), job).await {
                emit_log(
                    &app_clone,
                    &state_clone,
                    &job_id,
                    "error",
                    error.to_string(),
                );
            }
        });
    }
    Ok(jobs)
}

pub fn resume(app: AppHandle, state: Arc<AppState>, mut job: Job) {
    state.take_control(&job.id);
    job.status = "queued".into();
    job.stage = "queued".into();
    job.error = None;
    let _ = state.db.upsert_job(&job);
    tauri::async_runtime::spawn(async move {
        let _ = run_job(app, state, job).await;
    });
}

async fn run_job(app: AppHandle, state: Arc<AppState>, mut job: Job) -> Result<()> {
    emit_log(&app, &state, &job.id, "info", "Starting job");
    let _cookie_lease = match crate::resolve_browser_profile_auth(&app, &mut job.options.auth).await
    {
        Ok(lease) => lease,
        Err(reason) => {
            fail(&app, &state, &mut job, "probing", reason)?;
            return Ok(());
        }
    };
    let paths = match state.tools() {
        Some(v) => v,
        None => {
            persist(
                &state,
                &mut job,
                "failed",
                "probing",
                Some(crate::public_error::JOB_FAILED.into()),
            )?;
            emit_state(&app, &job, job.error.clone());
            return Ok(());
        }
    };
    let semaphore = state.semaphore.read().await.clone();
    let _permit = semaphore.acquire_owned().await?;
    if matches!(job.status.as_str(), "cancelled" | "completed") {
        return Ok(());
    }
    persist(&state, &mut job, "probing", "probing", None)?;
    emit_log(&app, &state, &job.id, "info", "Reading media metadata");
    emit_state(&app, &job, None);
    let mut details = match tools::inspect_media(&paths, &job.url, &job.options.auth).await {
        Ok(v) => v,
        Err(e) => {
            fail(&app, &state, &mut job, "probing", e.to_string())?;
            return Ok(());
        }
    };
    keep_captured_metadata(&job, &mut details.item);
    job.title = details.item.title.clone();
    emit_log(
        &app,
        &state,
        &job.id,
        "info",
        format!("Media: {}", job.title),
    );
    if state.settings.read().await.duplicate_policy == "skip"
        && state.db.is_duplicate(
            details.item.extractor.as_deref(),
            Some(&details.item.id),
            &details.webpage_url,
        )?
    {
        fail(
            &app,
            &state,
            &mut job,
            "probing",
            "Media already exists in history".into(),
        )?;
        return Ok(());
    }
    if let Some(language) = job.options.translate_to.as_ref().filter(|v| !v.is_empty()) {
        if let Ok(value) = translate_title(&job.title, language).await {
            job.title = value
        }
    }
    let output_dir = PathBuf::from(&job.options.output_dir);
    tokio::fs::create_dir_all(&output_dir).await?;
    let base_name = unique_download_name(&output_dir, &render_name(&job, &details.item));
    let template = output_dir.join(format!("{base_name}.%(ext)s"));
    let subtitle_languages =
        effective_subtitle_languages(&job.options.subtitle_languages, &details.subtitles);
    let existing_download = match job.output_path.as_deref().map(PathBuf::from) {
        Some(path) if path.is_file() && probe(&paths, &path).await.is_ok() => Some(path),
        _ => None,
    };
    let downloaded = if let Some(path) = existing_download {
        emit_log(
            &app,
            &state,
            &job.id,
            "info",
            format!("Reusing downloaded file: {}", path.display()),
        );
        path
    } else {
        if job.output_path.is_some() {
            emit_log(
                &app,
                &state,
                &job.id,
                "warn",
                "Saved download checkpoint is missing or invalid; downloading again",
            );
            job.output_path = None;
            job.progress = 0.0;
            job.speed = None;
            job.eta = None;
        }
        persist(&state, &mut job, "downloading", "downloading", None)?;
        emit_log(&app, &state, &job.id, "info", "Starting yt-dlp download");
        emit_state(&app, &job, None);
        match download(
            &app,
            &state,
            &paths,
            &mut job,
            &template,
            &subtitle_languages,
        )
        .await
        {
            Ok(v) => v,
            Err(e) => {
                let action = state.take_control(&job.id);
                let status = if action.as_deref() == Some("pause") {
                    "interrupted"
                } else if action.as_deref() == Some("cancel") {
                    "cancelled"
                } else {
                    "failed"
                };
                let error = e.to_string();
                if status == "failed" {
                    eprintln!(
                        "[Job {}] download failed: {}",
                        job.id,
                        crate::public_error::redact_diagnostic(&error)
                    );
                    emit_log(&app, &state, &job.id, "error", &error);
                }
                persist(
                    &state,
                    &mut job,
                    status,
                    "downloading",
                    if status == "failed" {
                        Some(crate::public_error::public_code(
                            &error,
                            crate::public_error::JOB_FAILED,
                        ))
                    } else {
                        None
                    },
                )?;
                emit_state(&app, &job, job.error.clone());
                return Ok(());
            }
        }
    };
    job.output_path = Some(downloaded.to_string_lossy().to_string());
    emit_log(
        &app,
        &state,
        &job.id,
        "info",
        format!("Downloaded file: {}", downloaded.display()),
    );
    state.db.upsert_job(&job)?;
    let mut bilibili_subtitles = Vec::new();
    if job.options.download_subtitles && tools::is_bilibili_source(&details.webpage_url) {
        emit_log(
            &app,
            &state,
            &job.id,
            "info",
            "Reading Bilibili subtitles with the selected profile cookies",
        );
        match bilibili::download_subtitles(
            &details.webpage_url,
            &details.item.id,
            &downloaded,
            &job.options.auth,
            &subtitle_languages,
        )
        .await
        {
            Ok(files) if files.is_empty() => emit_log(
                &app,
                &state,
                &job.id,
                "warn",
                "Bilibili returned no matching subtitles; continuing with the downloaded media",
            ),
            Ok(files) => {
                for file in &files {
                    emit_log(
                        &app,
                        &state,
                        &job.id,
                        "info",
                        format!("Subtitle saved: {}", file.display()),
                    );
                }
                bilibili_subtitles = files;
            }
            Err(error) => emit_log(
                &app,
                &state,
                &job.id,
                "warn",
                format!("Bilibili subtitle download skipped: {error}"),
            ),
        }
    }
    if job.options.embed_subtitles && !job.options.audio_only && !bilibili_subtitles.is_empty() {
        match embed_srt_subtitles(&paths, &downloaded, &bilibili_subtitles).await {
            Ok(()) => emit_log(
                &app,
                &state,
                &job.id,
                "info",
                "Bilibili subtitles embedded into the downloaded media",
            ),
            Err(error) => emit_log(
                &app,
                &state,
                &job.id,
                "warn",
                format!("Bilibili subtitle embedding skipped: {error}"),
            ),
        }
    }
    let final_files = if job.options.audio_only {
        vec![downloaded.clone()]
    } else {
        match postprocess(&app, &state, &paths, &mut job, &downloaded).await {
            Ok(v) => v,
            Err(e) => {
                fail(&app, &state, &mut job, "postprocessing", e.to_string())?;
                return Ok(());
            }
        }
    };
    let primary = final_files.first().cloned().unwrap_or(downloaded);
    probe(&paths, &primary).await?;
    job.output_path = Some(primary.to_string_lossy().to_string());
    job.progress = 100.0;
    persist(&state, &mut job, "completed", "completed", None)?;
    emit_log(
        &app,
        &state,
        &job.id,
        "info",
        format!("Completed: {}", primary.display()),
    );
    state.db.add_download(
        details.item.extractor.as_deref(),
        Some(&details.item.id),
        &details.webpage_url,
        &job.title,
        details.item.uploader.as_deref(),
        job.output_path.as_deref().unwrap_or_default(),
    )?;
    emit_state(&app, &job, None);
    let _ = app.emit("job://completed", &job);
    Ok(())
}

fn fail(
    app: &AppHandle,
    state: &AppState,
    job: &mut Job,
    stage: &str,
    error: String,
) -> Result<()> {
    eprintln!(
        "[Job {}] failed during {stage}: {}",
        job.id,
        crate::public_error::redact_diagnostic(&error)
    );
    emit_log(app, state, &job.id, "error", &error);
    let public_error = crate::public_error::public_code(&error, crate::public_error::JOB_FAILED);
    persist(state, job, "failed", stage, Some(public_error.clone()))?;
    emit_state(app, job, Some(public_error));
    let _ = app.emit("job://failed", job.clone());
    Ok(())
}

fn render_name(job: &Job, item: &SourceItem) -> String {
    let sequence = job.options.sequence.unwrap_or(1);
    let mut value = job.options.naming_template.clone();
    if value.trim().is_empty() {
        value = "{title}".into()
    }
    value = value
        .replace("{title}", &job.title)
        .replace("{id}", &item.id)
        .replace("{uploader}", item.uploader.as_deref().unwrap_or("unknown"))
        .replace(
            "{date}",
            item.upload_date.as_deref().unwrap_or("unknown-date"),
        )
        .replace("{extractor}", item.extractor.as_deref().unwrap_or("media"))
        .replace("{sequence}", &format!("{sequence:03}"));
    clean_filename(&value)
}

fn clean_filename(value: &str) -> String {
    let hashtags = Regex::new(r"#\S+").unwrap();
    let invalid = Regex::new(r#"[<>:"/\\|?*\x00-\x1F]"#).unwrap();
    let spaces = Regex::new(r"\s+").unwrap();
    let value = hashtags.replace_all(value, "");
    let value = invalid.replace_all(&value, "");
    let value = spaces
        .replace_all(&value, " ")
        .trim()
        .trim_end_matches('.')
        .to_string();
    if value.chars().count() > 180 {
        value.chars().take(180).collect()
    } else if value.is_empty() {
        "video".into()
    } else {
        value
    }
}

fn unique_download_name(output_dir: &Path, base_name: &str) -> String {
    let names: Vec<String> = std::fs::read_dir(output_dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    unique_name_from_entries(base_name, &names, Utc::now().timestamp())
}

fn unique_name_from_entries(base_name: &str, names: &[String], timestamp: i64) -> String {
    if !has_completed_media_name(base_name, names) {
        return base_name.to_string();
    }
    let timestamped = format!("{base_name}-{timestamp}");
    if !has_completed_media_name(&timestamped, names) {
        return timestamped;
    }
    let mut sequence = 2;
    loop {
        let candidate = format!("{timestamped}-{sequence}");
        if !has_completed_media_name(&candidate, names) {
            return candidate;
        }
        sequence += 1;
    }
}

fn has_completed_media_name(base_name: &str, names: &[String]) -> bool {
    const MEDIA_EXTENSIONS: &[&str] = &[
        "mp4", "mkv", "webm", "mov", "avi", "mp3", "m4a", "wav", "flac", "ogg", "opus",
    ];
    names.iter().any(|name| {
        let path = Path::new(name);
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or_default();
        let stem = path
            .file_stem()
            .and_then(|value| value.to_str())
            .unwrap_or_default();
        stem.eq_ignore_ascii_case(base_name)
            && MEDIA_EXTENSIONS
                .iter()
                .any(|media_extension| extension.eq_ignore_ascii_case(media_extension))
    })
}

async fn translate_title(title: &str, target: &str) -> Result<String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()?;
    let url = format!(
        "https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl={}&dt=t&q={}",
        urlencoding::encode(target),
        urlencoding::encode(title)
    );
    for attempt in 0..3 {
        if let Ok(response) = client.get(&url).send().await {
            if response.status().is_success() {
                let value: Value = response.json().await?;
                if let Some(parts) = value.get(0).and_then(Value::as_array) {
                    let translated = parts
                        .iter()
                        .filter_map(|v| v.get(0).and_then(Value::as_str))
                        .collect::<String>();
                    if !translated.is_empty() {
                        return Ok(translated);
                    }
                }
            }
        }
        if attempt < 2 {
            sleep(Duration::from_secs(1 << attempt)).await
        }
    }
    Err(anyhow!("translation unavailable"))
}

fn download_candidates(job: &Job) -> Vec<String> {
    let mut candidates = vec![job.url.clone()];
    for url in &job.options.source_fallback_urls {
        if !url.trim().is_empty() && !candidates.contains(url) {
            candidates.push(url.clone());
        }
    }
    candidates
}

fn is_douyin_media_url(url: &str) -> bool {
    let lowercase = url.to_ascii_lowercase();
    [
        "douyin.com/aweme/",
        "douyinvod.com/",
        "zjcdn.com/",
        "bytecdn.cn/",
        "douyinpic.com/",
        "douyincdn.com/",
        "douyinliving.com/",
    ]
    .iter()
    .any(|host| lowercase.contains(host))
}

/// A Douyin CDN link only describes itself by a random file name, so keep what was read from the page.
fn keep_captured_metadata(job: &Job, item: &mut SourceItem) {
    if !is_douyin_media_url(&job.url) {
        return;
    }
    item.title = job.title.clone();
    item.extractor = Some("Douyin".into());
    if let Some(id) = &job.source_id {
        item.id = id.clone();
    }
}

async fn download(
    app: &AppHandle,
    state: &AppState,
    paths: &ToolPaths,
    job: &mut Job,
    template: &Path,
    subtitle_languages: &[String],
) -> Result<PathBuf> {
    let candidates = download_candidates(job);
    let mut last_error = None;
    for (index, url) in candidates.iter().enumerate() {
        if index > 0 {
            emit_log(
                app,
                state,
                &job.id,
                "warn",
                format!(
                    "Retrying with Douyin CDN mirror {}/{}",
                    index + 1,
                    candidates.len()
                ),
            );
        }
        match download_from_url(app, state, paths, job, template, url, subtitle_languages).await {
            Ok(path) => return Ok(path),
            Err(error) if error.to_string().contains("job stopped") => return Err(error),
            Err(error) => {
                emit_log(
                    app,
                    state,
                    &job.id,
                    "warn",
                    format!("Download source failed: {error}"),
                );
                last_error = Some(error);
            }
        }
    }
    Err(last_error.unwrap_or_else(|| anyhow!("no download source available")))
}

async fn download_from_url(
    app: &AppHandle,
    state: &AppState,
    paths: &ToolPaths,
    job: &mut Job,
    template: &Path,
    url: &str,
    subtitle_languages: &[String],
) -> Result<PathBuf> {
    let progress = r#"download:DA4K:{"percent":"%(progress._percent_str)s","speed":"%(progress._speed_str)s","speed_bytes":%(progress.speed)j,"eta":"%(progress._eta_str)s","downloaded":%(progress.downloaded_bytes)j,"total":%(progress.total_bytes)j,"total_estimate":%(progress.total_bytes_estimate)j}"#;
    let mut args = vec![
        "--newline".into(),
        "--progress".into(),
        "--encoding".into(),
        "utf-8".into(),
        "--continue".into(),
        "--retries".into(),
        "3".into(),
        "--socket-timeout".into(),
        "30".into(),
        "--no-playlist".into(),
        "--progress-template".into(),
        progress.into(),
        "--print".into(),
        "after_move:DA4K_FILE:%(filepath)s".into(),
        "--ffmpeg-location".into(),
        paths.ffmpeg.to_string_lossy().to_string(),
        "-f".into(),
        tools::quality_selector(&job.options),
        "-o".into(),
        template.to_string_lossy().to_string(),
    ];
    if let Some(sort) = tools::quality_sort(&job.options) {
        args.extend(["-S".into(), sort]);
    }
    if tools::is_bilibili_source(url) {
        args.extend(["--http-chunk-size".into(), "4M".into()]);
        emit_log(
            app,
            state,
            &job.id,
            "info",
            "Bilibili CDN: using 4 MB ranged requests",
        );
    }
    if job.options.audio_only {
        args.extend([
            "-x".into(),
            "--audio-format".into(),
            "mp3".into(),
            "--audio-quality".into(),
            format!("{}K", job.options.audio_bitrate.unwrap_or(192)),
        ]);
    } else {
        args.extend(["--merge-output-format".into(), "mp4".into()]);
    }
    args.extend(tools::js_runtime_args(paths));
    append_companion_download_args(
        &mut args,
        &job.options,
        subtitle_languages,
        !tools::is_bilibili_source(url),
    );
    if is_douyin_media_url(url) {
        args.extend([
            "--add-header".into(),
            "Referer:https://www.douyin.com/".into(),
            "--add-header".into(),
            "Origin:https://www.douyin.com".into(),
            "--add-header".into(),
            "Accept:*/*".into(),
        ]);
        if let Some(user_agent) = job.options.source_user_agent.as_deref() {
            if !user_agent.trim().is_empty() {
                args.extend([
                    "--add-header".into(),
                    format!("User-Agent:{}", user_agent.trim()),
                ]);
            }
        }
    }
    args.extend(tools::auth_args(&job.options.auth));
    args.push(url.to_string());
    let mut child = crate::child_process::tokio_command(&paths.yt_dlp)
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let stdout = child.stdout.take().context("missing yt-dlp stdout")?;
    let stderr = child.stderr.take().context("missing yt-dlp stderr")?;
    let mut stdout_reader = BufReader::new(stdout);
    let mut stderr_reader = BufReader::new(stderr);
    let mut stdout_buffer = Vec::new();
    let mut stderr_buffer = Vec::new();
    let mut stdout_done = false;
    let mut stderr_done = false;
    let mut output = None;
    while !stdout_done || !stderr_done {
        tokio::select! {
            result = stdout_reader.read_until(b'\n', &mut stdout_buffer), if !stdout_done => {
                match result? {
                    0 => stdout_done = true,
                    _ => {
                    let line = String::from_utf8_lossy(&stdout_buffer).trim_end_matches(['\r', '\n']).to_string();
                    stdout_buffer.clear();
                    if let Some(json) = line.strip_prefix("DA4K:") {
                        if let Some(sample) = parse_download_progress(json, job.progress) {
                            job.progress = sample.percent;
                            if sample.speed.is_some() {
                                job.speed = sample.speed.clone();
                            }
                            if sample.eta.is_some() {
                                job.eta = sample.eta.clone();
                            }
                            job.updated_at = Utc::now().to_rfc3339();
                            state.db.upsert_job(job)?;
                            let _ = app.emit("job://progress", ProgressEvent {
                                job_id: job.id.clone(), progress: sample.percent, speed: job.speed.clone(), eta: job.eta.clone(),
                                downloaded_bytes: sample.downloaded_bytes,
                                total_bytes: sample.total_bytes,
                            });
                        }
                    } else if let Some(path) = line.strip_prefix("DA4K_FILE:") {
                        output = Some(PathBuf::from(path.trim()));
                        emit_log(app, state, &job.id, "info", format!("Output: {}", path.trim()));
                    } else {
                        emit_log(app, state, &job.id, "info", line);
                    }
                    }
                }
            },
            result = stderr_reader.read_until(b'\n', &mut stderr_buffer), if !stderr_done => {
                match result? {
                    0 => stderr_done = true,
                    _ => {
                    let line = String::from_utf8_lossy(&stderr_buffer).trim_end_matches(['\r', '\n']).to_string();
                    stderr_buffer.clear();
                    let level = if line.to_ascii_lowercase().contains("error") { "error" } else { "warn" };
                    emit_log(app, state, &job.id, level, line);
                    }
                }
            },
            _ = sleep(Duration::from_millis(250)) => {
                if state.controls.lock().unwrap().contains_key(&job.id) {
                    emit_log(app, state, &job.id, "warn", "Job stopped by user");
                    let _ = child.kill().await;
                    return Err(anyhow!("job stopped"));
                }
            }
        }
    }
    let status = child.wait().await?;
    if !status.success() {
        if optional_download_assets_requested(&job.options) {
            if let Some(path) = output.as_ref().filter(|path| path.is_file()) {
                if probe(paths, path).await.is_ok() {
                    emit_log(
                        app,
                        state,
                        &job.id,
                        "warn",
                        "Subtitle or thumbnail processing failed, but the downloaded media is valid; continuing",
                    );
                    return Ok(path.clone());
                }
            }
        }
        return Err(anyhow!("yt-dlp exited with {status}"));
    }
    output.ok_or_else(|| anyhow!("yt-dlp did not report output path"))
}

fn effective_subtitle_languages(selected: &[String], available: &[SubtitleTrack]) -> Vec<String> {
    if !selected.is_empty() {
        return selected.to_vec();
    }
    available
        .iter()
        .find(|track| !track.automatic)
        .or_else(|| available.first())
        .map(|track| vec![track.language.clone()])
        .unwrap_or_default()
}
fn optional_download_assets_requested(options: &DownloadOptions) -> bool {
    options.download_subtitles || options.download_thumbnail
}

fn append_companion_download_args(
    args: &mut Vec<String>,
    options: &DownloadOptions,
    subtitle_languages: &[String],
    include_subtitles: bool,
) {
    if options.download_subtitles && include_subtitles && !subtitle_languages.is_empty() {
        args.push("--write-subs".into());
        args.push("--write-auto-subs".into());
        if !subtitle_languages.is_empty() {
            args.extend(["--sub-langs".into(), subtitle_languages.join(",")]);
        }
        args.extend(["--convert-subs".into(), options.subtitle_format.clone()]);
        if options.embed_subtitles {
            args.push("--embed-subs".into())
        }
    }
    if options.download_thumbnail {
        args.push("--write-thumbnail".into());
    }
}

struct DownloadProgressSample {
    percent: f64,
    speed: Option<String>,
    eta: Option<String>,
    downloaded_bytes: Option<u64>,
    total_bytes: Option<u64>,
}

fn parse_download_progress(json: &str, previous_percent: f64) -> Option<DownloadProgressSample> {
    let normalized = json.replace(":NA", ":null");
    let value = serde_json::from_str::<Value>(&normalized).ok()?;
    let downloaded_bytes = value.get("downloaded").and_then(json_u64);
    let total_bytes = value
        .get("total")
        .and_then(json_u64)
        .or_else(|| value.get("total_estimate").and_then(json_u64));
    let percent = value
        .get("percent")
        .and_then(Value::as_str)
        .and_then(parse_percent)
        .or_else(|| match (downloaded_bytes, total_bytes) {
            (Some(downloaded), Some(total)) if total > 0 => {
                Some((downloaded as f64 / total as f64 * 100.0).clamp(0.0, 100.0))
            }
            _ => None,
        })
        .unwrap_or(previous_percent);
    let speed = value
        .get("speed_bytes")
        .and_then(Value::as_f64)
        .filter(|speed| *speed > 0.0)
        .map(|speed| format!("{:.2} MB/s", speed / 1_000_000.0))
        .or_else(|| progress_text(value.get("speed")));
    let eta = progress_text(value.get("eta"));
    Some(DownloadProgressSample {
        percent,
        speed,
        eta,
        downloaded_bytes,
        total_bytes,
    })
}

fn progress_text(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| {
            !value.is_empty()
                && !matches!(
                    value.to_ascii_lowercase().as_str(),
                    "na" | "unknown" | "unknown b/s"
                )
        })
        .map(str::to_string)
}

fn parse_percent(value: &str) -> Option<f64> {
    Regex::new(r"[0-9]+(?:\.[0-9]+)?")
        .ok()?
        .find(value)?
        .as_str()
        .parse()
        .ok()
}

fn json_u64(value: &Value) -> Option<u64> {
    value.as_u64().or_else(|| {
        value
            .as_str()
            .map(|text| {
                text.chars()
                    .filter(char::is_ascii_digit)
                    .collect::<String>()
            })
            .and_then(|text| text.parse().ok())
    })
}

async fn postprocess(
    app: &AppHandle,
    state: &AppState,
    paths: &ToolPaths,
    job: &mut Job,
    input: &Path,
) -> Result<Vec<PathBuf>> {
    let mut current = input.to_path_buf();
    if job.options.trim_start > 0 || job.options.trim_end > 0 || job.options.normalize {
        persist(state, job, "postprocessing", "postprocessing", None)?;
        emit_state(app, job, Some("Formatting video".into()));
        let duration = duration(paths, &current).await?;
        let remaining = duration - job.options.trim_start as f64 - job.options.trim_end as f64;
        if remaining < 1.0 {
            return Err(anyhow!("trimmed duration is too short"));
        }
        let output = current.with_file_name(format!(
            "{}_processed.mp4",
            current
                .file_stem()
                .and_then(|v| v.to_str())
                .unwrap_or("video")
        ));
        let mut args = Vec::new();
        if job.options.trim_start > 0 {
            args.extend(["-ss".into(), job.options.trim_start.to_string()])
        }
        args.extend(["-i".into(), current.to_string_lossy().to_string()]);
        if job.options.trim_end > 0 || job.options.trim_start > 0 {
            args.extend(["-t".into(), remaining.to_string()])
        }
        if job.options.normalize {
            args.extend(["-vf".into(), "fps=30".into(), "-c:a".into(), "aac".into()])
        } else {
            args.extend(["-c".into(), "copy".into()])
        }
        if job.options.normalize {
            let render_device = job.options.render_device.clone();
            let crf = job.options.crf;
            let encoder = render_h264(
                app,
                state,
                job,
                paths,
                &args,
                &output,
                &render_device,
                crf,
                remaining,
                0.0,
                100.0,
            )
            .await?;
            emit_log(
                app,
                state,
                &job.id,
                "info",
                format!("Normalized with {encoder}"),
            );
        } else {
            args.extend(["-y".into(), output.to_string_lossy().to_string()]);
            run_tool(&paths.ffmpeg, &args).await?;
        }
        probe(paths, &output).await?;
        if job.options.remove_original {
            let _ = tokio::fs::remove_file(&current).await;
        }
        current = output;
    }
    if job.options.split.enabled {
        return split_video(app, state, paths, job, &current).await;
    }
    Ok(vec![current])
}

async fn duration(paths: &ToolPaths, input: &Path) -> Result<f64> {
    let output = crate::child_process::tokio_command(&paths.ffprobe)
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
            &input.to_string_lossy(),
        ])
        .output()
        .await?;
    String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse()
        .context("read media duration")
}
async fn probe(paths: &ToolPaths, input: &Path) -> Result<()> {
    let status = crate::child_process::tokio_command(&paths.ffprobe)
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            &input.to_string_lossy(),
        ])
        .status()
        .await?;
    if status.success() {
        Ok(())
    } else {
        Err(anyhow!("ffprobe rejected output"))
    }
}

async fn embed_srt_subtitles(
    paths: &ToolPaths,
    media_path: &Path,
    subtitles: &[PathBuf],
) -> Result<()> {
    let extension = media_path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let subtitle_codec = match extension.as_str() {
        "mp4" | "m4v" | "mov" => "mov_text",
        "mkv" => "srt",
        _ => {
            return Err(anyhow!(
                "unsupported media container for subtitle embedding"
            ))
        }
    };
    let stem = media_path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("video");
    let temporary = media_path.with_file_name(format!("{stem}.subtitle-embed.{extension}"));
    let backup = media_path.with_file_name(format!("{stem}.subtitle-backup.{extension}"));
    let mut args = vec!["-i".into(), media_path.to_string_lossy().to_string()];
    for subtitle in subtitles {
        args.extend(["-i".into(), subtitle.to_string_lossy().to_string()]);
    }
    args.extend(["-map".into(), "0".into()]);
    for index in 0..subtitles.len() {
        args.extend(["-map".into(), format!("{}:0", index + 1)]);
    }
    args.extend([
        "-c".into(),
        "copy".into(),
        "-c:s".into(),
        subtitle_codec.into(),
        "-y".into(),
        temporary.to_string_lossy().to_string(),
    ]);
    run_tool(&paths.ffmpeg, &args).await?;
    probe(paths, &temporary).await?;
    if backup.exists() {
        tokio::fs::remove_file(&backup).await?;
    }
    tokio::fs::rename(media_path, &backup).await?;
    if let Err(error) = tokio::fs::rename(&temporary, media_path).await {
        let _ = tokio::fs::rename(&backup, media_path).await;
        return Err(error.into());
    }
    let _ = tokio::fs::remove_file(backup).await;
    Ok(())
}

async fn run_tool(path: &Path, args: &[String]) -> Result<()> {
    let output = crate::child_process::tokio_command(path)
        .args(args)
        .output()
        .await?;
    if output.status.success() {
        Ok(())
    } else {
        Err(anyhow!(String::from_utf8_lossy(&output.stderr).to_string()))
    }
}

async fn available_gpu_encoders(paths: &ToolPaths) -> Result<Vec<&'static str>> {
    let output = crate::child_process::tokio_command(&paths.ffmpeg)
        .args(["-hide_banner", "-encoders"])
        .output()
        .await?;
    let text = String::from_utf8_lossy(&output.stdout);
    Ok(["h264_videotoolbox", "h264_nvenc", "h264_qsv", "h264_amf"]
        .into_iter()
        .filter(|encoder| text.contains(encoder))
        .collect())
}

fn append_h264_encoder(args: &mut Vec<String>, encoder: &str, crf: u8) {
    args.extend(["-c:v".into(), encoder.into()]);
    match encoder {
        // VideoToolbox rates quality from 1 to 100, higher being better.
        "h264_videotoolbox" => args.extend([
            "-q:v".into(),
            100_u8
                .saturating_sub(crf.saturating_mul(2))
                .max(1)
                .to_string(),
        ]),
        "h264_nvenc" => args.extend(["-preset".into(), "p4".into(), "-cq".into(), crf.to_string()]),
        "h264_qsv" => args.extend([
            "-preset".into(),
            "fast".into(),
            "-global_quality".into(),
            crf.to_string(),
        ]),
        "h264_amf" => args.extend([
            "-quality".into(),
            "balanced".into(),
            "-qp_i".into(),
            crf.to_string(),
            "-qp_p".into(),
            crf.to_string(),
        ]),
        _ => args.extend([
            "-preset".into(),
            "fast".into(),
            "-crf".into(),
            crf.to_string(),
        ]),
    }
}

async fn render_h264(
    app: &AppHandle,
    state: &AppState,
    job: &mut Job,
    paths: &ToolPaths,
    base_args: &[String],
    output: &Path,
    render_device: &str,
    crf: u8,
    expected_duration: f64,
    progress_start: f64,
    progress_span: f64,
) -> Result<String> {
    let mode = match render_device {
        "gpu" | "cpu" => render_device,
        _ => "auto",
    };
    let mut encoders = if mode == "cpu" {
        Vec::new()
    } else {
        available_gpu_encoders(paths).await?
    };
    if mode == "gpu" && encoders.is_empty() {
        return Err(anyhow!(
            "GPU rendering selected, but FFmpeg has no supported H.264 GPU encoder"
        ));
    }
    if mode != "gpu" {
        encoders.push("libx264");
    }
    let mut failures = Vec::new();
    for encoder in encoders {
        let mut args = base_args.to_vec();
        append_h264_encoder(&mut args, encoder, crf);
        args.extend([
            "-movflags".into(),
            "+faststart".into(),
            "-progress".into(),
            "pipe:1".into(),
            "-nostats".into(),
            "-y".into(),
            output.to_string_lossy().to_string(),
        ]);
        match run_ffmpeg_progress(
            app,
            state,
            job,
            &paths.ffmpeg,
            &args,
            expected_duration,
            progress_start,
            progress_span,
        )
        .await
        {
            Ok(()) => return Ok(encoder.into()),
            Err(error) => failures.push(format!("{encoder}: {error}")),
        }
    }
    Err(anyhow!("H.264 render failed: {}", failures.join(" | ")))
}

async fn run_ffmpeg_progress(
    app: &AppHandle,
    state: &AppState,
    job: &mut Job,
    path: &Path,
    args: &[String],
    expected_duration: f64,
    progress_start: f64,
    progress_span: f64,
) -> Result<()> {
    job.progress = progress_start.clamp(0.0, 100.0);
    job.speed = None;
    job.eta = None;
    job.updated_at = Utc::now().to_rfc3339();
    state.db.upsert_job(job)?;
    let _ = app.emit(
        "job://progress",
        ProgressEvent {
            job_id: job.id.clone(),
            progress: job.progress,
            speed: None,
            eta: None,
            downloaded_bytes: None,
            total_bytes: None,
        },
    );
    let mut child = crate::child_process::tokio_command(path)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let stdout = child
        .stdout
        .take()
        .context("missing FFmpeg progress output")?;
    let stderr = child.stderr.take().context("missing FFmpeg error output")?;
    let mut progress_lines = BufReader::new(stdout).lines();
    let mut error_lines = BufReader::new(stderr).lines();
    let mut progress_done = false;
    let mut errors_done = false;
    let mut errors = Vec::new();
    let mut last_progress = -1.0;
    while !progress_done || !errors_done {
        tokio::select! {
            line = progress_lines.next_line(), if !progress_done => match line? {
                Some(line) => {
                    if let Some(rendered) = parse_ffmpeg_time(&line) {
                        let fraction = if expected_duration > 0.0 { (rendered / expected_duration).clamp(0.0, 1.0) } else { 0.0 };
                        let progress = (progress_start + fraction * progress_span).clamp(0.0, 100.0);
                        if progress - last_progress >= 0.2 {
                            last_progress = progress;
                            job.progress = progress;
                            job.speed = None;
                            job.eta = None;
                            job.updated_at = Utc::now().to_rfc3339();
                            state.db.upsert_job(job)?;
                            let _ = app.emit("job://progress", ProgressEvent {
                                job_id: job.id.clone(),
                                progress,
                                speed: None,
                                eta: None,
                                downloaded_bytes: None,
                                total_bytes: None,
                            });
                        }
                    }
                }
                None => progress_done = true,
            },
            line = error_lines.next_line(), if !errors_done => match line? {
                Some(line) => {
                    if !line.trim().is_empty() {
                        errors.push(line);
                        if errors.len() > 80 { errors.remove(0); }
                    }
                }
                None => errors_done = true,
            },
        }
    }
    let status = child.wait().await?;
    if status.success() {
        job.progress = (progress_start + progress_span).clamp(0.0, 100.0);
        state.db.upsert_job(job)?;
        let _ = app.emit(
            "job://progress",
            ProgressEvent {
                job_id: job.id.clone(),
                progress: job.progress,
                speed: None,
                eta: None,
                downloaded_bytes: None,
                total_bytes: None,
            },
        );
        Ok(())
    } else {
        Err(anyhow!(errors.join("\n")))
    }
}

fn parse_ffmpeg_time(line: &str) -> Option<f64> {
    line.strip_prefix("out_time_us=")
        .and_then(|value| value.parse::<f64>().ok())
        .map(|microseconds| microseconds / 1_000_000.0)
}

async fn split_video(
    app: &AppHandle,
    state: &AppState,
    paths: &ToolPaths,
    job: &mut Job,
    input: &Path,
) -> Result<Vec<PathBuf>> {
    let total = duration(paths, input).await?;
    let min = job.options.split.min_seconds.max(1) as f64;
    let max = job.options.split.max_seconds.max(1) as f64;
    let segments = split_segments(total, min, max, job.options.split.overlap_seconds as f64)?;
    let count = segments.len() as u64;
    let part = (total / count as f64).ceil().max(min).min(max);
    let suffix = clean_filename(&job.options.split.suffix);
    let suffix = if suffix == "video" { "P" } else { &suffix };
    let mut outputs = Vec::new();
    emit_log(
        app,
        state,
        &job.id,
        "info",
        format!(
            "Splitting {:.0}s into {count} parts, target {:.0}s, overlap {}s",
            total, part, job.options.split.overlap_seconds
        ),
    );
    for (index, (actual_start, length)) in segments.into_iter().enumerate() {
        let output = input.with_file_name(format!(
            "{}-{}{}.mp4",
            input
                .file_stem()
                .and_then(|v| v.to_str())
                .unwrap_or("video"),
            suffix,
            index + 1
        ));
        emit_state(
            app,
            job,
            Some(format!("Splitting part {}/{}", index + 1, count)),
        );
        emit_log(
            app,
            state,
            &job.id,
            "info",
            format!(
                "Part {}/{}: start {:.1}s, duration {:.1}s -> {}",
                index + 1,
                count,
                actual_start,
                length,
                output.display()
            ),
        );
        let base_args = vec![
            "-ss".into(),
            actual_start.to_string(),
            "-i".into(),
            input.to_string_lossy().to_string(),
            "-t".into(),
            length.to_string(),
            "-map".into(),
            "0:v:0".into(),
            "-map".into(),
            "0:a?".into(),
            "-vf".into(),
            "fps=30".into(),
            "-c:a".into(),
            "aac".into(),
        ];
        let render_device = job.options.render_device.clone();
        let crf = job.options.crf;
        let encoder = render_h264(
            app,
            state,
            job,
            paths,
            &base_args,
            &output,
            &render_device,
            crf,
            length,
            index as f64 * (100.0 / count as f64),
            100.0 / count as f64,
        )
        .await?;
        emit_log(
            app,
            state,
            &job.id,
            "info",
            format!("Rendered part {}/{} with {encoder}", index + 1, count),
        );
        probe(paths, &output).await?;
        outputs.push(output);
    }
    if job.options.remove_original && !outputs.is_empty() {
        let _ = tokio::fs::remove_file(input).await;
    }
    Ok(outputs)
}

fn split_segments(total: f64, min: f64, max: f64, overlap: f64) -> Result<Vec<(f64, f64)>> {
    if total <= 1.0 {
        return Err(anyhow!("video is too short to split"));
    }
    if min > max {
        return Err(anyhow!(
            "minimum split duration cannot exceed maximum duration"
        ));
    }
    let count = (total / max).ceil().max(1.0) as u64;
    let part = (total / count as f64).ceil().max(min).min(max);
    Ok((0..count)
        .map(|index| {
            let start = index as f64 * part;
            let actual_start = if index == 0 {
                start
            } else {
                (start - overlap).max(0.0)
            };
            let length = (part + if index == 0 { 0.0 } else { overlap }).min(total - actual_start);
            (actual_start, length)
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn subtitle_track(language: &str, automatic: bool) -> SubtitleTrack {
        SubtitleTrack {
            language: language.into(),
            name: None,
            automatic,
            extensions: vec!["srt".into()],
        }
    }

    #[test]
    fn uses_only_first_manual_subtitle_when_language_is_empty() {
        let available = vec![
            subtitle_track("vi", false),
            subtitle_track("en", false),
            subtitle_track("ai-ja", true),
        ];
        assert_eq!(effective_subtitle_languages(&[], &available), vec!["vi"]);
    }

    #[test]
    fn falls_back_to_first_automatic_subtitle() {
        let available = vec![subtitle_track("ai-en", true), subtitle_track("ai-ja", true)];
        assert_eq!(effective_subtitle_languages(&[], &available), vec!["ai-en"]);
    }

    #[test]
    fn preserves_explicit_subtitle_languages() {
        let selected = vec!["vi".into(), "en".into()];
        assert_eq!(effective_subtitle_languages(&selected, &[]), selected);
    }

    #[test]
    fn cleans_unsafe_filename() {
        assert_eq!(clean_filename("  Demo #tag <bad>| name  "), "Demo bad name");
    }
    #[test]
    fn adds_timestamp_when_download_name_exists() {
        let names = vec!["Demo.mp4".into(), "Demo.en.srt".into()];
        assert_eq!(
            unique_name_from_entries("Demo", &names, 1_700_000_000),
            "Demo-1700000000"
        );
    }
    #[test]
    fn ignores_partial_and_non_media_files_for_duplicate_names() {
        let names = vec!["Demo.webm.part".into(), "Demo.info.json".into()];
        assert_eq!(
            unique_name_from_entries("Demo", &names, 1_700_000_000),
            "Demo"
        );
    }
    #[test]
    fn avoids_same_timestamp_collision() {
        let names = vec!["Demo.mp4".into(), "Demo-1700000000.mkv".into()];
        assert_eq!(
            unique_name_from_entries("Demo", &names, 1_700_000_000),
            "Demo-1700000000-2"
        );
    }
    #[test]
    fn parses_progress_percent() {
        assert_eq!(parse_percent(" 42.7%"), Some(42.7));
    }
    #[test]
    fn parses_numeric_and_string_byte_counts() {
        assert_eq!(json_u64(&serde_json::json!(1234)), Some(1234));
        assert_eq!(json_u64(&serde_json::json!("1,234")), Some(1234));
        assert_eq!(json_u64(&serde_json::json!(null)), None);
    }
    #[test]
    fn parses_progress_without_content_length() {
        let sample = parse_download_progress(
            r#"{"percent":"NA","speed":"2.3MiB/s","speed_bytes":2411724,"eta":"Unknown","downloaded":12582912,"total":NA,"total_estimate":NA}"#,
            0.0,
        )
        .unwrap();
        assert_eq!(sample.percent, 0.0);
        assert_eq!(sample.downloaded_bytes, Some(12_582_912));
        assert_eq!(sample.total_bytes, None);
        assert_eq!(sample.speed.as_deref(), Some("2.41 MB/s"));
        assert_eq!(sample.eta, None);
    }
    #[test]
    fn calculates_percent_from_estimated_size() {
        let sample = parse_download_progress(
            r#"{"percent":"NA","speed":"Unknown B/s","speed_bytes":null,"eta":"NA","downloaded":25,"total":null,"total_estimate":100}"#,
            0.0,
        )
        .unwrap();
        assert_eq!(sample.percent, 25.0);
        assert_eq!(sample.total_bytes, Some(100));
    }
    #[test]
    fn parses_ffmpeg_progress_time() {
        assert_eq!(parse_ffmpeg_time("out_time_us=12500000"), Some(12.5));
        assert_eq!(parse_ffmpeg_time("progress=continue"), None);
    }
    #[test]
    fn deduplicates_douyin_download_mirrors() {
        let mut options = serde_json::from_value::<DownloadOptions>(serde_json::json!({
            "outputDir": ".",
            "quality": "best",
            "advancedFormat": null,
            "audioOnly": false,
            "audioBitrate": 192,
            "subtitleLanguages": [],
            "subtitleFormat": "srt",
            "embedSubtitles": false,
            "namingTemplate": "{title}",
            "sequence": 1,
            "translateTo": null,
            "trimStart": 0,
            "trimEnd": 0,
            "normalize": false,
            "renderDevice": "auto",
            "crf": 22,
            "removeOriginal": false,
            "split": {
                "enabled": false,
                "minSeconds": 600,
                "maxSeconds": 1140,
                "overlapSeconds": 3,
                "suffix": "P"
            },
            "auth": {}
        }))
        .unwrap();
        assert!(!options.download_subtitles);
        assert!(!options.download_thumbnail);
        assert!(!optional_download_assets_requested(&options));
        options.download_subtitles = true;
        assert!(optional_download_assets_requested(&options));
        options.download_subtitles = false;
        options.download_thumbnail = true;
        assert!(optional_download_assets_requested(&options));
        options.download_thumbnail = false;
        options.source_fallback_urls =
            vec!["https://cdn-a/video".into(), "https://cdn-b/video".into()];
        let job = Job {
            id: "job".into(),
            url: "https://cdn-a/video".into(),
            source_id: None,
            title: "video".into(),
            status: "queued".into(),
            stage: "queued".into(),
            progress: 0.0,
            speed: None,
            eta: None,
            output_path: None,
            error: None,
            options,
            created_at: String::new(),
            updated_at: String::new(),
        };
        assert_eq!(
            download_candidates(&job),
            vec!["https://cdn-a/video", "https://cdn-b/video"]
        );
        assert!(is_douyin_media_url("https://v5.example.zjcdn.com/video"));

        let item: SourceItem = serde_json::from_value(serde_json::json!({
            "id": "79a21b64", "title": "79a21b64", "url": "https://cdn", "extractor": "generic"
        }))
        .unwrap();
        let mut unchanged = item.clone();
        keep_captured_metadata(&job, &mut unchanged);
        assert_eq!(unchanged.title, "79a21b64");
        let mut douyin = job.clone();
        douyin.url = "https://v5.example.zjcdn.com/video".into();
        douyin.source_id = Some("7001".into());
        let mut kept = item;
        keep_captured_metadata(&douyin, &mut kept);
        assert_eq!((kept.id.as_str(), kept.title.as_str()), ("7001", "video"));
    }
    #[test]
    fn balances_split_parts_with_overlap() {
        let parts = split_segments(2_400.0, 600.0, 1_140.0, 3.0).unwrap();
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0], (0.0, 800.0));
        assert_eq!(parts[1], (797.0, 803.0));
        assert_eq!(parts[2], (1_597.0, 803.0));
    }
}
