//! Keeps yt-dlp current between DownAll4K releases. Video sites change often, and a newer yt-dlp
//! repairs most failed downloads.
//!
//! The copy that came with the installer is never changed. A newer one goes to its own folder and is
//! used only after its checksum matches the one yt-dlp publishes and the program starts correctly.

use crate::{engine::AppState, public_error, tools};
use anyhow::{bail, ensure, Context, Result};
use reqwest::{redirect, Client, Response};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tauri::{AppHandle, Manager, State};
use tokio::{fs, io::AsyncWriteExt, sync::Mutex, time};

const RELEASES: &str = "https://github.com/yt-dlp/yt-dlp/releases";
const ASSET: &str = if cfg!(windows) {
    "yt-dlp.exe"
} else if cfg!(target_os = "macos") {
    "yt-dlp_macos"
} else {
    "yt-dlp_linux"
};
const CHECK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);
const MAX_SIZE: usize = 200 * 1024 * 1024;

static UPDATING: Mutex<()> = Mutex::const_new(());

/// Release tags are dates such as 2026.12.12, sometimes with one more number. Anything else is
/// refused, because the tag becomes part of a download address and of a file name.
fn parse_version(tag: &str) -> Option<Vec<u32>> {
    let parts = tag
        .split('.')
        .map(|part| {
            (part.len() <= 6 && part.bytes().all(|byte| byte.is_ascii_digit()))
                .then(|| part.parse().ok())
                .flatten()
        })
        .collect::<Option<Vec<u32>>>()?;
    matches!(parts.len(), 3 | 4).then_some(parts)
}

/// An unreadable current version counts as older than every release.
fn is_newer(candidate: &str, current: &str) -> bool {
    parse_version(candidate).is_some_and(|version| Some(version) > parse_version(current))
}

fn copy_path(folder: &Path, version: &str) -> PathBuf {
    folder.join(format!("yt-dlp-{version}{}", std::env::consts::EXE_SUFFIX))
}

/// Left behind once a download has passed its checksum.
fn marker_path(folder: &Path, version: &str) -> PathBuf {
    folder.join(format!("yt-dlp-{version}.verified"))
}

fn part_path(folder: &Path, version: &str) -> PathBuf {
    folder.join(format!("yt-dlp-{version}.part"))
}

/// Versions named by the files in the folder, newest first.
fn known_versions(folder: &Path) -> Vec<String> {
    let mut versions: Vec<String> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let version = name.strip_prefix("yt-dlp-")?;
            let version = [".exe", ".verified", ".part"]
                .iter()
                .find_map(|suffix| version.strip_suffix(suffix))
                .unwrap_or(version);
            parse_version(version).map(|_| version.to_string())
        })
        .collect();
    versions.sort_by_key(|version| std::cmp::Reverse(parse_version(version)));
    versions.dedup();
    versions
}

/// Removes unfinished downloads and every copy that is no newer than `current`, except the copy in
/// use. That one also keeps its marker, in case an antivirus deletes it later.
fn remove_replaced(folder: &Path, current: &str, copy_in_use: bool) {
    for version in known_versions(folder) {
        let _ = std::fs::remove_file(part_path(folder, &version));
        if !is_newer(&version, current) && !(copy_in_use && version == current) {
            let _ = std::fs::remove_file(marker_path(folder, &version));
            let _ = std::fs::remove_file(copy_path(folder, &version));
        }
    }
}

async fn starts(path: &Path, version: &str) -> bool {
    // The first start can be slow while an antivirus reads the file.
    path.is_file()
        && time::timeout(Duration::from_secs(60), tools::version(path))
            .await
            .is_ok_and(|reported| reported.as_deref() == Some(version))
}

fn client(redirects: redirect::Policy) -> Result<Client> {
    Ok(Client::builder()
        .user_agent(concat!("DownAll4K/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(30))
        .redirect(redirects)
        .build()?)
}

/// Reads the version from the address GitHub redirects to, which has no hourly limit.
async fn latest_version() -> Result<String> {
    let response = client(redirect::Policy::none())?
        .get(format!("{RELEASES}/latest"))
        .send()
        .await?;
    let tag = response
        .headers()
        .get("location")
        .and_then(|value| value.to_str().ok())
        .and_then(|address| address.strip_prefix(RELEASES)?.strip_prefix("/tag/"))
        .context("GitHub did not name the latest yt-dlp release")?;
    ensure!(parse_version(tag).is_some(), "unexpected release tag");
    Ok(tag.to_string())
}

fn published_checksum(sums: &str, asset: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (sum, name) = line.split_once(char::is_whitespace)?;
        (name.trim_start_matches([' ', '*']).trim_end() == asset && sum.len() == 64)
            .then(|| sum.to_ascii_lowercase())
    })
}

