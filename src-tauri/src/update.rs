//! Application updates from GitHub Releases.
//!
//! The updater plugin only installs packages signed with the project's private key,
//! so a modified release file is rejected before it can run.

use crate::engine::AppState;
use serde::Serialize;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_updater::UpdaterExt;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRuntimeInfo {
    version: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    version: String,
    notes: Option<String>,
}

fn job_status_is_active(status: &str) -> bool {
    !matches!(status, "completed" | "cancelled" | "failed")
}

fn has_active_jobs(state: &AppState) -> bool {
    state
        .db
        .list_jobs()
        .map(|jobs| jobs.iter().any(|job| job_status_is_active(&job.status)))
        .unwrap_or(true)
}

fn percent(downloaded: u64, total: Option<u64>) -> Option<u8> {
    let total = total.filter(|total| *total > 0)?;
    Some((downloaded.saturating_mul(100) / total).min(100) as u8)
}

fn failed(error: impl std::fmt::Display) -> String {
    eprintln!(
        "[Update] {}",
        crate::public_error::redact_diagnostic(&error.to_string())
    );
    "APP_UPDATE_FAILED".into()
}

#[tauri::command]
pub fn get_app_runtime_info(app: AppHandle) -> UpdateRuntimeInfo {
    UpdateRuntimeInfo {
        version: app.package_info().version.to_string(),
    }
}

#[tauri::command]
pub async fn check_app_update(app: AppHandle) -> Result<Option<UpdateInfo>, String> {
    let update = app
        .updater()
        .map_err(failed)?
        .check()
        .await
        .map_err(failed)?;
    Ok(update.map(|update| UpdateInfo {
        version: update.version,
        notes: update.body.filter(|notes| !notes.trim().is_empty()),
    }))
}

#[tauri::command]
pub async fn install_app_update(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<(), String> {
    if has_active_jobs(&state) {
        return Err("APP_UPDATE_JOBS_ACTIVE".into());
    }
    let update = app
        .updater()
        .map_err(failed)?
        .check()
        .await
        .map_err(failed)?
        .ok_or_else(|| failed("the update is no longer available"))?;
    let emit = |phase: &str, downloaded: u64, total: Option<u64>| {
        let _ = app.emit(
            "app-update://progress",
            serde_json::json!({
                "phase": phase,
                "percent": percent(downloaded, total),
                "downloadedBytes": downloaded,
                "totalBytes": total,
            }),
        );
    };
    let mut downloaded = 0_u64;
    update
        .download_and_install(
            |chunk, total| {
                downloaded += chunk as u64;
                emit("downloading", downloaded, total);
            },
            || emit("preparing", 0, None),
        )
        .await
        .map_err(failed)?;
    // Windows exits when its installer starts; other systems need to start the new version here.
    app.restart()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_finished_jobs_allow_an_update() {
        for status in ["completed", "cancelled", "failed"] {
            assert!(!job_status_is_active(status));
        }
        for status in ["queued", "downloading", "interrupted"] {
            assert!(job_status_is_active(status));
        }
    }

    #[test]
    fn reports_progress_only_when_the_size_is_known() {
        assert_eq!(percent(50, Some(200)), Some(25));
        assert_eq!(percent(500, Some(200)), Some(100));
        assert_eq!(percent(50, None), None);
        assert_eq!(percent(50, Some(0)), None);
    }
}