async fn save(mut response: Response, path: &Path, checksum: &str) -> Result<()> {
    let mut file = fs::File::create(path).await?;
    let mut hash = Sha256::new();
    let mut size = 0;
    while let Some(chunk) = response.chunk().await? {
        size += chunk.len();
        ensure!(size <= MAX_SIZE, "the file is larger than expected");
        hash.update(&chunk);
        file.write_all(&chunk).await?;
    }
    file.sync_all().await?;
    ensure!(
        format!("{:x}", hash.finalize()) == checksum,
        "the checksum does not match"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).await?;
    }
    Ok(())
}

async fn download(client: &Client, releases: &str, version: &str, folder: &Path) -> Result<()> {
    let address = format!("{releases}/download/{version}");
    let get = |file: String| async move { client.get(file).send().await?.error_for_status() };
    let sums = get(format!("{address}/SHA2-256SUMS")).await?.text().await?;
    let checksum = published_checksum(&sums, ASSET).context("no checksum is published")?;
    let response = get(format!("{address}/{ASSET}")).await?;
    fs::create_dir_all(folder).await?;
    let part = part_path(folder, version);
    let saved = match save(response, &part, &checksum).await {
        Ok(()) => fs::rename(&part, copy_path(folder, version))
            .await
            .map_err(Into::into),
        Err(reason) => Err(reason),
    };
    if saved.is_err() {
        let _ = fs::remove_file(&part).await;
    }
    saved
}

/// Next to the app on Windows, so that one folder holds everything an antivirus may ask about.
/// A Mac app must not be changed after it is signed.
fn folder(app: &AppHandle) -> tauri::Result<PathBuf> {
    if cfg!(windows) {
        Ok(tools::resource_dir(app)?.join("tools"))
    } else {
        Ok(app.path().app_local_data_dir()?.join("tools"))
    }
}

async fn use_newest_copy(state: &AppState, folder: &Path) {
    let _updating = UPDATING.lock().await;
    let Some(paths) = state.tools() else { return };
    let mut current = tools::version(&paths.yt_dlp).await.unwrap_or_default();
    let mut copy_in_use = false;
    for version in known_versions(folder) {
        if !is_newer(&version, &current) {
            break;
        }
        let copy = copy_path(folder, &version);
        if starts(&copy, &version).await {
            state.use_yt_dlp(copy);
            current = version;
            copy_in_use = true;
            break;
        }
    }
    remove_replaced(folder, &current, copy_in_use);
}

/// Returns the new version, or nothing when yt-dlp is already current.
async fn update(state: &AppState, folder: &Path, asked: bool) -> Result<Option<String>> {
    let _updating = UPDATING.lock().await;
    let paths = state.tools().context("yt-dlp is missing")?;
    let current = tools::version(&paths.yt_dlp).await.unwrap_or_default();
    let latest = latest_version().await?;
    if !is_newer(&latest, &current) {
        return Ok(None);
    }
    let copy = copy_path(folder, &latest);
    if !starts(&copy, &latest).await {
        // A checked copy that is gone or blocked was most likely stopped by an antivirus. Fetching it
        // again at every start would only repeat the warning, so that is left to the user.
        let marker = marker_path(folder, &latest);
        if marker.is_file() && !asked {
            bail!("yt-dlp {latest} was downloaded before but cannot start");
        }
        download(
            &client(redirect::Policy::limited(5))?,
            RELEASES,
            &latest,
            folder,
        )
        .await?;
        fs::write(&marker, "").await?;
        ensure!(starts(&copy, &latest).await, "yt-dlp {latest} cannot start");
    }
    // Running jobs keep the copy they started with; it is removed the next time the app opens.
    state.use_yt_dlp(copy);
    Ok(Some(latest))
}

fn report(reason: impl std::fmt::Display) {
    eprintln!(
        "[yt-dlp update] {}",
        public_error::redact_diagnostic(&reason.to_string())
    );
}

/// Runs for as long as the app is open.
pub async fn keep_current(app: AppHandle) {
    let state = app.state::<Arc<AppState>>().inner().clone();
    let folder = match folder(&app) {
        Ok(folder) => folder,
        Err(reason) => return report(reason),
    };
    use_newest_copy(&state, &folder).await;
    loop {
        if state.settings.read().await.auto_update_tools {
            match update(&state, &folder, false).await {
                Ok(Some(version)) => report(format!("now using {version}")),
                Ok(None) => {}
                Err(reason) => report(format!("{reason:#}")),
            }
        }
        time::sleep(CHECK_EVERY).await;
    }
}

#[tauri::command]
pub async fn update_yt_dlp(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<Option<String>, String> {
    let result = match folder(&app) {
        Ok(folder) => update(&state, &folder, true).await,
        Err(reason) => Err(reason.into()),
    };
    result.map_err(|reason| {
        report(format!("{reason:#}"));
        public_error::TOOL_UPDATE_FAILED.into()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{io::AsyncReadExt, net::TcpListener};

    fn temporary_folder() -> PathBuf {
        let folder = std::env::temp_dir().join(format!("downall4k-tools-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// Serves one checksum list and one file, the way a release does.
    async fn release(sums: String, file: &'static [u8]) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut request = [0; 2048];
                let read = stream.read(&mut request).await.unwrap();
                let body = if String::from_utf8_lossy(&request[..read]).contains("SHA2-256SUMS") {
                    sums.as_bytes()
                } else {
                    file
                };
                let head = format!(
                    "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    body.len()
                );
                stream.write_all(head.as_bytes()).await.unwrap();
                stream.write_all(body).await.unwrap();
            }
        });
        address
    }

    #[test]
    fn accepts_only_dated_release_tags() {
        assert_eq!(parse_version("2026.07.04"), Some(vec![2026, 7, 4]));
        assert_eq!(parse_version("2026.07.04.1"), Some(vec![2026, 7, 4, 1]));
        for tag in [
            "",
            "2026.07",
            "v2026.07.04",
            "2026.07.04/..",
            "2026.07.+4",
            "../../x",
        ] {
            assert_eq!(parse_version(tag), None, "{tag}");
        }
    }

    #[test]
    fn never_moves_to_an_older_version() {
        assert!(is_newer("2026.12.12", "2026.07.04"));
        assert!(is_newer("2026.12.12.1", "2026.12.12"));
        assert!(is_newer("2026.12.12", ""));
        assert!(!is_newer("2026.12.12", "2026.12.12"));
        assert!(!is_newer("2026.07.04", "2026.12.12"));
        assert!(!is_newer("nightly", "2026.12.12"));
    }

    #[test]
    fn reads_the_checksum_of_exactly_one_file() {
        let sum = "a".repeat(64);
        let sums = format!("{}  yt-dlp\n{sum}  yt-dlp.exe\n", "b".repeat(64));
        assert_eq!(published_checksum(&sums, "yt-dlp.exe"), Some(sum));
        assert_eq!(published_checksum(&sums, "yt-dlp_macos"), None);
        assert_eq!(published_checksum("short  yt-dlp.exe", "yt-dlp.exe"), None);
    }

    #[test]
    fn keeps_only_the_copy_in_use_and_newer_markers() {
        let folder = temporary_folder();
        let names = || {
            let mut names: Vec<String> = std::fs::read_dir(&folder)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        };
        for version in ["2026.01.01", "2026.02.02", "2026.03.03"] {
            std::fs::write(marker_path(&folder, version), "").unwrap();
        }
        for version in ["2026.01.01", "2026.02.02"] {
            std::fs::write(copy_path(&folder, version), "").unwrap();
        }
        std::fs::write(part_path(&folder, "2026.03.03"), "").unwrap();
        std::fs::write(folder.join("notes.txt"), "").unwrap();
        assert_eq!(known_versions(&folder)[0], "2026.03.03");
        let copy = format!("yt-dlp-2026.02.02{}", std::env::consts::EXE_SUFFIX);
        let mut expected = vec![
            "notes.txt".to_string(),
            copy,
            "yt-dlp-2026.02.02.verified".into(),
            "yt-dlp-2026.03.03.verified".into(),
        ];
        expected.sort();
        remove_replaced(&folder, "2026.02.02", true);
        assert_eq!(names(), expected);
        // An application update can bring the same version; the downloaded copy is then not needed.
        remove_replaced(&folder, "2026.02.02", false);
        assert_eq!(names(), ["notes.txt", "yt-dlp-2026.03.03.verified"]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[tokio::test]
    async fn keeps_a_download_only_when_its_checksum_matches() {
        let folder = temporary_folder();
        let client = Client::new();
        let good = format!("{:x}  {ASSET}\n", Sha256::digest(b"program"));
        let server = release(good.clone(), b"program").await;
        download(&client, &server, "2026.02.02", &folder)
            .await
            .unwrap();
        assert_eq!(
            std::fs::read(copy_path(&folder, "2026.02.02")).unwrap(),
            b"program"
        );

        let changed = release(good, b"changed").await;
        let unlisted = release(String::new(), b"program").await;
        for server in [changed, unlisted] {
            assert!(download(&client, &server, "2026.03.03", &folder)
                .await
                .is_err());
        }
        assert_eq!(known_versions(&folder), ["2026.02.02"]);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
